use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex as StdMutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use domain::{COURSE_CREATED, CourseRepository};
use kit::{BoxError, Context, DomainEvent, EventPublisher, Transactor};
use opentelemetry::metrics::MeterProvider;
use opentelemetry::trace::{SpanId, TraceContextExt};
use opentelemetry_sdk::metrics::data::{ResourceMetrics, ScopeMetrics};
use opentelemetry_sdk::metrics::{InMemoryMetricExporter, PeriodicReader, SdkMeterProvider};
use storage::{Db, Decoder, DecoderMap, Outbox, PgCourseRepository, PgTransactor, Relay, StoredEvent, Telemetry};
use tokio_util::sync::CancellationToken;
use tracing::Instrument;
use tracing_opentelemetry::OpenTelemetrySpanExt;

use crate::common::{
    AUTHOR_ID, block_on, count, course, ctx, database_with_author, record_spans, skip, span_names, telemetry, uuid,
    work,
};

fn decoders() -> DecoderMap {
    HashMap::from([(COURSE_CREATED, decode_course_created as Decoder)])
}

/// Rebuilds the event the way the composition root will: the payload is the stored JSON.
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

/// One course-created event per course id in `ids`, as the domain records them.
fn events(ids: std::ops::RangeInclusive<u32>) -> Vec<DomainEvent> {
    ids.map(|n| course(&uuid(n), AUTHOR_ID).pull_events())
        .flat_map(IntoIterator::into_iter)
        .collect()
}

fn relay(db: &Db, publisher: Arc<dyn EventPublisher>, batch_size: usize) -> Relay {
    Relay::new(
        db,
        decoders(),
        publisher,
        &telemetry(),
        batch_size,
        Duration::from_millis(10),
    )
}

fn relay_with(db: &Db, telemetry: &Telemetry, publisher: Arc<dyn EventPublisher>) -> Relay {
    Relay::new(db, decoders(), publisher, telemetry, 100, Duration::from_millis(10))
}

async fn pending(db: &Db) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM outbox WHERE published_at IS NULL")
        .fetch_one(db.pool())
        .await
        .expect("pending counted")
}

/// Records the event ids it delivers. `fail_once` makes the delivery of one event fail, as an unavailable
/// subscriber would.
#[derive(Default)]
struct Recorder {
    received: StdMutex<Vec<String>>,
    fail_once: StdMutex<Option<String>>,
}

impl Recorder {
    fn failing_on(id: &str) -> Self {
        Self {
            received: StdMutex::default(),
            fail_once: StdMutex::new(Some(id.to_owned())),
        }
    }

    fn received(&self) -> Vec<String> {
        self.received.lock().expect("lock").clone()
    }
}

#[async_trait]
impl EventPublisher for Recorder {
    async fn publish(&self, _ctx: &Context, events: &[DomainEvent]) -> Result<(), BoxError> {
        for event in events {
            let mut fail_once = self.fail_once.lock().expect("lock");
            if fail_once.as_deref() == Some(event.id.as_str()) {
                *fail_once = None;
                return Err("subscriber unavailable".into());
            }
            self.received.lock().expect("lock").push(event.id.clone());
        }
        Ok(())
    }
}

/// Writes an author for every event, and fails on every event after the first, after the write.
struct WritesThenFailsAfterFirst {
    db: Db,
    calls: AtomicUsize,
}

#[async_trait]
impl EventPublisher for WritesThenFailsAfterFirst {
    async fn publish(&self, ctx: &Context, events: &[DomainEvent]) -> Result<(), BoxError> {
        if self.calls.fetch_add(1, Ordering::Relaxed) == 0 {
            return Ok(());
        }
        for _ in events {
            let write = sqlx::query("INSERT INTO authors (id, name) VALUES ($1::uuid, $2)")
                .bind(uuid(7_000))
                .bind("half written");
            self.db.execute(ctx, "test.subscriber_write", write).await?;
        }
        Err("subscriber failed after writing".into())
    }
}

/// Cancels the relay while it delivers, as a shutdown signal arriving mid-batch would.
struct CancelsWhenPublishing(CancellationToken);

#[async_trait]
impl EventPublisher for CancelsWhenPublishing {
    async fn publish(&self, _ctx: &Context, _events: &[DomainEvent]) -> Result<(), BoxError> {
        self.0.cancel();
        Ok(())
    }
}

async fn drain_all(relay: &Relay) -> Result<usize, BoxError> {
    let mut total = 0;
    loop {
        let delivered = relay.drain(&ctx()).await?;
        if delivered == 0 {
            return Ok(total);
        }
        total += delivered;
    }
}

#[test]
fn each_event_is_delivered_once_and_then_marked_published() {
    if skip() {
        return;
    }
    block_on(async {
        let db = database_with_author(3).await;
        let published = events(1..=3);
        Outbox::new(&db, &telemetry())
            .publish(&ctx(), &published)
            .await
            .expect("events stored");
        let recorder = Arc::new(Recorder::default());
        let relay = relay(&db, recorder.clone(), 100);

        assert_eq!(relay.drain(&ctx()).await.expect("first drain"), 3);
        assert_eq!(relay.drain(&ctx()).await.expect("second drain"), 0);

        let expected: Vec<String> = published.iter().map(|event| event.id.clone()).collect();
        assert_eq!(recorder.received(), expected);
        assert_eq!(pending(&db).await, 0);
    });
}

#[test]
fn a_failed_delivery_stays_pending_and_is_delivered_on_the_next_drain_in_order() {
    if skip() {
        return;
    }
    block_on(async {
        let db = database_with_author(3).await;
        let published = events(1..=3);
        Outbox::new(&db, &telemetry())
            .publish(&ctx(), &published)
            .await
            .expect("events stored");
        let recorder = Arc::new(Recorder::failing_on(&published[1].id));
        let relay = relay(&db, recorder.clone(), 100);

        let error = relay.drain(&ctx()).await.expect_err("second delivery fails");

        assert_eq!(error.to_string(), "subscriber unavailable");
        assert_eq!(recorder.received(), vec![published[0].id.clone()]);
        assert_eq!(pending(&db).await, 2);
        assert_eq!(relay.drain(&ctx()).await.expect("retry"), 2);
        let expected: Vec<String> = published.iter().map(|event| event.id.clone()).collect();
        assert_eq!(recorder.received(), expected);
    });
}

#[test]
fn a_failed_subscriber_loses_its_own_writes_but_the_events_before_it_commit() {
    if skip() {
        return;
    }
    block_on(async {
        let db = database_with_author(3).await;
        Outbox::new(&db, &telemetry())
            .publish(&ctx(), &events(1..=2))
            .await
            .expect("events stored");
        let publisher = Arc::new(WritesThenFailsAfterFirst {
            db: db.clone(),
            calls: AtomicUsize::new(0),
        });
        let relay = relay(&db, publisher, 100);

        assert!(relay.drain(&ctx()).await.is_err());

        let halves: i64 = sqlx::query_scalar("SELECT count(*) FROM authors WHERE name = 'half written'")
            .fetch_one(db.pool())
            .await
            .expect("authors counted");
        assert_eq!(halves, 0);
        assert_eq!(pending(&db).await, 1);
    });
}

#[test]
fn two_relays_draining_at_once_deliver_every_event_exactly_once() {
    if skip() {
        return;
    }
    block_on(async {
        let db = database_with_author(4).await;
        let published = events(1..=40);
        Outbox::new(&db, &telemetry())
            .publish(&ctx(), &published)
            .await
            .expect("events stored");
        let recorder = Arc::new(Recorder::default());
        let first = relay(&db, recorder.clone(), 4);
        let second = relay(&db, recorder.clone(), 4);

        let (a, b) = tokio::join!(drain_all(&first), drain_all(&second));

        a.expect("first relay");
        b.expect("second relay");
        let mut received = recorder.received();
        received.sort();
        let mut expected: Vec<String> = published.iter().map(|event| event.id.clone()).collect();
        expected.sort();
        assert_eq!(received, expected);
    });
}

#[test]
fn each_delivery_span_links_to_the_producer_trace_without_being_its_child() {
    if skip() {
        return;
    }
    block_on(async {
        let db = database_with_author(3).await;
        let spans = record_spans();
        let outbox = Outbox::new(&db, &telemetry());
        let request = tracing::info_span!("POST /courses");
        let producer_trace = request.context().span().span_context().trace_id();
        outbox
            .publish(&ctx(), &events(1..=1))
            .instrument(request.clone())
            .await
            .expect("event stored");
        spans.reset();

        relay(&db, Arc::new(Recorder::default()), 100)
            .drain(&ctx())
            .await
            .expect("delivered");

        let finished = spans.finished();
        assert_eq!(span_names(&finished), vec!["outbox publish course.created".to_owned()]);
        let delivery = &finished[0];
        let links = &delivery.links.links;
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].span_context.trace_id(), producer_trace);
        assert_ne!(delivery.span_context.trace_id(), producer_trace);
        assert_eq!(delivery.parent_span_id, SpanId::INVALID);
    });
}

#[test]
fn run_returns_promptly_once_cancelled_even_while_waiting_between_polls() {
    if skip() {
        return;
    }
    block_on(async {
        let db = database_with_author(2).await;
        Outbox::new(&db, &telemetry())
            .publish(&ctx(), &events(1..=2))
            .await
            .expect("events stored");
        let cancel = CancellationToken::new();
        let relay = Relay::new(
            &db,
            decoders(),
            Arc::new(CancelsWhenPublishing(cancel.clone())),
            &telemetry(),
            100,
            Duration::from_secs(60),
        );

        tokio::time::timeout(Duration::from_secs(5), relay.run(cancel))
            .await
            .expect("run returns once cancelled");
    });
}

#[test]
fn the_outbox_instruments_are_exported_under_the_names_dashboards_use() {
    if skip() {
        return;
    }
    block_on(async {
        let db = database_with_author(3).await;
        let exporter = InMemoryMetricExporter::default();
        let provider = SdkMeterProvider::builder()
            .with_reader(PeriodicReader::builder(exporter.clone()).build())
            .build();
        let telemetry = Telemetry {
            meter: provider.meter("storage-tests"),
            ..crate::common::telemetry()
        };
        Outbox::new(&db, &telemetry)
            .publish(&ctx(), &events(1..=2))
            .await
            .expect("events stored");
        let relay = relay_with(&db, &telemetry, Arc::new(Recorder::default()));
        relay.drain(&ctx()).await.expect("delivered");

        provider.force_flush().expect("metrics flushed");
        let names: Vec<String> = exporter
            .get_finished_metrics()
            .expect("metrics exported")
            .iter()
            .flat_map(ResourceMetrics::scope_metrics)
            .flat_map(ScopeMetrics::metrics)
            .map(|metric| metric.name().to_owned())
            .collect();
        for expected in ["outbox.events.published", "outbox.pending", "outbox.oldest.age"] {
            assert!(
                names.iter().any(|name| name == expected),
                "{expected} missing from {names:?}"
            );
        }
    });
}

#[test]
fn an_outbox_event_commits_and_rolls_back_together_with_its_aggregate() {
    if skip() {
        return;
    }
    block_on(async {
        let db = database_with_author(3).await;
        let transactor = PgTransactor::new(&db);
        let save_and_publish = |id: u32, fail: bool| {
            let courses = PgCourseRepository::new(&db);
            let outbox = Outbox::new(&db, &telemetry());
            work(move |tx| {
                Box::pin(async move {
                    let mut created = course(&uuid(id), AUTHOR_ID);
                    courses.save(tx, &created).await?;
                    outbox.publish(tx, &created.pull_events()).await?;
                    if fail {
                        return Err("the request failed after the save".into());
                    }
                    Ok(())
                })
            })
        };

        transactor
            .run(&ctx(), save_and_publish(1, true))
            .await
            .expect_err("the work fails");
        assert_eq!(count(db.pool(), "courses").await, 0);
        assert_eq!(count(db.pool(), "outbox").await, 0);

        transactor
            .run(&ctx(), save_and_publish(2, false))
            .await
            .expect("the work commits");
        assert_eq!(count(db.pool(), "courses").await, 1);
        assert_eq!(count(db.pool(), "outbox").await, 1);
    });
}
