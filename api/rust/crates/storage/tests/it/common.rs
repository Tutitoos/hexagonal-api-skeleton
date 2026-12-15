//! Shared harness: one PostgreSQL container for the test binary, one fresh database per test, migrated with the real
//! migrations. Span recording uses an in-memory exporter, so nothing leaves the process.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use domain::{Author, AuthorRepository, Course, EventMeta};
use kit::{Context, TxFuture, TxWork};
use opentelemetry::trace::TracerProvider;
use opentelemetry_sdk::propagation::TraceContextPropagator;
use opentelemetry_sdk::trace::{InMemorySpanExporter, SdkTracerProvider, SpanData};
use sqlx::{AssertSqlSafe, PgPool};
use storage::{Db, Telemetry, migrate};
use testcontainers_modules::postgres::Postgres as PostgresImage;
use testcontainers_modules::testcontainers::runners::AsyncRunner;
use testcontainers_modules::testcontainers::{ContainerAsync, ImageExt};
use tokio::runtime::{Builder, Runtime};
use tokio::sync::OnceCell;
use tracing::subscriber::DefaultGuard;
use tracing_subscriber::layer::SubscriberExt;

pub const AUTHOR_ID: &str = "11111111-1111-4111-8111-111111111111";
pub const OTHER_AUTHOR_ID: &str = "22222222-2222-4222-8222-222222222222";

/// `SHORT` skips every database test.
pub fn skip() -> bool {
    std::env::var_os("SHORT").is_some()
}

static RUNTIME: std::sync::LazyLock<Runtime> = std::sync::LazyLock::new(|| {
    Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("test runtime starts")
});

/// Runs one test body on the binary's shared runtime.
pub fn block_on<F: Future>(future: F) -> F::Output {
    RUNTIME.block_on(future)
}

struct Server {
    _container: ContainerAsync<PostgresImage>,
    url: String,
}

static SERVER: OnceCell<Server> = OnceCell::const_new();
static NEXT_DATABASE: AtomicU64 = AtomicU64::new(0);
static NEXT_EVENT: AtomicU32 = AtomicU32::new(1);

async fn server() -> &'static Server {
    SERVER
        .get_or_init(|| async {
            let container = PostgresImage::default()
                .with_tag("17-alpine")
                .start()
                .await
                .expect("postgres container starts");
            let host = container.get_host().await.expect("container host");
            let port = container.get_host_port_ipv4(5432).await.expect("mapped postgres port");
            Server {
                _container: container,
                url: format!("postgres://postgres:postgres@{host}:{port}"),
            }
        })
        .await
}

/// The URL of a new, empty database on the shared server.
pub async fn empty_database_url() -> String {
    let server = server().await;
    let name = format!(
        "t{}_{}",
        std::process::id(),
        NEXT_DATABASE.fetch_add(1, Ordering::Relaxed)
    );
    let admin = PgPool::connect(&format!("{}/postgres", server.url))
        .await
        .expect("admin connection");
    sqlx::raw_sql(AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&admin)
        .await
        .expect("database created");
    admin.close().await;
    format!("{}/{name}", server.url)
}

/// A new, empty database on the shared server.
pub async fn empty_database(max_connections: u32) -> Db {
    let url = empty_database_url().await;
    Db::connect(&url, max_connections, Duration::from_secs(10))
        .await
        .expect("database opens")
}

/// A new database with the real migrations applied.
pub async fn database(max_connections: u32) -> Db {
    let db = empty_database(max_connections).await;
    migrate::up(db.pool(), &migrations_dir())
        .await
        .expect("migrations apply");
    db
}

/// Boxes transaction work so the closure gets the higher-ranked signature `Transactor::run` needs.
pub fn work<F>(f: F) -> TxWork
where
    F: for<'a> FnOnce(&'a Context) -> TxFuture<'a> + Send + 'static,
{
    Box::new(f)
}

pub fn migrations_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sql/migrations")
}

/// A deterministic UUID for `n` (1 and up): sorts in the same order as `n`.
pub fn uuid(n: u32) -> String {
    format!("00000000-0000-4000-8000-{n:012}")
}

pub fn author(id: &str, name: &str) -> Author {
    Author::create(id, name).expect("valid author")
}

pub fn course(id: &str, author_id: &str) -> Course {
    course_named(id, "Hexagonal", author_id)
}

/// Every course gets a fresh event id: outbox event ids are unique.
pub fn course_named(id: &str, name: &str, author_id: &str) -> Course {
    Course::create(
        id,
        name,
        "4h",
        author_id,
        EventMeta {
            event_id: uuid(NEXT_EVENT.fetch_add(1, Ordering::Relaxed)),
            occurred_on: UNIX_EPOCH + Duration::from_secs(1_767_225_600),
        },
    )
    .expect("valid course")
}

pub fn telemetry() -> Telemetry {
    Telemetry {
        meter: opentelemetry::global::meter("storage-tests"),
        propagator: Arc::new(TraceContextPropagator::new()),
    }
}

/// Records every span finished while it lives, on the current thread only.
pub struct Spans {
    exporter: InMemorySpanExporter,
    _provider: SdkTracerProvider,
    _guard: DefaultGuard,
}

pub fn record_spans() -> Spans {
    let exporter = InMemorySpanExporter::default();
    let provider = SdkTracerProvider::builder()
        .with_simple_exporter(exporter.clone())
        .build();
    let subscriber = tracing_subscriber::registry()
        .with(tracing_opentelemetry::layer().with_tracer(provider.tracer("storage-tests")));
    Spans {
        exporter,
        _provider: provider,
        _guard: tracing::subscriber::set_default(subscriber),
    }
}

impl Spans {
    pub fn finished(&self) -> Vec<SpanData> {
        self.exporter.get_finished_spans().expect("spans readable")
    }

    pub fn reset(&self) {
        self.exporter.reset();
    }
}

/// Names of the finished spans, in finish order.
pub fn span_names(spans: &[SpanData]) -> Vec<String> {
    spans.iter().map(|span| span.name.to_string()).collect()
}

/// A context for a use case that is not authenticated: storage never reads the principal.
pub fn ctx() -> Context {
    Context::anonymous()
}

pub async fn count(pool: &PgPool, table: &str) -> i64 {
    sqlx::query_scalar::<_, i64>(AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
        .fetch_one(pool)
        .await
        .expect("count runs")
}

/// Seeds the author every course refers to.
pub async fn database_with_author(max_connections: u32) -> Db {
    let db = database(max_connections).await;
    storage::PgAuthorRepository::new(&db)
        .save(&ctx(), &author(AUTHOR_ID, "Ada"))
        .await
        .expect("author seeded");
    db
}
