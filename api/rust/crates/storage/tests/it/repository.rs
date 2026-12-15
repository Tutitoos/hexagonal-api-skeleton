use domain::{AuthorRepository, CourseRepository, DomainError, StoreError};
use storage::{PgAuthorRepository, PgCourseRepository};

use crate::common::{AUTHOR_ID, OTHER_AUTHOR_ID, author, count, course, course_named, ctx, database_with_author, uuid};

#[test]
fn a_saved_course_keeps_its_name_and_author() {
    if crate::common::skip() {
        return;
    }
    crate::common::block_on(async {
        let db = database_with_author(2).await;

        PgCourseRepository::new(&db)
            .save(&ctx(), &course(&uuid(1), AUTHOR_ID))
            .await
            .expect("course saved");

        let stored: (String, String) = sqlx::query_as("SELECT name, author_id::text FROM courses")
            .fetch_one(db.pool())
            .await
            .expect("row exists");
        assert_eq!(stored, ("Hexagonal".to_owned(), AUTHOR_ID.to_owned()));
    });
}

#[test]
fn saving_an_existing_course_id_is_already_exists_and_changes_nothing() {
    if crate::common::skip() {
        return;
    }
    crate::common::block_on(async {
        let db = database_with_author(2).await;
        let repo = PgCourseRepository::new(&db);
        repo.save(&ctx(), &course(&uuid(1), AUTHOR_ID))
            .await
            .expect("first save");

        let error = repo
            .save(&ctx(), &course_named(&uuid(1), "Other", AUTHOR_ID))
            .await
            .expect_err("duplicate is refused");

        assert!(matches!(error, StoreError::Domain(DomainError::CourseAlreadyExists)));
        assert_eq!(count(db.pool(), "courses").await, 1);
    });
}

#[test]
fn saving_an_existing_author_id_is_already_exists() {
    if crate::common::skip() {
        return;
    }
    crate::common::block_on(async {
        let db = database_with_author(2).await;

        let error = PgAuthorRepository::new(&db)
            .save(&ctx(), &author(AUTHOR_ID, "Someone else"))
            .await
            .expect_err("duplicate is refused");

        assert!(matches!(error, StoreError::Domain(DomainError::AuthorAlreadyExists)));
    });
}

#[test]
fn a_course_of_an_unknown_author_is_author_not_found_and_stores_nothing() {
    if crate::common::skip() {
        return;
    }
    crate::common::block_on(async {
        let db = database_with_author(2).await;

        let error = PgCourseRepository::new(&db)
            .save(&ctx(), &course(&uuid(1), OTHER_AUTHOR_ID))
            .await
            .expect_err("unknown author is refused");

        assert!(matches!(error, StoreError::Domain(DomainError::AuthorNotFound)));
        assert_eq!(count(db.pool(), "courses").await, 0);
    });
}

#[test]
fn other_database_errors_pass_through_as_infrastructure_failures() {
    if crate::common::skip() {
        return;
    }
    crate::common::block_on(async {
        let db = database_with_author(2).await;
        // A NUL byte is a valid name for the domain but PostgreSQL rejects it: neither a conflict nor a missing author.
        let error = PgCourseRepository::new(&db)
            .save(&ctx(), &course_named(&uuid(1), "bad\u{0}name", AUTHOR_ID))
            .await
            .expect_err("the database rejects the name");

        assert!(matches!(error, StoreError::Infrastructure(_)), "{error:?}");
    });
}
