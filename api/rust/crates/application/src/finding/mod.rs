//! Read side: queries, read models and read ports. Policy: any authenticated caller can read.

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use domain::{AuthorId, CourseId, DomainError, StoreError};
use kit::{BoxError, Context, Query, QueryHandler, require_principal};

use crate::AppError;

/// The error for an author a course points to that the store does not have: lets a transport answer
/// `NOT_FOUND` without importing the domain.
#[must_use]
pub fn author_not_found() -> BoxError {
    Box::new(AppError::Domain(DomainError::AuthorNotFound))
}

/// Caps every paginated query.
pub const MAX_PAGE_SIZE: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourseResponse {
    pub id: String,
    pub name: String,
    pub duration: String,
    pub author_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorResponse {
    pub id: String,
    pub name: String,
}

/// A page of courses. `end_cursor` is empty when there is nothing to continue from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoursesPage {
    pub items: Vec<CourseResponse>,
    pub end_cursor: String,
    pub has_next_page: bool,
}

/// Authors by id. Missing ids are absent.
pub type AuthorsResponse = BTreeMap<String, AuthorResponse>;

/// Read port for courses.
#[async_trait]
pub trait CourseReader: Send + Sync {
    /// Returns `DomainError::CourseNotFound` when the id is unknown.
    async fn by_id(&self, ctx: &Context, id: &CourseId) -> Result<CourseResponse, StoreError>;
    /// Keyset pagination on id: rows with id greater than `after` (`None` = from the start), at most `limit`.
    async fn page(
        &self,
        ctx: &Context,
        after: Option<&CourseId>,
        limit: usize,
    ) -> Result<Vec<CourseResponse>, StoreError>;
}

/// Read port for authors: one batched call for any number of ids.
#[async_trait]
pub trait AuthorReader: Send + Sync {
    async fn by_ids(&self, ctx: &Context, ids: &[AuthorId]) -> Result<Vec<AuthorResponse>, StoreError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourseById {
    pub id: String,
}

impl Query<CourseResponse> for CourseById {
    const TYPE: &'static str = "query.finding.course_by_id";
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Courses {
    pub first: i64,
    /// Empty means the first page.
    pub after: String,
}

impl Query<CoursesPage> for Courses {
    const TYPE: &'static str = "query.finding.courses";
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorsByIds {
    pub ids: Vec<String>,
}

impl Query<AuthorsResponse> for AuthorsByIds {
    const TYPE: &'static str = "query.finding.authors_by_ids";
}

pub struct CourseByIdHandler {
    reader: Arc<dyn CourseReader>,
}

impl CourseByIdHandler {
    #[must_use]
    pub fn new(reader: Arc<dyn CourseReader>) -> Self {
        Self { reader }
    }
}

#[async_trait]
impl QueryHandler<CourseById, CourseResponse> for CourseByIdHandler {
    async fn handle(&self, ctx: &Context, query: CourseById) -> Result<CourseResponse, BoxError> {
        require_principal(ctx).map_err(AppError::from)?;
        let id = CourseId::parse(&query.id).map_err(AppError::from)?;
        Ok(self.reader.by_id(ctx, &id).await.map_err(AppError::from)?)
    }
}

pub struct CoursesHandler {
    reader: Arc<dyn CourseReader>,
}

impl CoursesHandler {
    #[must_use]
    pub fn new(reader: Arc<dyn CourseReader>) -> Self {
        Self { reader }
    }
}

#[async_trait]
impl QueryHandler<Courses, CoursesPage> for CoursesHandler {
    async fn handle(&self, ctx: &Context, query: Courses) -> Result<CoursesPage, BoxError> {
        require_principal(ctx).map_err(AppError::from)?;
        let first = page_size(query.first)?;
        let after = cursor(&query.after)?;
        // One extra row tells us whether a next page exists.
        let mut rows = self
            .reader
            .page(ctx, after.as_ref(), first + 1)
            .await
            .map_err(AppError::from)?;
        let has_next_page = rows.len() > first;
        rows.truncate(first);
        let end_cursor = rows.last().map_or_else(String::new, |row| row.id.clone());
        Ok(CoursesPage {
            items: rows,
            end_cursor,
            has_next_page,
        })
    }
}

fn page_size(first: i64) -> Result<usize, AppError> {
    usize::try_from(first)
        .ok()
        .filter(|size| (1..=MAX_PAGE_SIZE).contains(size))
        .ok_or_else(|| AppError::InvalidInput(format!("first must be between 1 and {MAX_PAGE_SIZE}")))
}

fn cursor(after: &str) -> Result<Option<CourseId>, AppError> {
    if after.is_empty() {
        return Ok(None);
    }
    CourseId::parse(after)
        .map(Some)
        .map_err(|_: DomainError| AppError::InvalidInput("invalid cursor".to_owned()))
}

pub struct AuthorsByIdsHandler {
    reader: Arc<dyn AuthorReader>,
}

impl AuthorsByIdsHandler {
    #[must_use]
    pub fn new(reader: Arc<dyn AuthorReader>) -> Self {
        Self { reader }
    }
}

#[async_trait]
impl QueryHandler<AuthorsByIds, AuthorsResponse> for AuthorsByIdsHandler {
    async fn handle(&self, ctx: &Context, query: AuthorsByIds) -> Result<AuthorsResponse, BoxError> {
        require_principal(ctx).map_err(AppError::from)?;
        let ids = query
            .ids
            .iter()
            .map(|id| AuthorId::parse(id))
            .collect::<Result<Vec<_>, DomainError>>()
            .map_err(AppError::from)?;
        let authors = self.reader.by_ids(ctx, &ids).await.map_err(AppError::from)?;
        Ok(authors.into_iter().map(|author| (author.id.clone(), author)).collect())
    }
}
