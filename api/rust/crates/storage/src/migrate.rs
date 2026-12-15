//! Versioned SQL migrations: `NNNNNN_name.up.sql` and `NNNNNN_name.down.sql` pairs in one folder.
//! Applied migrations are recorded in `schema_migrations`. Concurrent callers queue on one advisory lock.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use sqlx::pool::PoolConnection;
use sqlx::{AssertSqlSafe, Connection, PgConnection, PgPool, Postgres};

/// Constant shared by every process that migrates the database: concurrent boots queue instead of racing.
const LOCK_KEY: i64 = 7_283_644_001;

#[derive(Debug, thiserror::Error)]
pub enum MigrateError {
    #[error("reading migrations failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("migration {version}_{name} needs both an .up.sql and a .down.sql file")]
    MissingFile { version: i32, name: String },
    #[error("migration {version} is applied but its files are missing")]
    MissingApplied { version: i32 },
    #[error("migration {version}_{name} failed")]
    Failed {
        version: i32,
        name: String,
        #[source]
        source: sqlx::Error,
    },
    #[error(transparent)]
    Sql(#[from] sqlx::Error),
}

struct Migration {
    version: i32,
    name: String,
    up: String,
    down: String,
}

#[derive(Default)]
struct Files {
    name: String,
    up: Option<String>,
    down: Option<String>,
}

/// Splits `NNNNNN_name.up.sql` into its version, name and direction (`up` or `down`).
fn parse(file: &str) -> Option<(i32, &str, &str)> {
    let stem = file.strip_suffix(".sql")?;
    let (stem, direction) = stem.rsplit_once('.')?;
    let (number, name) = stem.split_once('_')?;
    if number.len() != 6 || !number.bytes().all(|byte| byte.is_ascii_digit()) || name.is_empty() {
        return None;
    }
    Some((number.parse().ok()?, name, direction))
}

/// Every migration in `dir`, in version order. A version with only one of its two files is an error.
fn load(dir: &Path) -> Result<Vec<Migration>, MigrateError> {
    let mut files: BTreeMap<i32, Files> = BTreeMap::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let file_name = entry.file_name();
        let Some((version, name, direction)) = file_name.to_str().and_then(parse) else {
            continue;
        };
        let text = fs::read_to_string(entry.path())?;
        let slot = files.entry(version).or_default();
        slot.name = name.to_owned();
        match direction {
            "up" => slot.up = Some(text),
            "down" => slot.down = Some(text),
            _ => {}
        }
    }
    files
        .into_iter()
        .map(|(version, files)| match (files.up, files.down) {
            (Some(up), Some(down)) => Ok(Migration {
                version,
                name: files.name,
                up,
                down,
            }),
            _ => Err(MigrateError::MissingFile {
                version,
                name: files.name,
            }),
        })
        .collect()
}

/// Takes the advisory lock on one connection and makes sure the bookkeeping table exists.
async fn lock(pool: &PgPool) -> Result<PoolConnection<Postgres>, MigrateError> {
    let mut connection = pool.acquire().await?;
    let prepared = async {
        sqlx::query("SELECT pg_advisory_lock($1)")
            .bind(LOCK_KEY)
            .execute(&mut *connection)
            .await?;
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS schema_migrations (version integer PRIMARY KEY, name text NOT NULL, \
             applied_at timestamptz NOT NULL DEFAULT now())",
        )
        .execute(&mut *connection)
        .await?;
        Ok::<(), sqlx::Error>(())
    }
    .await;
    match prepared {
        Ok(()) => Ok(connection),
        Err(error) => {
            // The lock may already be held: a pooled connection would keep it, so the connection is closed instead.
            drop(connection.detach());
            Err(error.into())
        }
    }
}

/// Releases the lock, then returns `result`. A connection that can not unlock is dropped instead of pooled: the
/// server releases a session lock when its connection closes, so the lock does not outlive this call.
async fn unlock<T>(
    mut connection: PoolConnection<Postgres>,
    result: Result<T, MigrateError>,
) -> Result<T, MigrateError> {
    match sqlx::query("SELECT pg_advisory_unlock($1)")
        .bind(LOCK_KEY)
        .execute(&mut *connection)
        .await
    {
        Ok(_) => result,
        Err(error) => {
            drop(connection.detach());
            result.and(Err(MigrateError::Sql(error)))
        }
    }
}

// The SQL comes from migration files the operator deploys, never from request input.
async fn apply_up(connection: &mut PgConnection, migration: &Migration) -> Result<(), MigrateError> {
    let mut transaction = connection.begin().await?;
    sqlx::raw_sql(AssertSqlSafe(migration.up.as_str()))
        .execute(&mut *transaction)
        .await
        .map_err(|source| failed(migration, source))?;
    sqlx::query("INSERT INTO schema_migrations (version, name) VALUES ($1, $2)")
        .bind(migration.version)
        .bind(&migration.name)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(())
}

async fn apply_down(connection: &mut PgConnection, migration: &Migration) -> Result<(), MigrateError> {
    let mut transaction = connection.begin().await?;
    sqlx::raw_sql(AssertSqlSafe(migration.down.as_str()))
        .execute(&mut *transaction)
        .await
        .map_err(|source| failed(migration, source))?;
    sqlx::query("DELETE FROM schema_migrations WHERE version = $1")
        .bind(migration.version)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(())
}

fn failed(migration: &Migration, source: sqlx::Error) -> MigrateError {
    MigrateError::Failed {
        version: migration.version,
        name: migration.name.clone(),
        source,
    }
}

/// Applies every pending migration in version order, each in its own transaction, and returns the versions applied.
///
/// # Errors
/// Fails when a file is unreadable or incomplete, or when a migration fails; the failing migration is rolled back and
/// the ones before it stay applied.
pub async fn up(pool: &PgPool, dir: &Path) -> Result<Vec<i32>, MigrateError> {
    let migrations = load(dir)?;
    let mut connection = lock(pool).await?;
    let result = apply_pending(&mut connection, &migrations).await;
    unlock(connection, result).await
}

async fn apply_pending(connection: &mut PgConnection, migrations: &[Migration]) -> Result<Vec<i32>, MigrateError> {
    let applied: Vec<i32> = sqlx::query_scalar("SELECT version FROM schema_migrations")
        .fetch_all(&mut *connection)
        .await?;
    let mut ran = Vec::new();
    for migration in migrations.iter().filter(|m| !applied.contains(&m.version)) {
        apply_up(connection, migration).await?;
        ran.push(migration.version);
    }
    Ok(ran)
}

/// Reverts the newest `steps` applied migrations, newest first, and returns the versions reverted.
///
/// # Errors
/// As `up`. Also fails when an applied migration has no files in `dir`.
pub async fn down(pool: &PgPool, dir: &Path, steps: u32) -> Result<Vec<i32>, MigrateError> {
    let migrations = load(dir)?;
    let mut connection = lock(pool).await?;
    let result = revert_newest(&mut connection, &migrations, steps).await;
    unlock(connection, result).await
}

async fn revert_newest(
    connection: &mut PgConnection,
    migrations: &[Migration],
    steps: u32,
) -> Result<Vec<i32>, MigrateError> {
    let newest: Vec<i32> = sqlx::query_scalar("SELECT version FROM schema_migrations ORDER BY version DESC LIMIT $1")
        .bind(i64::from(steps))
        .fetch_all(&mut *connection)
        .await?;
    let mut reverted = Vec::new();
    for version in newest {
        let migration = migrations
            .iter()
            .find(|m| m.version == version)
            .ok_or(MigrateError::MissingApplied { version })?;
        apply_down(connection, migration).await?;
        reverted.push(version);
    }
    Ok(reverted)
}
