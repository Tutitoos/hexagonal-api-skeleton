#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;

use application::AppError;
use application::finding::{
    AuthorReader, AuthorResponse, AuthorsByIds, AuthorsByIdsHandler, CourseById, CourseByIdHandler, CourseReader,
    CourseResponse, Courses, CoursesHandler, MAX_PAGE_SIZE,
};
use domain::DomainError;
use kit::{AuthError, Context, QueryHandler};
use testkit::{AUTHOR_ID, COURSE_ID, FakeAuthorReader, FakeCourseReader, OTHER_AUTHOR_ID, as_user};

fn row(n: usize) -> CourseResponse {
    CourseResponse {
        id: format!("00000000-0000-4000-8000-{n:012}"),
        name: format!("Course {n}"),
        duration: "1h".to_owned(),
        author_id: AUTHOR_ID.to_owned(),
    }
}

fn reader(rows: Vec<CourseResponse>) -> Arc<FakeCourseReader> {
    Arc::new(FakeCourseReader {
        rows,
        ..FakeCourseReader::default()
    })
}

fn author() -> Context {
    as_user(AUTHOR_ID, &["author"])
}

fn app_error(error: &kit::BoxError) -> &AppError {
    error.downcast_ref::<AppError>().expect("handlers return AppError")
}

fn courses(first: i64, after: &str) -> Courses {
    Courses {
        first,
        after: after.to_owned(),
    }
}

#[tokio::test]
async fn course_by_id_requires_authentication_before_reading() {
    let fake = reader(vec![row(1)]);
    let handler = CourseByIdHandler::new(Arc::clone(&fake) as Arc<dyn CourseReader>);
    let query = CourseById {
        id: COURSE_ID.to_owned(),
    };
    let error = handler.handle(&Context::anonymous(), query).await.expect_err("denied");
    assert!(matches!(app_error(&error), AppError::Auth(AuthError::Unauthenticated)));
}

#[tokio::test]
async fn course_by_id_validates_the_id_before_reading() {
    let fake = reader(vec![row(1)]);
    let handler = CourseByIdHandler::new(fake as Arc<dyn CourseReader>);
    let error = handler
        .handle(&author(), CourseById { id: "nope".into() })
        .await
        .expect_err("invalid");
    assert!(matches!(
        app_error(&error),
        AppError::Domain(DomainError::InvalidCourseId)
    ));
}

#[tokio::test]
async fn course_by_id_answers_any_authenticated_caller_and_reports_missing_rows() {
    let handler = CourseByIdHandler::new(reader(vec![row(1)]) as Arc<dyn CourseReader>);
    let found = handler
        .handle(&as_user(OTHER_AUTHOR_ID, &["author"]), CourseById { id: row(1).id })
        .await;
    assert_eq!(found.expect("found"), row(1));
    let missing = handler
        .handle(&author(), CourseById { id: row(9).id })
        .await
        .expect_err("missing");
    assert!(matches!(
        app_error(&missing),
        AppError::Domain(DomainError::CourseNotFound)
    ));
}

#[tokio::test]
async fn courses_asks_for_first_plus_one_rows_and_reports_the_next_page() {
    let fake = reader(vec![row(1), row(2), row(3)]);
    let handler = CoursesHandler::new(Arc::clone(&fake) as Arc<dyn CourseReader>);

    let page = handler.handle(&author(), courses(2, "")).await.expect("page");

    assert_eq!(*fake.page_calls.lock().expect("lock"), vec![(None, 3)]);
    assert_eq!(page.items, vec![row(1), row(2)]);
    assert!(page.has_next_page);
    assert_eq!(page.end_cursor, row(2).id);
}

#[tokio::test]
async fn courses_reports_the_last_page_and_an_empty_cursor_when_nothing_is_left() {
    let handler = CoursesHandler::new(reader(vec![row(1)]) as Arc<dyn CourseReader>);
    let page = handler.handle(&author(), courses(2, "")).await.expect("page");
    assert!(!page.has_next_page);
    assert_eq!(page.end_cursor, row(1).id);

    let empty = CoursesHandler::new(reader(vec![]) as Arc<dyn CourseReader>);
    let page = empty.handle(&author(), courses(2, "")).await.expect("page");
    assert!(page.items.is_empty());
    assert_eq!(page.end_cursor, "");
    assert!(!page.has_next_page);
}

#[tokio::test]
async fn courses_continues_after_the_cursor_strictly() {
    let fake = reader(vec![row(1), row(2), row(3)]);
    let handler = CoursesHandler::new(Arc::clone(&fake) as Arc<dyn CourseReader>);
    let page = handler.handle(&author(), courses(5, &row(1).id)).await.expect("page");
    assert_eq!(page.items, vec![row(2), row(3)]);
    assert_eq!(*fake.page_calls.lock().expect("lock"), vec![(Some(row(1).id), 6)]);
}

#[tokio::test]
async fn courses_rejects_page_sizes_outside_one_to_the_maximum_without_reading() {
    let fake = reader(vec![row(1)]);
    let handler = CoursesHandler::new(Arc::clone(&fake) as Arc<dyn CourseReader>);
    let limit = i64::try_from(MAX_PAGE_SIZE).expect("fits");
    for first in [0, -1, limit + 1] {
        let error = handler
            .handle(&author(), courses(first, ""))
            .await
            .expect_err("rejected");
        assert!(matches!(app_error(&error), AppError::InvalidInput(message) if message.contains("between 1 and 100")));
    }
    assert!(fake.page_calls.lock().expect("lock").is_empty());
}

#[tokio::test]
async fn courses_accepts_the_maximum_page_size() {
    let handler = CoursesHandler::new(reader(vec![]) as Arc<dyn CourseReader>);
    let limit = i64::try_from(MAX_PAGE_SIZE).expect("fits");
    handler.handle(&author(), courses(limit, "")).await.expect("allowed");
}

#[tokio::test]
async fn courses_rejects_a_cursor_that_is_not_an_id() {
    let fake = reader(vec![row(1)]);
    let handler = CoursesHandler::new(Arc::clone(&fake) as Arc<dyn CourseReader>);
    let error = handler
        .handle(&author(), courses(10, "garbage"))
        .await
        .expect_err("rejected");
    assert!(matches!(app_error(&error), AppError::InvalidInput(message) if message == "invalid cursor"));
    assert!(fake.page_calls.lock().expect("lock").is_empty());
}

#[tokio::test]
async fn courses_requires_authentication() {
    let handler = CoursesHandler::new(reader(vec![]) as Arc<dyn CourseReader>);
    let error = handler
        .handle(&Context::anonymous(), courses(10, ""))
        .await
        .expect_err("denied");
    assert!(matches!(app_error(&error), AppError::Auth(AuthError::Unauthenticated)));
}

#[tokio::test]
async fn authors_by_ids_answers_a_map_without_the_missing_ids_in_one_reader_call() {
    let readers = Arc::new(FakeAuthorReader {
        rows: vec![AuthorResponse {
            id: AUTHOR_ID.to_owned(),
            name: "Ada".to_owned(),
        }],
        ..FakeAuthorReader::default()
    });
    let handler = AuthorsByIdsHandler::new(Arc::clone(&readers) as Arc<dyn AuthorReader>);

    let map = handler
        .handle(
            &author(),
            AuthorsByIds {
                ids: vec![AUTHOR_ID.to_owned(), OTHER_AUTHOR_ID.to_owned()],
            },
        )
        .await
        .expect("answered");

    assert_eq!(map.keys().collect::<Vec<_>>(), vec![AUTHOR_ID]);
    assert_eq!(map[AUTHOR_ID].name, "Ada");
    assert_eq!(*readers.calls.lock().expect("lock"), 1);
}

#[tokio::test]
async fn authors_by_ids_validates_every_id_before_reading() {
    let readers = Arc::new(FakeAuthorReader::default());
    let handler = AuthorsByIdsHandler::new(Arc::clone(&readers) as Arc<dyn AuthorReader>);
    let error = handler
        .handle(
            &author(),
            AuthorsByIds {
                ids: vec![AUTHOR_ID.to_owned(), "x".to_owned()],
            },
        )
        .await
        .expect_err("invalid");
    assert!(matches!(
        app_error(&error),
        AppError::Domain(DomainError::InvalidAuthorId)
    ));
    assert_eq!(*readers.calls.lock().expect("lock"), 0);
}
