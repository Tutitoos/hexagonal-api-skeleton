use application::finding::{AuthorReader, CourseReader};
use domain::{AuthorId, CourseId, CourseRepository, DomainError, StoreError};
use storage::{PgAuthorReader, PgCourseReader, PgCourseRepository};
use tracing::Instrument;

use crate::common::{
    AUTHOR_ID, OTHER_AUTHOR_ID, author, block_on, count, course, ctx, database_with_author, record_spans, skip, uuid,
};

fn course_id(n: u32) -> CourseId {
    CourseId::parse(&uuid(n)).expect("valid course id")
}

fn author_id(text: &str) -> AuthorId {
    AuthorId::parse(text).expect("valid author id")
}

#[test]
fn by_id_returns_the_stored_course() {
    if skip() {
        return;
    }
    block_on(async {
        let db = database_with_author(2).await;
        PgCourseRepository::new(&db)
            .save(&ctx(), &course(&uuid(1), AUTHOR_ID))
            .await
            .expect("course saved");

        let found = PgCourseReader::new(&db)
            .by_id(&ctx(), &course_id(1))
            .await
            .expect("course found");

        assert_eq!(found.id, uuid(1));
        assert_eq!(found.name, "Hexagonal");
        assert_eq!(found.duration, "4h");
        assert_eq!(found.author_id, AUTHOR_ID);
    });
}

#[test]
fn by_id_of_an_unknown_course_is_course_not_found() {
    if skip() {
        return;
    }
    block_on(async {
        let db = database_with_author(2).await;

        let error = PgCourseReader::new(&db)
            .by_id(&ctx(), &course_id(404))
            .await
            .expect_err("unknown course");

        assert!(matches!(error, StoreError::Domain(DomainError::CourseNotFound)));
    });
}

#[test]
fn pages_are_keyset_slices_that_start_strictly_after_the_cursor() {
    if skip() {
        return;
    }
    block_on(async {
        let db = database_with_author(2).await;
        let repo = PgCourseRepository::new(&db);
        for n in 1..=5 {
            repo.save(&ctx(), &course(&uuid(n), AUTHOR_ID))
                .await
                .expect("course saved");
        }
        let reader = PgCourseReader::new(&db);

        let first = reader.page(&ctx(), None, 2).await.expect("first page");
        let second = reader.page(&ctx(), Some(&course_id(2)), 2).await.expect("second page");
        let rest = reader.page(&ctx(), Some(&course_id(4)), 2).await.expect("last page");
        let empty = reader.page(&ctx(), Some(&course_id(5)), 2).await.expect("past the end");

        let ids = |page: &[application::finding::CourseResponse]| -> Vec<String> {
            page.iter().map(|course| course.id.clone()).collect()
        };
        assert_eq!(ids(&first), vec![uuid(1), uuid(2)]);
        assert_eq!(ids(&second), vec![uuid(3), uuid(4)]);
        assert_eq!(ids(&rest), vec![uuid(5)]);
        assert!(empty.is_empty());
    });
}

#[test]
fn authors_by_ids_loads_any_number_of_authors_in_one_statement() {
    if skip() {
        return;
    }
    block_on(async {
        let db = database_with_author(2).await;
        let ids: Vec<String> = (1..=5).map(|n| uuid(100 + n)).collect();
        let writer = storage::PgAuthorRepository::new(&db);
        for (n, id) in ids.iter().enumerate() {
            domain::AuthorRepository::save(&writer, &ctx(), &author(id, &format!("Author {n}")))
                .await
                .expect("author saved");
        }
        let spans = record_spans();
        let request = tracing::info_span!("request");
        let wanted: Vec<AuthorId> = ids.iter().map(|id| author_id(id)).collect();

        let found = PgAuthorReader::new(&db)
            .by_ids(&ctx(), &wanted)
            .instrument(request)
            .await
            .expect("authors found");

        assert_eq!(found.len(), 5);
        let statements = spans
            .finished()
            .into_iter()
            .filter(|span| span.name.starts_with("db."))
            .count();
        assert_eq!(statements, 1, "one statement for any number of ids");
    });
}

#[test]
fn authors_by_ids_returns_only_the_authors_that_exist() {
    if skip() {
        return;
    }
    block_on(async {
        let db = database_with_author(2).await;

        let found = PgAuthorReader::new(&db)
            .by_ids(&ctx(), &[author_id(AUTHOR_ID), author_id(OTHER_AUTHOR_ID)])
            .await
            .expect("authors found");

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, AUTHOR_ID);
        assert_eq!(found[0].name, "Ada");
        assert_eq!(count(db.pool(), "authors").await, 1);
    });
}
