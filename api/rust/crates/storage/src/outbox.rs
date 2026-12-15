//! The transactional outbox: events are written in the caller's transaction, next to the aggregate they describe.

use std::sync::Arc;

use async_trait::async_trait;
use kit::{BoxError, Context, DomainEvent, EventPublisher};
use opentelemetry::propagation::TextMapPropagator;
use time::OffsetDateTime;
use tracing::Span;
use tracing_opentelemetry::OpenTelemetrySpanExt;

use crate::db::Db;
use crate::telemetry::{Carrier, Telemetry};

const INSERT: &str = "INSERT INTO outbox (event_id, event_type, payload, occurred_on, trace_context) \
                      VALUES ($1::uuid, $2, $3, $4, $5)";

/// Stores events in the ambient transaction when there is one, so they commit or roll back with the aggregate.
/// Outside a transaction each insert commits on its own. Each row keeps the trace context of the publishing span,
/// so the relay can link its delivery span to the producer's trace.
#[derive(Clone)]
pub struct Outbox {
    db: Db,
    propagator: Arc<dyn TextMapPropagator + Send + Sync>,
}

impl Outbox {
    #[must_use]
    pub fn new(db: &Db, telemetry: &Telemetry) -> Self {
        Self {
            db: db.clone(),
            propagator: Arc::clone(&telemetry.propagator),
        }
    }

    fn trace_context(&self) -> serde_json::Value {
        let mut carrier = Carrier::default();
        self.propagator.inject_context(&Span::current().context(), &mut carrier);
        carrier.to_json()
    }
}

#[async_trait]
impl EventPublisher for Outbox {
    /// The event id must be UUID text and the payload JSON text: the storage columns are `uuid` and `jsonb`.
    async fn publish(&self, ctx: &Context, events: &[DomainEvent]) -> Result<(), BoxError> {
        if events.is_empty() {
            return Ok(());
        }
        let trace_context = self.trace_context();
        for event in events {
            let payload: serde_json::Value = serde_json::from_str(&event.payload)?;
            let query = sqlx::query(INSERT)
                .bind(&event.id)
                .bind(event.type_name)
                .bind(payload)
                .bind(OffsetDateTime::from(event.occurred_on))
                .bind(trace_context.clone());
            self.db.execute(ctx, "outbox.insert", query).await?;
        }
        Ok(())
    }
}
