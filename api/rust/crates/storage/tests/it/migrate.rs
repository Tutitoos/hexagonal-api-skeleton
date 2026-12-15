use std::fs;
use std::path::PathBuf;

use storage::migrate::{self, MigrateError};

use crate::common::{block_on, empty_database, migrations_dir, skip};

async fn tables(pool: &sqlx::PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.tables WHERE table_schema = 'public' ORDER BY table_name",
    )
    .fetch_all(pool)
    .await
    .expect("tables listed")
}

#[test]
fn up_applies_the_real_migrations_to_an_empty_database() {
    if skip() {
        return;
    }
    block_on(async {
        let db = empty_database(2).await;

        let applied = migrate::up(db.pool(), &migrations_dir())
            .await
            .expect("migrations apply");

        assert_eq!(applied, vec![1, 2]);
        let outbox_columns: Vec<String> =
            sqlx::query_scalar("SELECT column_name::text FROM information_schema.columns WHERE table_name = 'outbox'")
                .fetch_all(db.pool())
                .await
                .expect("columns listed");
        assert!(
            outbox_columns.contains(&"trace_context".to_owned()),
            "{outbox_columns:?}"
        );
        assert!(tables(db.pool()).await.contains(&"courses".to_owned()));
    });
}

#[test]
fn running_up_again_applies_nothing() {
    if skip() {
        return;
    }
    block_on(async {
        let db = empty_database(2).await;
        migrate::up(db.pool(), &migrations_dir()).await.expect("first run");

        let second = migrate::up(db.pool(), &migrations_dir()).await.expect("second run");

        assert_eq!(second, Vec::<i32>::new());
    });
}

#[test]
fn down_reverts_newest_first_and_up_applies_the_same_schema_again() {
    if skip() {
        return;
    }
    block_on(async {
        let db = empty_database(2).await;
        migrate::up(db.pool(), &migrations_dir()).await.expect("up");

        let reverted = migrate::down(db.pool(), &migrations_dir(), 2).await.expect("down");
        assert_eq!(reverted, vec![2, 1]);
        assert!(!tables(db.pool()).await.contains(&"outbox".to_owned()));

        let reapplied = migrate::up(db.pool(), &migrations_dir()).await.expect("up again");
        assert_eq!(reapplied, vec![1, 2]);
        assert!(tables(db.pool()).await.contains(&"outbox".to_owned()));
    });
}

#[test]
fn two_boots_at_once_apply_each_migration_once() {
    if skip() {
        return;
    }
    block_on(async {
        let db = empty_database(4).await;

        let dir = migrations_dir();
        let (first, second) = tokio::join!(migrate::up(db.pool(), &dir), migrate::up(db.pool(), &dir));

        let mut all = first.expect("first boot");
        all.extend(second.expect("second boot"));
        all.sort_unstable();
        assert_eq!(all, vec![1, 2]);
    });
}

#[test]
fn a_failing_migration_rolls_back_alone_and_keeps_the_ones_before_it() {
    if skip() {
        return;
    }
    block_on(async {
        let db = empty_database(2).await;
        let dir = scratch_dir("failing");
        fs::write(dir.join("000101_good.up.sql"), "CREATE TABLE tmp_good (id int);").expect("write");
        fs::write(dir.join("000101_good.down.sql"), "DROP TABLE tmp_good;").expect("write");
        fs::write(
            dir.join("000102_bad.up.sql"),
            "CREATE TABLE tmp_bad (id int); SELECT broken syntax;",
        )
        .expect("write");
        fs::write(dir.join("000102_bad.down.sql"), "DROP TABLE tmp_bad;").expect("write");

        let error = migrate::up(db.pool(), &dir).await.expect_err("migration 102 fails");

        assert!(
            matches!(&error, MigrateError::Failed { version: 102, name, .. } if name == "bad"),
            "{error:?}"
        );
        let names = tables(db.pool()).await;
        assert!(names.contains(&"tmp_good".to_owned()));
        assert!(!names.contains(&"tmp_bad".to_owned()));
        let recorded: Vec<i32> = sqlx::query_scalar("SELECT version FROM schema_migrations WHERE version > 100")
            .fetch_all(db.pool())
            .await
            .expect("recorded versions");
        assert_eq!(recorded, vec![101]);
        fs::remove_dir_all(dir).expect("scratch dir removed");
    });
}

#[test]
fn a_migration_with_only_one_of_its_two_files_is_refused() {
    if skip() {
        return;
    }
    block_on(async {
        let db = empty_database(2).await;
        let dir = scratch_dir("incomplete");
        fs::write(dir.join("000201_half.up.sql"), "SELECT 1;").expect("write");

        let error = migrate::up(db.pool(), &dir).await.expect_err("incomplete pair");

        assert!(
            matches!(error, MigrateError::MissingFile { version: 201, .. }),
            "{error:?}"
        );
        fs::remove_dir_all(dir).expect("scratch dir removed");
    });
}

fn scratch_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("storage-migrations-{}-{label}", std::process::id()));
    fs::create_dir_all(&dir).expect("scratch dir created");
    dir
}
