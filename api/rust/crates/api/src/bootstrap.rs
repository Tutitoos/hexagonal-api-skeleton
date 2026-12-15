//! Composition root: the only place where concrete adapters are built and wired.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::SystemTime;

use application::creating::{CourseDeps, CourseService, CreateCourseCommand, CreateCourseHandler};
use application::finding::{AuthorsByIds, AuthorsByIdsHandler, CourseById, CourseByIdHandler, Courses, CoursesHandler};
use application::increasing::{CounterService, IncreaseOnCourseCreated};
use application::registering::{AuthorService, RegisterAuthorCommand, RegisterAuthorHandler};
use bus::{InMemoryCommandBus, InMemoryEventBus, InMemoryQueryBus};
use domain::COURSE_CREATED;
use graphql::GraphqlConfig;
use kit::{BoxError, Clock, DomainEvent, EventBus, IdGenerator, Principal};
use mcp::McpDeps;
use server::{AppDeps, InvalidToken, ServeOptions, TokenVerifier};
use storage::{
    Db, Decoder, DecoderMap, Outbox, PgAuthorReader, PgAuthorRepository, PgCourseReader, PgCourseRepository,
    PgTransactor, Relay, StoredEvent,
};
use telemetry::{
    GraphqlTelemetry, HttpTelemetryLayer, InstrumentedCommandBus, InstrumentedQueryBus, Telemetry, TelemetryConfig,
};
use tokio_util::sync::CancellationToken;

use crate::config::{Config, Env};

const OUTBOX_BATCH: usize = 100;

struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }
}

struct UuidIds;

impl IdGenerator for UuidIds {
    fn next_id(&self) -> String {
        uuid::Uuid::new_v4().to_string()
    }
}

/// Adapts the JWT service to what the server needs: the server never sees a token library.
struct JwtVerifier(auth::JwtService);

impl TokenVerifier for JwtVerifier {
    fn verify(&self, token: &str) -> Result<Principal, InvalidToken> {
        self.0.verify(token).map_err(|_| InvalidToken)
    }
}

/// Rebuilds a stored `course.created`: the payload is the JSON the domain encoded.
fn decode_course_created(stored: &StoredEvent) -> Result<DomainEvent, BoxError> {
    let payload: serde_json::Value = serde_json::from_str(&stored.payload)?;
    let aggregate_id = payload["courseId"]
        .as_str()
        .ok_or("payload has no courseId")?
        .to_owned();
    Ok(DomainEvent {
        type_name: COURSE_CREATED,
        id: stored.event_id.clone(),
        occurred_on: stored.occurred_on,
        aggregate_id,
        payload: stored.payload.clone(),
    })
}

#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("telemetry: {0}")]
    Telemetry(String),
    #[error("database: {0}")]
    Database(String),
    #[error("wiring: {0}")]
    Wiring(String),
    #[error("server: {0}")]
    Server(String),
}

/// A running application. `shutdown` stops it in order: server, relay, telemetry, then the pool.
pub struct Running {
    pub url: String,
    server: server::RunningServer,
    relay_stop: CancellationToken,
    relay: tokio::task::JoinHandle<()>,
    telemetry: Telemetry,
    db: Db,
}

impl Running {
    pub async fn shutdown(self) {
        self.server.shutdown().await;
        self.relay_stop.cancel();
        if let Err(error) = self.relay.await {
            tracing::error!(%error, "relay task failed");
        }
        // Telemetry before the pool: the outbox gauges read from the database.
        if let Err(error) = self.telemetry.shutdown().await {
            tracing::error!(%error, "telemetry shutdown");
        }
        self.db.pool().close().await;
    }
}

/// Wires the application and starts serving.
///
/// # Errors
/// Fails when the database, the telemetry exporter, the wiring or the listener cannot start.
pub async fn start(config: &Config) -> Result<Running, RunError> {
    let telemetry = telemetry::setup(&TelemetryConfig {
        enabled: config.otel_enabled,
        exporter: config.otel_exporter,
        sample_ratio: config.otel_sample_ratio,
        service_name: config.service_name.clone(),
        service_version: config.service_version.clone(),
    })
    .map_err(|e| RunError::Telemetry(e.to_string()))?;
    // Logging is process-global: a second start in the same process (tests) keeps the first subscriber.
    if let Err(error) = telemetry::init_logging(&telemetry) {
        tracing::debug!(%error, "logging already initialised");
    }

    let db = Db::connect(&config.db_url, config.db_pool_max, config.db_timeout)
        .await
        .map_err(|e| RunError::Database(e.to_string()))?;
    if config.db_migrate {
        storage::migrate::up(db.pool(), std::path::Path::new(&config.migrations_dir))
            .await
            .map_err(|e| RunError::Database(e.to_string()))?;
    }

    let storage_telemetry = storage::Telemetry {
        meter: telemetry.meter().clone(),
        propagator: Arc::new(telemetry.propagator().clone()),
    };
    let transactor = Arc::new(PgTransactor::new(&db));
    let outbox = Arc::new(Outbox::new(&db, &storage_telemetry));

    let mut events = InMemoryEventBus::default();
    events.subscribe(
        COURSE_CREATED,
        Box::new(IncreaseOnCourseCreated::new(Arc::new(CounterService::default()))),
    );
    let events = Arc::new(events);

    let wiring = |e: bus::BusError| RunError::Wiring(e.to_string());
    let mut commands = InMemoryCommandBus::default();
    commands
        .register::<CreateCourseCommand, _>(CreateCourseHandler::new(CourseService::new(CourseDeps {
            courses: Arc::new(PgCourseRepository::new(&db)),
            publisher: outbox,
            transactor: Arc::clone(&transactor) as _,
            clock: Arc::new(SystemClock),
            ids: Arc::new(UuidIds),
        })))
        .map_err(wiring)?;
    commands
        .register::<RegisterAuthorCommand, _>(RegisterAuthorHandler::new(AuthorService::new(Arc::new(
            PgAuthorRepository::new(&db),
        ))))
        .map_err(wiring)?;

    let course_reader = Arc::new(PgCourseReader::new(&db));
    let mut queries = InMemoryQueryBus::default();
    queries
        .register::<CourseById, _, _>(CourseByIdHandler::new(course_reader.clone()))
        .map_err(wiring)?;
    queries
        .register::<Courses, _, _>(CoursesHandler::new(course_reader))
        .map_err(wiring)?;
    queries
        .register::<AuthorsByIds, _, _>(AuthorsByIdsHandler::new(Arc::new(PgAuthorReader::new(&db))))
        .map_err(wiring)?;

    // Telemetry decorates the buses: a new use case is instrumented without touching it.
    let commands: Arc<dyn kit::CommandBus> = Arc::new(InstrumentedCommandBus::new(commands, &telemetry));
    let queries: Arc<dyn kit::QueryBus> = Arc::new(InstrumentedQueryBus::new(queries, &telemetry));

    let local = config.env == Env::Local;
    let mut gql = GraphqlConfig::new(Arc::clone(&commands), Arc::clone(&queries), local);
    gql.max_complexity = config.gql_complexity_limit;
    gql.max_depth = config.gql_depth_limit;
    gql.request_timeout = config.gql_request_timeout;
    gql.extensions.push(Arc::new(GraphqlTelemetry::new(&telemetry)));

    let jwt = auth::JwtService::new(config.jwt_secret.as_bytes(), &config.jwt_issuer, &config.jwt_audience)
        .map_err(|e| RunError::Wiring(e.to_string()))?;
    let http_telemetry = HttpTelemetryLayer::new(&telemetry);
    let app = server::create_app(AppDeps {
        graphql: graphql::create_handler(gql),
        tokens: Arc::new(JwtVerifier(jwt)),
        mcp: config
            .mcp_enabled
            .then(|| mcp::create_mcp_handler(McpDeps { commands, queries })),
        layers: vec![Box::new(move |router| router.layer(http_telemetry))],
        local,
    });

    let decoders: DecoderMap = HashMap::from([(COURSE_CREATED, decode_course_created as Decoder)]);
    let relay = Relay::new(
        &db,
        decoders,
        events,
        &storage_telemetry,
        OUTBOX_BATCH,
        config.outbox_interval,
    );
    let relay_stop = CancellationToken::new();
    let relay = tokio::spawn({
        let stop = relay_stop.clone();
        async move { relay.run(stop).await }
    });

    let server = server::serve(
        app,
        ServeOptions {
            host: config.host.clone(),
            port: config.port,
            shutdown_timeout: config.shutdown_timeout,
        },
    )
    .await
    .map_err(|e| RunError::Server(e.to_string()))?;
    tracing::info!(url = %server.url, local, mcp = config.mcp_enabled, "listening");
    Ok(Running {
        url: server.url.clone(),
        server,
        relay_stop,
        relay,
        telemetry,
        db,
    })
}
