//! Value objects, aggregates, errors, events and write ports of the `mooc` domain.
//!
//! Public surface:
//! - Values (validated newtypes, `parse(&str) -> Result<_, DomainError>`, `as_str(&self) -> &str`):
//!   `CourseId`, `CourseName`, `CourseDuration`, `AuthorId`, `AuthorName`
//! - Aggregates: `Course::create(id, name, duration, author, EventMeta) -> Result<Course, DomainError>`,
//!   `Course::pull_events(&mut self) -> Vec<DomainEvent>`, `Author::create(id, name) -> Result<Author, DomainError>`
//! - Errors: `DomainError` (specific variants), `DomainError::category() -> ErrorCategory`
//!   (`InvalidArgument | NotFound | AlreadyExists`), `StoreError::{Domain, Infrastructure}` for ports
//! - Events: `COURSE_CREATED`, `EventMeta { event_id, occurred_on }`
//! - Write ports: `CourseRepository::save`, `AuthorRepository::save`
//!
//! Time and ids are injected through `EventMeta`; this crate never reads the clock or makes random ids.

mod author;
mod course;
mod errors;
mod events;
mod ports;
mod values;

pub use author::Author;
pub use course::Course;
pub use errors::{DomainError, ErrorCategory, StoreError};
pub use events::{COURSE_CREATED, EventMeta};
pub use ports::{AuthorRepository, CourseRepository};
pub use values::{AuthorId, AuthorName, CourseDuration, CourseId, CourseName};
