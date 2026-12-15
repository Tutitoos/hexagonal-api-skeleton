//! Contracts without logic. Every other crate depends on `kit`; `kit` depends on nothing of ours.
//!
//! Public surface:
//! - `Context { principal: Option<Principal>, cancel: CancellationToken }`, `Principal { subject, roles }`, `Role`
//! - `AuthError::{Unauthenticated, Forbidden}`, `require_principal(&Context) -> Result<&Principal, AuthError>`,
//!   `has_role(&Principal, &str) -> bool`
//! - `Command`, `Query<R>` (`TYPE` const), `CommandHandler`, `QueryHandler`, `CommandBus`, `QueryBus`
//! - `DomainEvent { type_name, id, occurred_on, aggregate_id, payload }`, `EventPublisher`, `EventHandler`, `EventBus`
//! - `Transactor` (`run`), `Clock`, `IdGenerator`
//! - `BoxError = Box<dyn Error + Send + Sync>`
//!
//! Buses are object safe: they move `Box<dyn Any + Send>` and the typed helpers live in
//! `CommandBusExt` / `QueryBusExt`.
//! shortcut: `DomainEvent.payload` is a `serde_json::Value`-free `String` (already-encoded JSON) so `kit` needs no
//! serde; upgrade to a typed payload when the outbox encodes events.

use std::any::Any;
use std::error::Error;
use std::pin::Pin;
use std::time::SystemTime;

use async_trait::async_trait;
use thiserror::Error as ThisError;
use tokio_util::sync::CancellationToken;

/// The error type every handler, port and adapter may return.
pub type BoxError = Box<dyn Error + Send + Sync>;

/// Roles known to the domain policies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Admin,
    Author,
}

impl Role {
    /// The claim value carried in a token.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Author => "author",
        }
    }
}

/// The authenticated caller. Built by the JWT adapter; application code only reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Principal {
    pub subject: String,
    pub roles: Vec<String>,
}

/// Request-scoped data every use case receives first. It carries no transport or database types.
#[derive(Debug, Clone)]
pub struct Context {
    pub principal: Option<Principal>,
    pub cancel: CancellationToken,
}

impl Context {
    /// A context without principal and with a token that is never cancelled.
    #[must_use]
    pub fn anonymous() -> Self {
        Self {
            principal: None,
            cancel: CancellationToken::new(),
        }
    }

    /// A context for `principal`, with a token that is never cancelled.
    #[must_use]
    pub fn with_principal(principal: Principal) -> Self {
        Self {
            principal: Some(principal),
            cancel: CancellationToken::new(),
        }
    }
}

/// Authentication and authorization failures of the kit contracts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ThisError)]
pub enum AuthError {
    #[error("authentication required")]
    Unauthenticated,
    #[error("forbidden")]
    Forbidden,
}

/// First line of every command/query handler: no principal, no work.
///
/// # Errors
/// Returns `AuthError::Unauthenticated` when the context carries no principal.
pub fn require_principal(ctx: &Context) -> Result<&Principal, AuthError> {
    ctx.principal.as_ref().ok_or(AuthError::Unauthenticated)
}

/// Whether the principal carries `role`.
#[must_use]
pub fn has_role(principal: &Principal, role: Role) -> bool {
    principal.roles.iter().any(|r| r == role.as_str())
}

/// A write intent. `TYPE` routes it to its handler and must be unique per command.
pub trait Command: Send + 'static {
    const TYPE: &'static str;
}

/// A read intent. `R` is the read model it answers with.
pub trait Query<R>: Send + 'static {
    const TYPE: &'static str;
}

/// Handles one command type. A handler returns nothing: it succeeds or fails.
#[async_trait]
pub trait CommandHandler<C: Command>: Send + Sync {
    async fn handle(&self, ctx: &Context, command: C) -> Result<(), BoxError>;
}

/// Handles one query type.
#[async_trait]
pub trait QueryHandler<Q, R>: Send + Sync
where
    Q: Query<R>,
{
    async fn handle(&self, ctx: &Context, query: Q) -> Result<R, BoxError>;
}

/// Object-safe entry point of the command bus. Use `CommandBusExt::dispatch` for the typed call.
#[async_trait]
pub trait CommandBus: Send + Sync {
    async fn dispatch_erased(
        &self,
        ctx: &Context,
        type_name: &'static str,
        command: Box<dyn Any + Send>,
    ) -> Result<(), BoxError>;
}

/// Object-safe entry point of the query bus. Use `QueryBusExt::ask` for the typed call.
#[async_trait]
pub trait QueryBus: Send + Sync {
    async fn ask_erased(
        &self,
        ctx: &Context,
        type_name: &'static str,
        query: Box<dyn Any + Send>,
    ) -> Result<Box<dyn Any + Send>, BoxError>;
}

/// Typed helpers over `CommandBus`, usable on `dyn CommandBus`.
#[async_trait]
pub trait CommandBusExt: CommandBus {
    async fn dispatch<C: Command>(&self, ctx: &Context, command: C) -> Result<(), BoxError> {
        self.dispatch_erased(ctx, C::TYPE, Box::new(command)).await
    }
}
impl<T: CommandBus + ?Sized> CommandBusExt for T {}

/// Typed helpers over `QueryBus`, usable on `dyn QueryBus`.
#[async_trait]
pub trait QueryBusExt: QueryBus {
    async fn ask<Q, R>(&self, ctx: &Context, query: Q) -> Result<R, BoxError>
    where
        Q: Query<R>,
        R: Send + 'static,
    {
        let answer = self.ask_erased(ctx, Q::TYPE, Box::new(query)).await?;
        answer
            .downcast::<R>()
            .map(|boxed| *boxed)
            .map_err(|_| BoxError::from("query answer has an unexpected type"))
    }
}
impl<T: QueryBus + ?Sized> QueryBusExt for T {}

/// A domain event. Plain data: the outbox stores it as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainEvent {
    pub type_name: &'static str,
    pub id: String,
    pub occurred_on: SystemTime,
    pub aggregate_id: String,
    /// The event's fields, already encoded by the domain; the outbox stores them verbatim.
    pub payload: String,
}

/// Publishes events in the ambient transaction (the outbox), or directly when there is none.
#[async_trait]
pub trait EventPublisher: Send + Sync {
    async fn publish(&self, ctx: &Context, events: &[DomainEvent]) -> Result<(), BoxError>;
}

/// Handles one event type. Delivery is at-least-once: a handler must be idempotent.
#[async_trait]
pub trait EventHandler: Send + Sync {
    async fn handle(&self, ctx: &Context, event: &DomainEvent) -> Result<(), BoxError>;
}

/// The event bus is also a publisher: it delivers to subscribers.
#[async_trait]
pub trait EventBus: EventPublisher {
    /// Subscribes `handler` to events of `type_name`.
    fn subscribe(&mut self, type_name: &'static str, handler: Box<dyn EventHandler>);
}

/// Future returned by a transaction's work.
pub type TxFuture<'a> = Pin<Box<dyn Future<Output = Result<(), BoxError>> + Send + 'a>>;

/// The work of one transaction: receives the transactional context, writes through it, and returns nothing.
pub type TxWork = Box<dyn for<'a> FnOnce(&'a Context) -> TxFuture<'a> + Send>;

/// Runs `work` atomically: everything it writes through the repositories and the outbox commits or rolls back together.
/// The work's error is returned unchanged, so callers can recover the error type they put in.
#[async_trait]
pub trait Transactor: Send + Sync {
    async fn run(&self, ctx: &Context, work: TxWork) -> Result<(), BoxError>;
}

/// Time is injected so business rules stay deterministic in tests.
pub trait Clock: Send + Sync {
    fn now(&self) -> SystemTime;
}

/// Ids are injected. Must produce UUID text (the storage columns are `uuid`).
pub trait IdGenerator: Send + Sync {
    fn next_id(&self) -> String;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn require_principal_rejects_anonymous_context() {
        assert_eq!(
            require_principal(&Context::anonymous()),
            Err(AuthError::Unauthenticated)
        );
    }

    #[test]
    fn require_principal_returns_the_caller() {
        let principal = Principal {
            subject: "u".into(),
            roles: vec![],
        };
        let ctx = Context::with_principal(principal.clone());
        assert_eq!(require_principal(&ctx), Ok(&principal));
    }

    #[test]
    fn has_role_matches_exact_claim_only() {
        let principal = Principal {
            subject: "u".into(),
            roles: vec!["admin".into()],
        };
        assert!(has_role(&principal, Role::Admin));
        assert!(!has_role(&principal, Role::Author));
        let upper = Principal {
            subject: "u".into(),
            roles: vec!["ADMIN".into()],
        };
        assert!(!has_role(&upper, Role::Admin));
    }

    #[test]
    fn auth_error_messages_are_the_public_wording() {
        assert_eq!(AuthError::Unauthenticated.to_string(), "authentication required");
        assert_eq!(AuthError::Forbidden.to_string(), "forbidden");
    }
}
