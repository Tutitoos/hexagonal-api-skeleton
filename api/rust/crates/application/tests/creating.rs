#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;

use application::AppError;
use application::creating::{CourseDeps, CourseService, CreateCourseCommand, CreateCourseHandler};
use domain::{CourseRepository, DomainError};
use kit::{AuthError, BoxError, CommandHandler, Context, EventPublisher, Transactor};
use testkit::{
    ADMIN_ID, AUTHOR_ID, COURSE_ID, FakeCourseRepository, FakeEventPublisher, FakeTransactor, FixedClock,
    OTHER_AUTHOR_ID, SequentialIds, as_user,
};

struct Harness {
    courses: Arc<FakeCourseRepository>,
    publisher: Arc<FakeEventPublisher>,
    transactor: Arc<FakeTransactor>,
    handler: CreateCourseHandler,
}

fn harness() -> Harness {
    let courses = Arc::new(FakeCourseRepository::default());
    let publisher = Arc::new(FakeEventPublisher::default());
    let transactor = Arc::new(FakeTransactor::default());
    let deps = CourseDeps {
        courses: Arc::clone(&courses) as Arc<dyn CourseRepository>,
        publisher: Arc::clone(&publisher) as Arc<dyn EventPublisher>,
        transactor: Arc::clone(&transactor) as Arc<dyn Transactor>,
        clock: Arc::new(FixedClock::default()),
        ids: Arc::new(SequentialIds::default()),
    };
    Harness {
        courses,
        publisher,
        transactor,
        handler: CreateCourseHandler::new(CourseService::new(deps)),
    }
}

fn command(author_id: &str) -> CreateCourseCommand {
    CreateCourseCommand {
        id: COURSE_ID.to_owned(),
        name: "Hexagonal".to_owned(),
        duration: "4h".to_owned(),
        author_id: author_id.to_owned(),
    }
}

fn app_error(error: &BoxError) -> &AppError {
    error.downcast_ref::<AppError>().expect("handlers return AppError")
}

#[tokio::test]
async fn anonymous_caller_is_unauthenticated_and_touches_no_port() {
    let h = harness();
    let error = h
        .handler
        .handle(&Context::anonymous(), command(AUTHOR_ID))
        .await
        .expect_err("denied");
    assert!(matches!(app_error(&error), AppError::Auth(AuthError::Unauthenticated)));
    assert_eq!(*h.transactor.opened.lock().expect("lock"), 0);
    assert!(h.courses.saved.lock().expect("lock").is_empty());
}

#[tokio::test]
async fn caller_without_a_known_role_is_forbidden_before_validation() {
    let h = harness();
    let bad = CreateCourseCommand {
        id: "not-a-uuid".into(),
        name: String::new(),
        duration: String::new(),
        author_id: "x".into(),
    };
    let error = h
        .handler
        .handle(&as_user(AUTHOR_ID, &[]), bad)
        .await
        .expect_err("denied");
    assert!(matches!(app_error(&error), AppError::Auth(AuthError::Forbidden)));
    assert_eq!(*h.transactor.opened.lock().expect("lock"), 0);
}

#[tokio::test]
async fn author_cannot_create_for_another_author() {
    let h = harness();
    let error = h
        .handler
        .handle(&as_user(OTHER_AUTHOR_ID, &["author"]), command(AUTHOR_ID))
        .await
        .expect_err("denied");
    assert!(matches!(app_error(&error), AppError::Auth(AuthError::Forbidden)));
    assert!(h.publisher.published.lock().expect("lock").is_empty());
}

#[tokio::test]
async fn author_may_create_for_themselves_whatever_the_case_of_the_id() {
    let h = harness();
    h.handler
        .handle(&as_user(&AUTHOR_ID.to_uppercase(), &["author"]), command(AUTHOR_ID))
        .await
        .expect("allowed");
    assert_eq!(h.courses.saved.lock().expect("lock").len(), 1);
}

#[tokio::test]
async fn admin_may_create_for_anyone() {
    let h = harness();
    h.handler
        .handle(&as_user(ADMIN_ID, &["admin"]), command(OTHER_AUTHOR_ID))
        .await
        .expect("allowed");
    assert_eq!(h.courses.saved.lock().expect("lock").len(), 1);
}

#[tokio::test]
async fn saves_the_course_and_publishes_its_event_in_one_transaction() {
    let h = harness();
    h.handler
        .handle(&as_user(ADMIN_ID, &["admin"]), command(AUTHOR_ID))
        .await
        .expect("created");

    assert_eq!(*h.transactor.opened.lock().expect("lock"), 1);
    let events = h.publisher.published.lock().expect("lock");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].type_name, "course.created");
    assert_eq!(events[0].id, "event-1");
    assert_eq!(events[0].aggregate_id, COURSE_ID);
}

#[tokio::test]
async fn a_failed_save_publishes_nothing() {
    let h = harness();
    *h.courses.failure.lock().expect("lock") = Some(testkit::Failure::Infrastructure("db down"));

    let error = h
        .handler
        .handle(&as_user(ADMIN_ID, &["admin"]), command(AUTHOR_ID))
        .await
        .expect_err("fails");

    assert!(matches!(app_error(&error), AppError::Internal(_)));
    assert!(h.publisher.published.lock().expect("lock").is_empty());
}

#[tokio::test]
async fn a_duplicate_course_surfaces_its_domain_error_through_the_transaction() {
    let h = harness();
    *h.courses.failure.lock().expect("lock") = Some(testkit::Failure::Domain(DomainError::CourseAlreadyExists));

    let error = h
        .handler
        .handle(&as_user(ADMIN_ID, &["admin"]), command(AUTHOR_ID))
        .await
        .expect_err("fails");

    assert!(matches!(
        app_error(&error),
        AppError::Domain(DomainError::CourseAlreadyExists)
    ));
    assert!(h.publisher.published.lock().expect("lock").is_empty());
}

#[tokio::test]
async fn invalid_input_is_rejected_before_opening_a_transaction() {
    let h = harness();
    let bad = CreateCourseCommand {
        name: "  ".into(),
        ..command(AUTHOR_ID)
    };
    let error = h
        .handler
        .handle(&as_user(ADMIN_ID, &["admin"]), bad)
        .await
        .expect_err("invalid");
    assert!(matches!(
        app_error(&error),
        AppError::Domain(DomainError::EmptyCourseName)
    ));
    assert_eq!(*h.transactor.opened.lock().expect("lock"), 0);
}
