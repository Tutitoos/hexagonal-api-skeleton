use std::time::Duration;

use kit::Context;
use storage::{Db, DbError};
use tracing::Instrument;

use crate::common::{block_on, ctx, database, empty_database_url, record_spans, skip, span_names};

const SECRET: &str = "sensitive-value-7c1e";

#[test]
fn statement_timeout_ends_a_statement_that_runs_too_long() {
    if skip() {
        return;
    }
    block_on(async {
        let url = empty_database_url().await;
        let db = Db::connect(&url, 1, Duration::from_millis(100))
            .await
            .expect("pool opens");

        let error = db
            .execute(&ctx(), "sleep", sqlx::query("SELECT pg_sleep(5)"))
            .await
            .expect_err("statement is cancelled");

        let DbError::Sql(sqlx::Error::Database(database_error)) = error else {
            panic!("expected a database error, got {error:?}");
        };
        assert_eq!(database_error.code().as_deref(), Some("57014"));
    });
}

#[test]
fn a_cancelled_context_never_reaches_the_database() {
    if skip() {
        return;
    }
    block_on(async {
        let db = database(1).await;
        let context = Context::anonymous();
        context.cancel.cancel();

        let error = db
            .execute(&context, "never", sqlx::query("SELECT 1"))
            .await
            .expect_err("cancelled context is refused");

        assert!(matches!(error, DbError::Cancelled));
    });
}

#[test]
fn a_statement_span_records_the_operation_label_and_never_the_sql_or_its_parameters() {
    if skip() {
        return;
    }
    block_on(async {
        let db = database(1).await;
        let spans = record_spans();
        let request = tracing::info_span!("request");

        let bound = sqlx::query("SELECT $1::text AS secret").bind(SECRET);
        db.execute(&ctx(), "course.by_id", bound)
            .instrument(request)
            .await
            .expect("statement runs");

        let finished = spans.finished();
        let statement = finished
            .iter()
            .find(|span| span.name == "db.course.by_id")
            .expect("the statement's span is recorded");
        let attributes: Vec<String> = statement
            .attributes
            .iter()
            .map(|kv| format!("{}={}", kv.key, kv.value))
            .collect();
        assert!(
            attributes.contains(&"db.operation.name=course.by_id".to_owned()),
            "{attributes:?}"
        );
        assert!(
            attributes
                .iter()
                .all(|attribute| !attribute.contains(SECRET) && !attribute.contains("SELECT")),
            "{attributes:?}"
        );
    });
}

#[test]
fn no_span_is_opened_without_a_recording_parent_so_polling_makes_no_traces() {
    if skip() {
        return;
    }
    block_on(async {
        let db = database(1).await;
        let spans = record_spans();

        db.execute(&ctx(), "poll", sqlx::query("SELECT 1"))
            .await
            .expect("statement runs");

        assert_eq!(span_names(&spans.finished()), Vec::<String>::new());
    });
}
