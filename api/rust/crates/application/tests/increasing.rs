#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;

use application::increasing::{CounterService, IncreaseOnCourseCreated};
use kit::{Context, DomainEvent, EventHandler};
use std::time::UNIX_EPOCH;

fn event(type_name: &'static str, aggregate: &str) -> DomainEvent {
    DomainEvent {
        type_name,
        id: "e-1".to_owned(),
        occurred_on: UNIX_EPOCH,
        aggregate_id: aggregate.to_owned(),
        payload: "{}".to_owned(),
    }
}

#[tokio::test]
async fn delivering_the_same_course_twice_counts_it_once() {
    let counter = Arc::new(CounterService::default());
    let handler = IncreaseOnCourseCreated::new(Arc::clone(&counter));
    let created = event("course.created", "33333333-3333-4333-8333-333333333333");

    handler.handle(&Context::anonymous(), &created).await.expect("handled");
    handler
        .handle(&Context::anonymous(), &created)
        .await
        .expect("handled again");

    assert_eq!(counter.total(), 1);
}

#[tokio::test]
async fn counts_each_distinct_course() {
    let counter = Arc::new(CounterService::default());
    let handler = IncreaseOnCourseCreated::new(Arc::clone(&counter));
    handler
        .handle(&Context::anonymous(), &event("course.created", "a"))
        .await
        .expect("handled");
    handler
        .handle(&Context::anonymous(), &event("course.created", "b"))
        .await
        .expect("handled");
    assert_eq!(counter.total(), 2);
}

#[tokio::test]
async fn refuses_an_event_it_does_not_understand_and_counts_nothing() {
    let counter = Arc::new(CounterService::default());
    let handler = IncreaseOnCourseCreated::new(Arc::clone(&counter));
    let outcome = handler
        .handle(&Context::anonymous(), &event("author.registered", "a"))
        .await;
    assert!(outcome.is_err());
    assert_eq!(counter.total(), 0);
}
