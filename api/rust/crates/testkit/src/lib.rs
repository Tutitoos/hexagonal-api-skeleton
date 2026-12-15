//! Test helpers for the core crates: a fixed clock, sequential ids, principals, and in-memory fakes of the ports that
//! record their calls. Production code never depends on this crate.
//!
//! Public surface:
//! - ids and principals: `ADMIN_ID`, `AUTHOR_ID`, `OTHER_AUTHOR_ID`, `COURSE_ID`, `as_user(subject, roles)`
//! - clocks and ids: `FixedClock`, `SequentialIds`
//! - fakes: `FakeCourseRepository`, `FakeAuthorRepository`, `FakeEventPublisher`, `FakeTransactor`,
//!   `FakeCourseReader`, `FakeAuthorReader`; each has `Failure` injection and records its calls.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use application::finding::{AuthorReader, AuthorResponse, CourseReader, CourseResponse};
use async_trait::async_trait;
use domain::{Author, AuthorId, AuthorRepository, Course, CourseId, CourseRepository, DomainError, StoreError};
use kit::{BoxError, Clock, Context, DomainEvent, EventPublisher, IdGenerator, Principal, Transactor, TxWork};

pub const ADMIN_ID: &str = "00000000-0000-4000-8000-000000000001";
pub const AUTHOR_ID: &str = "11111111-1111-4111-8111-111111111111";
pub const OTHER_AUTHOR_ID: &str = "22222222-2222-4222-8222-222222222222";
pub const COURSE_ID: &str = "33333333-3333-4333-8333-333333333333";

/// A context for `subject` with `roles`.
#[must_use]
pub fn as_user(subject: &str, roles: &[&str]) -> Context {
    Context::with_principal(Principal {
        subject: subject.to_owned(),
        roles: roles.iter().map(|role| (*role).to_owned()).collect(),
    })
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A clock that always answers 2026-01-02T03:04:05Z.
#[derive(Debug, Clone, Copy)]
pub struct FixedClock {
    pub at: SystemTime,
}

impl Default for FixedClock {
    fn default() -> Self {
        Self {
            at: UNIX_EPOCH + Duration::from_secs(1_767_323_045),
        }
    }
}

impl Clock for FixedClock {
    fn now(&self) -> SystemTime {
        self.at
    }
}

/// Ids `event-1`, `event-2`, ...
#[derive(Debug, Default)]
pub struct SequentialIds {
    next: Mutex<u64>,
}

impl IdGenerator for SequentialIds {
    fn next_id(&self) -> String {
        let mut next = locked(&self.next);
        *next += 1;
        format!("event-{next}")
    }
}

/// Failure injected into a fake port.
#[derive(Debug, Clone)]
pub enum Failure {
    /// A business rule of the store (duplicate, missing parent).
    Domain(DomainError),
    /// An infrastructure outage.
    Infrastructure(&'static str),
}

impl Failure {
    fn to_store_error(&self) -> StoreError {
        match self {
            Self::Domain(error) => StoreError::Domain(error.clone()),
            Self::Infrastructure(message) => StoreError::Infrastructure((*message).into()),
        }
    }
}

#[derive(Debug, Default)]
pub struct FakeCourseRepository {
    pub saved: Mutex<Vec<Course>>,
    pub failure: Mutex<Option<Failure>>,
}

#[async_trait]
impl CourseRepository for FakeCourseRepository {
    async fn save(&self, _ctx: &Context, course: &Course) -> Result<(), StoreError> {
        if let Some(failure) = locked(&self.failure).as_ref() {
            return Err(failure.to_store_error());
        }
        locked(&self.saved).push(course.clone());
        Ok(())
    }
}

#[derive(Debug, Default)]
pub struct FakeAuthorRepository {
    pub saved: Mutex<Vec<Author>>,
    pub failure: Mutex<Option<Failure>>,
}

#[async_trait]
impl AuthorRepository for FakeAuthorRepository {
    async fn save(&self, _ctx: &Context, author: &Author) -> Result<(), StoreError> {
        if let Some(failure) = locked(&self.failure).as_ref() {
            return Err(failure.to_store_error());
        }
        locked(&self.saved).push(author.clone());
        Ok(())
    }
}

#[derive(Debug, Default)]
pub struct FakeEventPublisher {
    pub published: Mutex<Vec<DomainEvent>>,
    pub failure: Mutex<Option<&'static str>>,
}

#[async_trait]
impl EventPublisher for FakeEventPublisher {
    async fn publish(&self, _ctx: &Context, events: &[DomainEvent]) -> Result<(), BoxError> {
        if let Some(message) = *locked(&self.failure) {
            return Err(message.into());
        }
        locked(&self.published).extend(events.iter().cloned());
        Ok(())
    }
}

/// Runs the work inline and counts the transactions opened.
#[derive(Debug, Default)]
pub struct FakeTransactor {
    pub opened: Mutex<usize>,
}

#[async_trait]
impl Transactor for FakeTransactor {
    async fn run(&self, ctx: &Context, work: TxWork) -> Result<(), BoxError> {
        *locked(&self.opened) += 1;
        work(ctx).await
    }
}

/// A course reader over fixed rows. `by_id` answers `CourseNotFound` for unknown ids.
#[derive(Debug, Default)]
pub struct FakeCourseReader {
    pub rows: Vec<CourseResponse>,
    pub page_calls: Mutex<Vec<(Option<String>, usize)>>,
}

#[async_trait]
impl CourseReader for FakeCourseReader {
    async fn by_id(&self, _ctx: &Context, id: &CourseId) -> Result<CourseResponse, StoreError> {
        self.rows
            .iter()
            .find(|row| row.id == id.as_str())
            .cloned()
            .ok_or(StoreError::Domain(DomainError::CourseNotFound))
    }

    async fn page(
        &self,
        _ctx: &Context,
        after: Option<&CourseId>,
        limit: usize,
    ) -> Result<Vec<CourseResponse>, StoreError> {
        locked(&self.page_calls).push((after.map(|id| id.as_str().to_owned()), limit));
        Ok(self
            .rows
            .iter()
            .filter(|row| after.is_none_or(|id| row.id.as_str() > id.as_str()))
            .take(limit)
            .cloned()
            .collect())
    }
}

/// An author reader over fixed rows that counts its calls.
#[derive(Debug, Default)]
pub struct FakeAuthorReader {
    pub rows: Vec<AuthorResponse>,
    pub calls: Mutex<usize>,
}

#[async_trait]
impl AuthorReader for FakeAuthorReader {
    async fn by_ids(&self, _ctx: &Context, ids: &[AuthorId]) -> Result<Vec<AuthorResponse>, StoreError> {
        *locked(&self.calls) += 1;
        Ok(self
            .rows
            .iter()
            .filter(|row| ids.iter().any(|id| id.as_str() == row.id))
            .cloned()
            .collect())
    }
}
