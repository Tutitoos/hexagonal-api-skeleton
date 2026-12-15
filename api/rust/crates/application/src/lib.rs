//! Use cases: one module per gerund (`creating`, `registering`, `finding`, `increasing`). Modules never import each other.
//!
//! Public surface:
//! - `AppError::{Domain, Auth, InvalidInput, Internal}`; `AppError::from_box(BoxError) -> AppError` recovers the error
//!   a transaction carried; `From` for `DomainError`, `AuthError`, `StoreError`.
//! - `creating`: `CreateCourseCommand`, `CourseService`, `CreateCourseHandler`, `CourseDeps`
//! - `registering`: `RegisterAuthorCommand`, `AuthorService`, `RegisterAuthorHandler`
//! - `finding`: `CourseById`, `Courses`, `AuthorsByIds` queries and their handlers; read ports `CourseReader`,
//!   `AuthorReader`; read models `CourseResponse`, `AuthorResponse`, `CoursesPage`; `MAX_PAGE_SIZE`
//! - `increasing`: `CounterService`, `IncreaseOnCourseCreated`

pub mod creating;
pub mod finding;
pub mod increasing;
pub mod registering;

use domain::{DomainError, StoreError};
use kit::{AuthError, BoxError};
use thiserror::Error;

/// Every error a use case returns. The errcode crate classifies it for clients.
#[derive(Debug, Error)]
pub enum AppError {
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[error(transparent)]
    Auth(#[from] AuthError),
    /// Input rejected before any port call (page size, cursor).
    #[error("{0}")]
    InvalidInput(String),
    #[error("internal error")]
    Internal(BoxError),
}

impl AppError {
    /// Recovers an `AppError` that travelled through a boxed error (a transaction or a bus). Anything else is internal.
    #[must_use]
    pub fn from_box(error: BoxError) -> Self {
        match error.downcast::<Self>() {
            Ok(app) => *app,
            Err(other) => Self::Internal(other),
        }
    }
}

impl From<StoreError> for AppError {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::Domain(domain) => Self::Domain(domain),
            StoreError::Infrastructure(cause) => Self::Internal(cause),
        }
    }
}
