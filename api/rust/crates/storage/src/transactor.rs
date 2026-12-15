use std::sync::Arc;

use async_trait::async_trait;
use kit::{BoxError, Context, Transactor, TxWork};
use sqlx::{PgPool, Postgres, Transaction};
use tokio::sync::Mutex;

use crate::db::{AMBIENT, Db};

/// Runs work in one PostgreSQL transaction. The transaction travels in a task-local, so use cases never see it.
#[derive(Debug, Clone)]
pub struct PgTransactor {
    pool: PgPool,
}

impl PgTransactor {
    #[must_use]
    pub fn new(db: &Db) -> Self {
        Self {
            pool: db.pool().clone(),
        }
    }
}

#[async_trait]
impl Transactor for PgTransactor {
    /// Nested calls join the outer transaction: only the outermost `run` commits or rolls back.
    ///
    /// Dropping this future (cancellation) drops the transaction, and sqlx rolls it back and returns the connection.
    async fn run(&self, ctx: &Context, work: TxWork) -> Result<(), BoxError> {
        if AMBIENT.try_with(|_| ()).is_ok() {
            return work(ctx).await;
        }
        let transaction: Transaction<'static, Postgres> = self.pool.begin().await?;
        let cell = Arc::new(Mutex::new(transaction));
        let outcome = AMBIENT.scope(Arc::clone(&cell), work(ctx)).await;
        let transaction = match Arc::try_unwrap(cell) {
            Ok(mutex) => mutex.into_inner(),
            // Work that spawned a task holding the ambient transaction can not be committed from here.
            Err(_) => return Err(BoxError::from("transaction is still in use after its work returned")),
        };
        match outcome {
            Ok(()) => Ok(transaction.commit().await?),
            Err(error) => {
                if let Err(rollback) = transaction.rollback().await {
                    tracing::error!(error = %rollback, "transaction rollback failed");
                }
                Err(error)
            }
        }
    }
}
