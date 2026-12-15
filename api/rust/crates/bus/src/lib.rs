//! In-process command, query and event buses. Handlers are registered by message type. A message with no handler is an
//! error: silently dropping it would hide a wiring bug.
//!
//! Public surface:
//! - `InMemoryCommandBus::{default, register::<C, H>}` implements `kit::CommandBus` (use `CommandBusExt::dispatch`)
//! - `InMemoryQueryBus::{default, register::<Q, R, H>}` implements `kit::QueryBus` (use `QueryBusExt::ask`)
//! - `InMemoryEventBus::{default}` implements `kit::EventBus`: every subscriber runs, then the first failure is returned
//! - `BusError::{Duplicate, Missing, PayloadMismatch}`, carried inside the returned `BoxError`

use std::any::Any;
use std::collections::HashMap;
use std::marker::PhantomData;

use async_trait::async_trait;
use kit::{
    BoxError, Command, CommandBus, CommandHandler, Context, DomainEvent, EventBus, EventHandler, EventPublisher, Query,
    QueryBus, QueryHandler,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum BusError {
    #[error("{0} already has a handler")]
    Duplicate(&'static str),
    #[error("no handler registered for {0}")]
    Missing(&'static str),
    #[error("payload of {0} has an unexpected type")]
    PayloadMismatch(&'static str),
}

#[async_trait]
trait ErasedCommandHandler: Send + Sync {
    async fn call(&self, ctx: &Context, command: Box<dyn Any + Send>) -> Result<(), BoxError>;
}

struct CommandAdapter<C, H> {
    handler: H,
    _command: PhantomData<fn(C)>,
}

#[async_trait]
impl<C, H> ErasedCommandHandler for CommandAdapter<C, H>
where
    C: Command,
    H: CommandHandler<C>,
{
    async fn call(&self, ctx: &Context, command: Box<dyn Any + Send>) -> Result<(), BoxError> {
        let command = command
            .downcast::<C>()
            .map_err(|_| BusError::PayloadMismatch(C::TYPE))?;
        self.handler.handle(ctx, *command).await
    }
}

#[derive(Default)]
pub struct InMemoryCommandBus {
    handlers: HashMap<&'static str, Box<dyn ErasedCommandHandler>>,
}

impl InMemoryCommandBus {
    /// # Errors
    /// `BusError::Duplicate` when the command type already has a handler.
    pub fn register<C, H>(&mut self, handler: H) -> Result<(), BusError>
    where
        C: Command,
        H: CommandHandler<C> + 'static,
    {
        if self.handlers.contains_key(C::TYPE) {
            return Err(BusError::Duplicate(C::TYPE));
        }
        let adapter = CommandAdapter::<C, H> {
            handler,
            _command: PhantomData,
        };
        self.handlers.insert(C::TYPE, Box::new(adapter));
        Ok(())
    }
}

#[async_trait]
impl CommandBus for InMemoryCommandBus {
    async fn dispatch_erased(
        &self,
        ctx: &Context,
        type_name: &'static str,
        command: Box<dyn Any + Send>,
    ) -> Result<(), BoxError> {
        let handler = self.handlers.get(type_name).ok_or(BusError::Missing(type_name))?;
        handler.call(ctx, command).await
    }
}

#[async_trait]
trait ErasedQueryHandler: Send + Sync {
    async fn ask(&self, ctx: &Context, query: Box<dyn Any + Send>) -> Result<Box<dyn Any + Send>, BoxError>;
}

struct QueryAdapter<Q, R, H> {
    handler: H,
    _query: PhantomData<fn(Q) -> R>,
}

#[async_trait]
impl<Q, R, H> ErasedQueryHandler for QueryAdapter<Q, R, H>
where
    Q: Query<R>,
    R: Send + 'static,
    H: QueryHandler<Q, R>,
{
    async fn ask(&self, ctx: &Context, query: Box<dyn Any + Send>) -> Result<Box<dyn Any + Send>, BoxError> {
        let query = query.downcast::<Q>().map_err(|_| BusError::PayloadMismatch(Q::TYPE))?;
        let answer: Box<dyn Any + Send> = Box::new(self.handler.handle(ctx, *query).await?);
        Ok(answer)
    }
}

#[derive(Default)]
pub struct InMemoryQueryBus {
    handlers: HashMap<&'static str, Box<dyn ErasedQueryHandler>>,
}

impl InMemoryQueryBus {
    /// # Errors
    /// `BusError::Duplicate` when the query type already has a handler.
    pub fn register<Q, R, H>(&mut self, handler: H) -> Result<(), BusError>
    where
        Q: Query<R>,
        R: Send + 'static,
        H: QueryHandler<Q, R> + 'static,
    {
        if self.handlers.contains_key(Q::TYPE) {
            return Err(BusError::Duplicate(Q::TYPE));
        }
        let adapter = QueryAdapter::<Q, R, H> {
            handler,
            _query: PhantomData,
        };
        self.handlers.insert(Q::TYPE, Box::new(adapter));
        Ok(())
    }
}

#[async_trait]
impl QueryBus for InMemoryQueryBus {
    async fn ask_erased(
        &self,
        ctx: &Context,
        type_name: &'static str,
        query: Box<dyn Any + Send>,
    ) -> Result<Box<dyn Any + Send>, BoxError> {
        let handler = self.handlers.get(type_name).ok_or(BusError::Missing(type_name))?;
        handler.ask(ctx, query).await
    }
}

#[derive(Default)]
pub struct InMemoryEventBus {
    subscribers: HashMap<&'static str, Vec<Box<dyn EventHandler>>>,
}

impl EventBus for InMemoryEventBus {
    fn subscribe(&mut self, type_name: &'static str, handler: Box<dyn EventHandler>) {
        self.subscribers.entry(type_name).or_default().push(handler);
    }
}

#[async_trait]
impl EventPublisher for InMemoryEventBus {
    async fn publish(&self, ctx: &Context, events: &[DomainEvent]) -> Result<(), BoxError> {
        let mut first_failure: Option<BoxError> = None;
        for event in events {
            for handler in self.subscribers.get(event.type_name).into_iter().flatten() {
                if let Err(error) = handler.handle(ctx, event).await
                    && first_failure.is_none()
                {
                    first_failure = Some(error);
                }
            }
        }
        first_failure.map_or(Ok(()), Err)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::UNIX_EPOCH;

    use kit::{CommandBusExt, QueryBusExt};

    use super::*;

    #[derive(Debug, PartialEq, Eq)]
    struct Ping(String);
    impl Command for Ping {
        const TYPE: &'static str = "test.ping";
    }

    #[derive(Debug)]
    struct Echo(String);
    impl Query<String> for Echo {
        const TYPE: &'static str = "test.echo";
    }

    #[derive(Clone, Default)]
    struct Recorder(Arc<Mutex<Vec<String>>>);
    impl Recorder {
        fn seen(&self) -> Vec<String> {
            self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
        }
    }

    struct PingHandler(Recorder);
    #[async_trait]
    impl CommandHandler<Ping> for PingHandler {
        async fn handle(&self, _ctx: &Context, command: Ping) -> Result<(), BoxError> {
            self.0.0.lock().unwrap_or_else(PoisonError::into_inner).push(command.0);
            Ok(())
        }
    }

    struct EchoHandler;
    #[async_trait]
    impl QueryHandler<Echo, String> for EchoHandler {
        async fn handle(&self, _ctx: &Context, query: Echo) -> Result<String, BoxError> {
            Ok(format!("echo {}", query.0))
        }
    }

    struct Fails(&'static str);
    #[async_trait]
    impl EventHandler for Fails {
        async fn handle(&self, _ctx: &Context, _event: &DomainEvent) -> Result<(), BoxError> {
            Err(self.0.into())
        }
    }

    struct Records(Recorder, &'static str);
    #[async_trait]
    impl EventHandler for Records {
        async fn handle(&self, _ctx: &Context, _event: &DomainEvent) -> Result<(), BoxError> {
            self.0
                .0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(self.1.to_owned());
            Ok(())
        }
    }

    fn event(type_name: &'static str) -> DomainEvent {
        DomainEvent {
            type_name,
            id: "1".to_owned(),
            occurred_on: UNIX_EPOCH,
            aggregate_id: "a".to_owned(),
            payload: "{}".to_owned(),
        }
    }

    fn bus_error(error: &BoxError) -> &BusError {
        error.downcast_ref::<BusError>().expect("bus errors are BusError")
    }

    #[tokio::test]
    async fn a_dispatched_command_reaches_its_handler() {
        let recorder = Recorder::default();
        let mut bus = InMemoryCommandBus::default();
        bus.register::<Ping, _>(PingHandler(recorder.clone()))
            .expect("registered");

        bus.dispatch(&Context::anonymous(), Ping("hello".into()))
            .await
            .expect("dispatched");

        assert_eq!(recorder.seen(), vec!["hello".to_owned()]);
    }

    #[tokio::test]
    async fn a_command_without_a_handler_fails_loudly() {
        let bus = InMemoryCommandBus::default();
        let error = bus
            .dispatch(&Context::anonymous(), Ping("x".into()))
            .await
            .expect_err("no handler");
        assert!(matches!(bus_error(&error), BusError::Missing("test.ping")));
    }

    #[test]
    fn a_second_handler_for_the_same_type_is_refused() {
        let mut bus = InMemoryCommandBus::default();
        bus.register::<Ping, _>(PingHandler(Recorder::default()))
            .expect("first");
        let error = bus
            .register::<Ping, _>(PingHandler(Recorder::default()))
            .expect_err("duplicate");
        assert!(matches!(error, BusError::Duplicate("test.ping")));
    }

    #[tokio::test]
    async fn an_ask_returns_the_typed_answer() {
        let mut bus = InMemoryQueryBus::default();
        bus.register::<Echo, String, _>(EchoHandler).expect("registered");

        let answer: String = bus
            .ask(&Context::anonymous(), Echo("hi".into()))
            .await
            .expect("answered");

        assert_eq!(answer, "echo hi");
    }

    #[tokio::test]
    async fn a_query_without_a_handler_fails_loudly() {
        let bus = InMemoryQueryBus::default();
        let error = bus
            .ask::<Echo, String>(&Context::anonymous(), Echo("x".into()))
            .await
            .expect_err("no handler");
        assert!(matches!(bus_error(&error), BusError::Missing("test.echo")));
    }

    #[tokio::test]
    async fn every_subscriber_runs_and_the_first_failure_is_returned_afterwards() {
        let recorder = Recorder::default();
        let mut bus = InMemoryEventBus::default();
        bus.subscribe("a", Box::new(Records(recorder.clone(), "before")));
        bus.subscribe("a", Box::new(Fails("first failure")));
        bus.subscribe("a", Box::new(Fails("second failure")));
        bus.subscribe("a", Box::new(Records(recorder.clone(), "after")));

        let error = bus
            .publish(&Context::anonymous(), &[event("a")])
            .await
            .expect_err("one subscriber failed");

        assert_eq!(error.to_string(), "first failure");
        assert_eq!(recorder.seen(), vec!["before".to_owned(), "after".to_owned()]);
    }

    #[tokio::test]
    async fn an_event_without_subscribers_is_delivered_to_nobody() {
        let bus = InMemoryEventBus::default();
        bus.publish(&Context::anonymous(), &[event("unsubscribed")])
            .await
            .expect("nothing to fail");
    }
}
