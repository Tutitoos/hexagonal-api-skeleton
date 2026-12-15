//! The one place that runs statements. Inside `PgTransactor::run` a statement uses the transaction's connection,
//! otherwise it takes a connection from the pool.

use std::sync::Arc;
use std::time::Duration;

use kit::Context;
use opentelemetry::trace::TraceContextExt;
use sqlx::pool::PoolConnection;
use sqlx::postgres::{PgArguments, PgPoolOptions, PgQueryResult, PgRow};
use sqlx::query::{Query, QueryAs};
use sqlx::{FromRow, PgConnection, PgPool, Postgres, Transaction};
use tokio::sync::{Mutex, OwnedMutexGuard};
use tracing::{Instrument, Span};
use tracing_opentelemetry::OpenTelemetrySpanExt;

tokio::task_local! {
    /// The transaction the current work runs in. Set by `PgTransactor::run`; unset outside a transaction.
    pub(crate) static AMBIENT: Arc<Mutex<Transaction<'static, Postgres>>>;
}

/// A statement failed: the caller's context was cancelled before it ran, or the database returned an error.
#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("operation cancelled")]
    Cancelled,
    #[error(transparent)]
    Sql(#[from] sqlx::Error),
}

/// The pool and the statement runner. Clones share the pool.
#[derive(Debug, Clone)]
pub struct Db {
    pool: PgPool,
}

impl Db {
    /// Opens the pool. Every connection sets `statement_timeout`, so the server ends any statement that runs too long.
    ///
    /// # Errors
    /// Fails when the first connection can not be opened.
    pub async fn connect(url: &str, max_connections: u32, statement_timeout: Duration) -> Result<Self, sqlx::Error> {
        let timeout_ms = statement_timeout.as_millis().to_string();
        let pool = PgPoolOptions::new()
            .max_connections(max_connections)
            .after_connect(move |connection, _meta| {
                let timeout_ms = timeout_ms.clone();
                Box::pin(async move {
                    sqlx::query("SELECT set_config('statement_timeout', $1, false)")
                        .bind(timeout_ms)
                        .execute(connection)
                        .await?;
                    Ok(())
                })
            })
            .connect(url)
            .await?;
        Ok(Self { pool })
    }

    #[must_use]
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Runs a statement and reports how many rows it changed.
    ///
    /// # Errors
    /// `DbError::Cancelled` when `ctx` is already cancelled, `DbError::Sql` when the database fails.
    pub async fn execute(
        &self,
        ctx: &Context,
        operation: &'static str,
        query: Query<'_, Postgres, PgArguments>,
    ) -> Result<u64, DbError> {
        let mut lease = self.lease(ctx).await?;
        let result: PgQueryResult = traced(operation, query.execute(lease.connection())).await?;
        Ok(result.rows_affected())
    }

    /// Runs a query and returns every row.
    ///
    /// # Errors
    /// As `execute`.
    pub async fn fetch_all<O>(
        &self,
        ctx: &Context,
        operation: &'static str,
        query: QueryAs<'_, Postgres, O, PgArguments>,
    ) -> Result<Vec<O>, DbError>
    where
        O: for<'r> FromRow<'r, PgRow> + Send + Unpin,
    {
        let mut lease = self.lease(ctx).await?;
        Ok(traced(operation, query.fetch_all(lease.connection())).await?)
    }

    /// Runs a query that returns at most one row.
    ///
    /// # Errors
    /// As `execute`.
    pub async fn fetch_optional<O>(
        &self,
        ctx: &Context,
        operation: &'static str,
        query: QueryAs<'_, Postgres, O, PgArguments>,
    ) -> Result<Option<O>, DbError>
    where
        O: for<'r> FromRow<'r, PgRow> + Send + Unpin,
    {
        let mut lease = self.lease(ctx).await?;
        Ok(traced(operation, query.fetch_optional(lease.connection())).await?)
    }

    /// Runs a query that returns exactly one row, such as an aggregate.
    ///
    /// # Errors
    /// As `execute`.
    pub async fn fetch_one<O>(
        &self,
        ctx: &Context,
        operation: &'static str,
        query: QueryAs<'_, Postgres, O, PgArguments>,
    ) -> Result<O, DbError>
    where
        O: for<'r> FromRow<'r, PgRow> + Send + Unpin,
    {
        let mut lease = self.lease(ctx).await?;
        Ok(traced(operation, query.fetch_one(lease.connection())).await?)
    }

    async fn lease(&self, ctx: &Context) -> Result<Lease, DbError> {
        if ctx.cancel.is_cancelled() {
            return Err(DbError::Cancelled);
        }
        match AMBIENT.try_with(Arc::clone) {
            Ok(transaction) => Ok(Lease::Ambient(transaction.lock_owned().await)),
            Err(_) => Ok(Lease::Pooled(self.pool.acquire().await?)),
        }
    }
}

/// The connection one statement runs on. A transaction's connection is locked for the statement only.
enum Lease {
    Pooled(PoolConnection<Postgres>),
    Ambient(OwnedMutexGuard<Transaction<'static, Postgres>>),
}

impl Lease {
    fn connection(&mut self) -> &mut PgConnection {
        match self {
            Self::Pooled(connection) => connection,
            Self::Ambient(transaction) => transaction,
        }
    }
}

/// Wraps one statement in a `db.<operation>` span, but only under a recording (sampled) span. A statement without a
/// parent (background polling) would otherwise start a root trace of its own. Only the operation label is recorded.
async fn traced<T>(
    operation: &'static str,
    statement: impl Future<Output = Result<T, sqlx::Error>>,
) -> Result<T, sqlx::Error> {
    if !Span::current().context().span().is_recording() {
        return statement.await;
    }
    let name = format!("db.{operation}");
    let span = tracing::info_span!(
        "db",
        otel.name = name.as_str(),
        otel.kind = "client",
        "db.system.name" = "postgresql",
        "db.operation.name" = operation,
        otel.status_code = tracing::field::Empty,
    );
    let result = statement.instrument(span.clone()).await;
    if result.is_err() {
        span.record("otel.status_code", "ERROR");
    }
    result
}
