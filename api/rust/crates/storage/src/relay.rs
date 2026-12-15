//! The outbox relay: delivers pending events to the publisher. Delivery is at-least-once: a failed event stays pending.

use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex, PoisonError};
use std::time::{Duration, SystemTime};

use kit::{BoxError, Context, DomainEvent, EventPublisher, Transactor, TxFuture, TxWork};
use opentelemetry::propagation::TextMapPropagator;
use opentelemetry::trace::TraceContextExt;
use opentelemetry::{KeyValue, metrics::Counter, metrics::ObservableGauge};
use time::OffsetDateTime;
use tokio_util::sync::CancellationToken;
use tracing::{Instrument, Span};
use tracing_opentelemetry::OpenTelemetrySpanExt;

use crate::db::{Db, DbError};
use crate::telemetry::{Carrier, Telemetry};
use crate::transactor::PgTransactor;

/// An outbox row as a decoder sees it.
pub struct StoredEvent {
    pub event_id: String,
    pub occurred_on: SystemTime,
    /// The event's JSON payload, as stored.
    pub payload: String,
}

/// Rebuilds the domain event of one event type. An error is a delivery failure.
pub type Decoder = fn(&StoredEvent) -> Result<DomainEvent, BoxError>;

/// One decoder per event type, keyed by `DomainEvent::type_name`.
pub type DecoderMap = HashMap<&'static str, Decoder>;

const PENDING: &str = "SELECT id, event_type, event_id::text AS event_id, occurred_on, payload, trace_context \
                       FROM outbox WHERE published_at IS NULL ORDER BY id LIMIT $1 FOR UPDATE SKIP LOCKED";
const MARK_PUBLISHED: &str = "UPDATE outbox SET published_at = now() WHERE id = ANY($1)";
const SAVEPOINT: &str = "SAVEPOINT outbox_event";
const RELEASE: &str = "RELEASE SAVEPOINT outbox_event";
const ROLLBACK_TO: &str = "ROLLBACK TO SAVEPOINT outbox_event";
const GAUGES: &str = "SELECT count(*) AS pending, \
                      coalesce(extract(epoch FROM now() - min(occurred_on)), 0)::float8 AS oldest_age \
                      FROM outbox WHERE published_at IS NULL";

#[derive(sqlx::FromRow)]
struct PendingRow {
    id: i64,
    event_type: String,
    event_id: String,
    occurred_on: OffsetDateTime,
    payload: serde_json::Value,
    trace_context: serde_json::Value,
}

#[derive(sqlx::FromRow)]
struct GaugeRow {
    pending: i64,
    oldest_age: f64,
}

/// The gauges' last reading. Observable callbacks are synchronous, so the run loop refreshes this instead.
#[derive(Default)]
struct Snapshot {
    pending: i64,
    oldest_age: f64,
}

/// What one batch did: the events it delivered, and the first failure that stopped it.
#[derive(Default)]
struct Progress {
    delivered: usize,
    failure: Option<BoxError>,
}

enum Delivery {
    Delivered,
    Failed(BoxError),
}

struct Inner {
    db: Db,
    transactor: PgTransactor,
    publisher: Arc<dyn EventPublisher>,
    decoders: DecoderMap,
    propagator: Arc<dyn TextMapPropagator + Send + Sync>,
    published: Counter<u64>,
    failed: Counter<u64>,
    batch_size: usize,
}

/// Drains the outbox into the publisher. A failing event stops its batch; the events before it commit.
/// Each delivery gets its own span, linked (not parented) to the producer's trace. Polling creates no spans.
/// shortcut: a poison event blocks the queue behind it, add an attempts column and a dead-letter table when it happens.
pub struct Relay {
    inner: Arc<Inner>,
    interval: Duration,
    snapshot: Arc<StdMutex<Snapshot>>,
    // Kept alive: the instruments unregister their callbacks when dropped.
    _gauges: (ObservableGauge<i64>, ObservableGauge<f64>),
}

impl Relay {
    /// `batch_size` is clamped to at least one event; `interval` is the pause after the outbox is empty.
    #[must_use]
    pub fn new(
        db: &Db,
        decoders: DecoderMap,
        publisher: Arc<dyn EventPublisher>,
        telemetry: &Telemetry,
        batch_size: usize,
        interval: Duration,
    ) -> Self {
        let meter = &telemetry.meter;
        let snapshot = Arc::new(StdMutex::new(Snapshot::default()));
        let pending_reading = Arc::clone(&snapshot);
        let pending = meter
            .i64_observable_gauge("outbox.pending")
            .with_description("Events waiting in the outbox.")
            .with_callback(move |observer| {
                let reading = pending_reading.lock().unwrap_or_else(PoisonError::into_inner);
                observer.observe(reading.pending, &[]);
            })
            .build();
        let oldest_reading = Arc::clone(&snapshot);
        let oldest = meter
            .f64_observable_gauge("outbox.oldest.age")
            .with_unit("s")
            .with_description("Age of the oldest event waiting in the outbox.")
            .with_callback(move |observer| {
                let reading = oldest_reading.lock().unwrap_or_else(PoisonError::into_inner);
                observer.observe(reading.oldest_age, &[]);
            })
            .build();
        let inner = Inner {
            db: db.clone(),
            transactor: PgTransactor::new(db),
            publisher,
            decoders,
            propagator: Arc::clone(&telemetry.propagator),
            published: meter
                .u64_counter("outbox.events.published")
                .with_description("Outbox events delivered to the publisher.")
                .build(),
            failed: meter
                .u64_counter("outbox.events.failed")
                .with_description("Outbox events whose delivery failed; they stay pending and are retried.")
                .build(),
            batch_size: batch_size.max(1),
        };
        Self {
            inner: Arc::new(inner),
            interval,
            snapshot,
            _gauges: (pending, oldest),
        }
    }

    /// Delivers one batch in one transaction and returns how many events it delivered.
    ///
    /// # Errors
    /// The first failing delivery's error, returned after its batch's progress has committed. A database failure
    /// rolls the whole batch back and is returned as is.
    pub async fn drain(&self, ctx: &Context) -> Result<usize, BoxError> {
        let progress = Arc::new(StdMutex::new(Progress::default()));
        let inner = Arc::clone(&self.inner);
        let shared = Arc::clone(&progress);
        let work = into_work(move |ctx| {
            Box::pin(async move {
                let outcome = inner.deliver_batch(ctx).await?;
                *shared.lock().unwrap_or_else(PoisonError::into_inner) = outcome;
                Ok(())
            })
        });
        self.inner.transactor.run(ctx, work).await?;
        let mut progress = progress.lock().unwrap_or_else(PoisonError::into_inner);
        match progress.failure.take() {
            Some(error) => Err(error),
            None => Ok(progress.delivered),
        }
    }

    /// Drains batches while they are full, then waits `interval`. Returns once `cancel` fires.
    pub async fn run(&self, cancel: CancellationToken) {
        let ctx = Context {
            principal: None,
            cancel: cancel.clone(),
        };
        loop {
            loop {
                let delivered = match self.drain(&ctx).await {
                    Ok(delivered) => delivered,
                    Err(_) if cancel.is_cancelled() => return,
                    Err(error) => {
                        tracing::error!(error = %error, "outbox drain failed");
                        0
                    }
                };
                if delivered < self.inner.batch_size || cancel.is_cancelled() {
                    break;
                }
            }
            if let Err(error) = self.refresh_gauges(&ctx).await {
                if cancel.is_cancelled() {
                    return;
                }
                tracing::error!(error = %error, "outbox gauges refresh failed");
            }
            tokio::select! {
                () = cancel.cancelled() => return,
                () = tokio::time::sleep(self.interval) => {}
            }
        }
    }

    async fn refresh_gauges(&self, ctx: &Context) -> Result<(), DbError> {
        let row: GaugeRow = self
            .inner
            .db
            .fetch_one(ctx, "outbox.gauges", sqlx::query_as::<_, GaugeRow>(GAUGES))
            .await?;
        *self.snapshot.lock().unwrap_or_else(PoisonError::into_inner) = Snapshot {
            pending: row.pending,
            oldest_age: row.oldest_age,
        };
        Ok(())
    }
}

/// Boxes transaction work. Going through a generic function gives the closure its higher-ranked signature.
fn into_work<F>(work: F) -> TxWork
where
    F: for<'a> FnOnce(&'a Context) -> TxFuture<'a> + Send + 'static,
{
    Box::new(work)
}

impl Inner {
    /// Runs inside the batch transaction. Only database failures return `Err`; a failed delivery is progress.
    async fn deliver_batch(&self, ctx: &Context) -> Result<Progress, BoxError> {
        let limit = i64::try_from(self.batch_size)?;
        let rows: Vec<PendingRow> = self
            .db
            .fetch_all(
                ctx,
                "outbox.pending",
                sqlx::query_as::<_, PendingRow>(PENDING).bind(limit),
            )
            .await?;
        let mut progress = Progress::default();
        let mut done = Vec::with_capacity(rows.len());
        for row in &rows {
            match self.deliver(ctx, row).await? {
                Delivery::Delivered => done.push(row.id),
                Delivery::Failed(error) => {
                    progress.failure = Some(error);
                    break;
                }
            }
        }
        progress.delivered = done.len();
        if !done.is_empty() {
            self.db
                .execute(ctx, "outbox.mark_published", sqlx::query(MARK_PUBLISHED).bind(done))
                .await?;
        }
        Ok(progress)
    }

    /// Delivers one event inside a savepoint, so a subscriber's own writes roll back with its failure.
    async fn deliver(&self, ctx: &Context, row: &PendingRow) -> Result<Delivery, DbError> {
        let span = self.delivery_span(row);
        let attributes = [KeyValue::new("event.type", row.event_type.clone())];
        self.db.execute(ctx, "outbox.savepoint", sqlx::query(SAVEPOINT)).await?;
        match self.deliver_event(ctx, row).instrument(span.clone()).await {
            Ok(()) => {
                self.db.execute(ctx, "outbox.release", sqlx::query(RELEASE)).await?;
                self.published.add(1, &attributes);
                Ok(Delivery::Delivered)
            }
            Err(error) => {
                self.db
                    .execute(ctx, "outbox.rollback_to", sqlx::query(ROLLBACK_TO))
                    .await?;
                span.record("otel.status_code", "ERROR");
                tracing::error!(parent: &span, error = %error, "outbox delivery failed");
                self.failed.add(1, &attributes);
                Ok(Delivery::Failed(error))
            }
        }
    }

    async fn deliver_event(&self, ctx: &Context, row: &PendingRow) -> Result<(), BoxError> {
        let decoder = self
            .decoders
            .get(row.event_type.as_str())
            .ok_or_else(|| format!("no decoder for event type {}", row.event_type))?;
        let event = decoder(&StoredEvent {
            event_id: row.event_id.clone(),
            occurred_on: SystemTime::from(row.occurred_on),
            payload: row.payload.to_string(),
        })?;
        self.publisher.publish(ctx, std::slice::from_ref(&event)).await
    }

    /// A root span linked to the producer's trace: a delivery is its own unit of work, not a child of the request.
    fn delivery_span(&self, row: &PendingRow) -> Span {
        let name = format!("outbox publish {}", row.event_type);
        let span = tracing::info_span!(
            parent: None,
            "outbox publish",
            otel.name = name.as_str(),
            otel.kind = "producer",
            "event.type" = row.event_type.as_str(),
            otel.status_code = tracing::field::Empty,
        );
        let carrier = Carrier::from_json(&row.trace_context);
        let producer = self.propagator.extract(&carrier).span().span_context().clone();
        if producer.is_valid() {
            span.add_link(producer);
        }
        span
    }
}
