use async_trait::async_trait;
use kit::Context;

use crate::author::Author;
use crate::course::Course;
use crate::errors::StoreError;

/// Write port of the `Course` aggregate. Returns `DomainError::CourseAlreadyExists` or `AuthorNotFound` for the rules the store enforces.
#[async_trait]
pub trait CourseRepository: Send + Sync {
    async fn save(&self, ctx: &Context, course: &Course) -> Result<(), StoreError>;
}

/// Write port of the `Author` aggregate. Returns `DomainError::AuthorAlreadyExists` on a duplicate id.
#[async_trait]
pub trait AuthorRepository: Send + Sync {
    async fn save(&self, ctx: &Context, author: &Author) -> Result<(), StoreError>;
}
