//! PostgreSQL adapter: repositories and readers for the domain ports, the transactor, the migrations, and the
//! transactional outbox with its relay.
//!
//! Public surface:
//! - `Db::connect(url, max_connections, statement_timeout)`, `Db::pool()`, `DbError`
//! - `PgTransactor::new(&db)` implements `kit::Transactor`; the ambient transaction is task-local
//! - `PgCourseRepository::new(&db)`, `PgAuthorRepository::new(&db)` implement the domain write ports
//! - `PgCourseReader::new(&db)`, `PgAuthorReader::new(&db)` implement the `application::finding` read ports
//! - `migrate::up(pool, dir)`, `migrate::down(pool, dir, steps)`
//! - `Outbox::new(&db, &telemetry)` implements `kit::EventPublisher`
//! - `Relay::new(&db, decoders, publisher, &telemetry, batch_size, interval)`: `drain(ctx)`, `run(cancel)`
//! - `Telemetry { meter, propagator }`: the OpenTelemetry API handles, built by the composition root

mod db;
mod outbox;
mod reader;
mod relay;
mod repository;
mod telemetry;
mod transactor;

pub mod migrate;

pub use db::{Db, DbError};
pub use outbox::Outbox;
pub use reader::{PgAuthorReader, PgCourseReader};
pub use relay::{Decoder, DecoderMap, Relay, StoredEvent};
pub use repository::{PgAuthorRepository, PgCourseRepository};
pub use telemetry::Telemetry;
pub use transactor::PgTransactor;
