//! The bus decorators: one span and one duration sample per command or query, with business and internal outcomes.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use async_trait::async_trait;
use bus::{InMemoryCommandBus, InMemoryQueryBus};
use domain::DomainError;
use kit::{BoxError, Command, CommandBusExt as _, CommandHandler, Context, Query, QueryBusExt as _, QueryHandler};
use opentelemetry::KeyValue;
use opentelemetry::trace::Status;
use opentelemetry_sdk::trace::SpanData;
use telemetry::testing::{HistogramPoint, TelemetryRecorder};
use telemetry::{InstrumentedCommandBus, InstrumentedQueryBus};

struct CreateCourse;

impl Command for CreateCourse {
    const TYPE: &'static str = "create_course";
}

struct FindCourse;

impl Query<String> for FindCourse {
    const TYPE: &'static str = "find_course";
}

type CommandOutcome = fn() -> Result<(), BoxError>;

/// Answers every command with the outcome it is built with.
struct Answers(CommandOutcome);

#[async_trait]
impl CommandHandler<CreateCourse> for Answers {
    async fn handle(&self, _ctx: &Context, _command: CreateCourse) -> Result<(), BoxError> {
        (self.0)()
    }
}

struct Replies(fn() -> Result<String, BoxError>);

#[async_trait]
impl QueryHandler<FindCourse, String> for Replies {
    async fn handle(&self, _ctx: &Context, _query: FindCourse) -> Result<String, BoxError> {
        (self.0)()
    }
}

fn pairs(attributes: &[KeyValue]) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = attributes
        .iter()
        .map(|attribute| (attribute.key.as_str().to_owned(), attribute.value.as_str().into_owned()))
        .collect();
    pairs.sort();
    pairs
}

fn expected(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut expected: Vec<(String, String)> = pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    expected.sort();
    expected
}

fn command_bus(outcome: CommandOutcome, recorder: &TelemetryRecorder) -> InstrumentedCommandBus<InMemoryCommandBus> {
    let mut inner = InMemoryCommandBus::default();
    inner.register::<CreateCourse, _>(Answers(outcome)).expect("registered");
    InstrumentedCommandBus::new(inner, recorder.telemetry())
}

fn query_bus(
    outcome: fn() -> Result<String, BoxError>,
    recorder: &TelemetryRecorder,
) -> InstrumentedQueryBus<InMemoryQueryBus> {
    let mut inner = InMemoryQueryBus::default();
    inner
        .register::<FindCourse, String, _>(Replies(outcome))
        .expect("registered");
    InstrumentedQueryBus::new(inner, recorder.telemetry())
}

fn only_span(recorder: &TelemetryRecorder) -> SpanData {
    let mut spans = recorder.spans();
    assert_eq!(spans.len(), 1, "exactly one span per dispatch");
    spans.remove(0)
}

fn only_sample(points: Vec<HistogramPoint>) -> HistogramPoint {
    assert_eq!(points.len(), 1, "exactly one duration series per dispatch");
    points.into_iter().next().expect("one point")
}

#[tokio::test]
async fn a_command_records_one_span_and_one_sample_labelled_by_type_and_outcome() {
    let recorder = TelemetryRecorder::new();
    let bus = command_bus(|| Ok(()), &recorder);

    bus.dispatch(&Context::anonymous(), CreateCourse)
        .await
        .expect("handled");

    let span = only_span(&recorder);
    assert_eq!(span.name, "app.command create_course");
    assert_eq!(
        pairs(&span.attributes),
        expected(&[("app.command.type", "create_course"), ("app.outcome", "ok")])
    );
    assert_eq!(span.status, Status::Unset);
    let sample = only_sample(recorder.histogram("app.command.duration"));
    assert_eq!(sample.count, 1);
    assert_eq!(
        pairs(&sample.attributes),
        expected(&[("app.command.type", "create_course"), ("app.outcome", "ok")])
    );
}

#[tokio::test]
async fn a_query_returns_its_answer_and_records_one_span_and_one_sample() {
    let recorder = TelemetryRecorder::new();
    let bus = query_bus(|| Ok("Algebra".to_owned()), &recorder);

    let answer: String = bus.ask(&Context::anonymous(), FindCourse).await.expect("answered");

    assert_eq!(answer, "Algebra");
    let span = only_span(&recorder);
    assert_eq!(span.name, "app.query find_course");
    assert_eq!(
        pairs(&span.attributes),
        expected(&[("app.query.type", "find_course"), ("app.outcome", "ok")])
    );
    let sample = only_sample(recorder.histogram("app.query.duration"));
    assert_eq!(sample.count, 1);
}

#[tokio::test]
async fn a_business_error_is_an_outcome_and_does_not_fail_the_span() {
    let cases: [(CommandOutcome, &str); 3] = [
        (|| Err(Box::new(DomainError::CourseNotFound)), "not_found"),
        (|| Err(Box::new(DomainError::EmptyCourseName)), "bad_user_input"),
        (|| Err(Box::new(DomainError::AuthorAlreadyExists)), "conflict"),
    ];
    for (outcome, label) in cases {
        let recorder = TelemetryRecorder::new();
        let bus = command_bus(outcome, &recorder);

        bus.dispatch(&Context::anonymous(), CreateCourse)
            .await
            .expect_err("the handler fails");

        let span = only_span(&recorder);
        assert_eq!(
            pairs(&span.attributes),
            expected(&[("app.command.type", "create_course"), ("app.outcome", label)]),
            "outcome {label}"
        );
        assert_eq!(span.status, Status::Unset, "outcome {label} must not fail the span");
        assert!(span.events.is_empty(), "no exception event for a business error");
        let sample = only_sample(recorder.histogram("app.command.duration"));
        assert!(pairs(&sample.attributes).contains(&("app.outcome".to_owned(), label.to_owned())));
    }
}

#[tokio::test]
async fn an_unknown_error_is_internal_and_fails_the_span_without_leaking_its_text() {
    let recorder = TelemetryRecorder::new();
    let bus = command_bus(
        || Err(Box::new(std::io::Error::other("connection refused: password=hunter2"))),
        &recorder,
    );

    bus.dispatch(&Context::anonymous(), CreateCourse)
        .await
        .expect_err("the handler fails");

    let span = only_span(&recorder);
    assert!(pairs(&span.attributes).contains(&("app.outcome".to_owned(), "internal".to_owned())));
    assert_eq!(span.status, Status::error("internal error"));
    let text = format!("{:?}", span.attributes);
    assert!(!text.contains("hunter2"));
}

#[tokio::test]
async fn a_command_with_no_handler_is_internal() {
    let recorder = TelemetryRecorder::new();
    let bus = InstrumentedCommandBus::new(InMemoryCommandBus::default(), recorder.telemetry());

    bus.dispatch(&Context::anonymous(), CreateCourse)
        .await
        .expect_err("nothing is registered");

    assert_eq!(only_span(&recorder).status, Status::error("internal error"));
}

#[tokio::test]
async fn a_query_business_error_is_not_found_and_does_not_fail_the_span() {
    let recorder = TelemetryRecorder::new();
    let bus = query_bus(|| Err(Box::new(DomainError::CourseNotFound)), &recorder);

    bus.ask::<FindCourse, String>(&Context::anonymous(), FindCourse)
        .await
        .expect_err("not found");

    let span = only_span(&recorder);
    assert!(pairs(&span.attributes).contains(&("app.outcome".to_owned(), "not_found".to_owned())));
    assert_eq!(span.status, Status::Unset);
}
