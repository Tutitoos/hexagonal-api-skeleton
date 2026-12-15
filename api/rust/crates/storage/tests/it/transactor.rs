use std::time::Duration;

use domain::CourseRepository;
use kit::{BoxError, Transactor, TxWork};
use storage::{PgCourseRepository, PgTransactor};

use crate::common::{AUTHOR_ID, block_on, count, course, ctx, database_with_author, skip, uuid, work};

#[derive(Debug, thiserror::Error)]
#[error("the request failed after the save")]
struct RequestFailed;

/// Work that saves one course in the ambient transaction.
fn saving(courses: PgCourseRepository, id: String) -> TxWork {
    work(move |tx| {
        Box::pin(async move {
            courses.save(tx, &course(&id, AUTHOR_ID)).await?;
            Ok(())
        })
    })
}

#[test]
fn commits_the_work_when_it_returns() {
    if skip() {
        return;
    }
    block_on(async {
        let db = database_with_author(2).await;
        let transactor = PgTransactor::new(&db);

        transactor
            .run(&ctx(), saving(PgCourseRepository::new(&db), uuid(1)))
            .await
            .expect("work commits");

        assert_eq!(count(db.pool(), "courses").await, 1);
    });
}

#[test]
fn rolls_back_everything_the_work_wrote_and_returns_its_error_unchanged() {
    if skip() {
        return;
    }
    block_on(async {
        let db = database_with_author(2).await;
        let transactor = PgTransactor::new(&db);
        let courses = PgCourseRepository::new(&db);

        let outcome = transactor
            .run(
                &ctx(),
                work(move |tx| {
                    Box::pin(async move {
                        courses.save(tx, &course(&uuid(1), AUTHOR_ID)).await?;
                        Err(BoxError::from(RequestFailed))
                    })
                }),
            )
            .await;

        let error = outcome.expect_err("the work failed");
        assert!(error.downcast_ref::<RequestFailed>().is_some(), "{error:?}");
        assert_eq!(count(db.pool(), "courses").await, 0);
    });
}

#[test]
fn a_nested_run_joins_the_outer_transaction_so_an_outer_failure_undoes_the_inner_write() {
    if skip() {
        return;
    }
    block_on(async {
        let db = database_with_author(2).await;
        let transactor = PgTransactor::new(&db);
        let inner_transactor = transactor.clone();
        let courses = PgCourseRepository::new(&db);

        let outcome = transactor
            .run(
                &ctx(),
                work(move |outer| {
                    Box::pin(async move {
                        inner_transactor.run(outer, saving(courses, uuid(1))).await?;
                        Err(BoxError::from(RequestFailed))
                    })
                }),
            )
            .await;

        assert!(outcome.is_err());
        assert_eq!(count(db.pool(), "courses").await, 0);
    });
}

#[test]
fn connections_return_to_the_pool_after_database_failures() {
    if skip() {
        return;
    }
    block_on(async {
        // One connection: a leaked connection would stall every later transaction.
        let db = database_with_author(1).await;
        let transactor = PgTransactor::new(&db);
        for _ in 0..5 {
            let courses = PgCourseRepository::new(&db);
            let outcome = transactor
                .run(
                    &ctx(),
                    work(move |tx| {
                        Box::pin(async move {
                            courses.save(tx, &course(&uuid(1), AUTHOR_ID)).await?;
                            // The second insert violates the primary key: the database error fails the work.
                            courses.save(tx, &course(&uuid(1), AUTHOR_ID)).await?;
                            Ok(())
                        })
                    }),
                )
                .await;
            assert!(outcome.is_err());
        }

        tokio::time::timeout(
            Duration::from_secs(5),
            transactor.run(&ctx(), saving(PgCourseRepository::new(&db), uuid(2))),
        )
        .await
        .expect("the connection came back")
        .expect("work commits");
        assert_eq!(count(db.pool(), "courses").await, 1);
    });
}

#[test]
fn cancelling_a_stalled_run_rolls_back_and_releases_its_connection() {
    if skip() {
        return;
    }
    block_on(async {
        let db = database_with_author(1).await;
        let transactor = PgTransactor::new(&db);
        let courses = PgCourseRepository::new(&db);
        let stalled = work(move |tx| {
            Box::pin(async move {
                courses.save(tx, &course(&uuid(1), AUTHOR_ID)).await?;
                std::future::pending::<()>().await;
                Ok(())
            })
        });

        let timed_out = tokio::time::timeout(Duration::from_millis(200), transactor.run(&ctx(), stalled)).await;

        assert!(timed_out.is_err(), "the run is still stalled");
        let rows = tokio::time::timeout(Duration::from_secs(5), count(db.pool(), "courses"))
            .await
            .expect("the connection came back");
        assert_eq!(rows, 0);
    });
}
