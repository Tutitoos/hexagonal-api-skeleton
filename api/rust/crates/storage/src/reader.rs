use application::finding::{AuthorReader, AuthorResponse, CourseReader, CourseResponse};
use async_trait::async_trait;
use domain::{AuthorId, CourseId, DomainError, StoreError};
use kit::Context;

use crate::db::{Db, DbError};

#[derive(sqlx::FromRow)]
struct CourseRow {
    id: String,
    name: String,
    duration: String,
    author_id: String,
}

impl From<CourseRow> for CourseResponse {
    fn from(row: CourseRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            duration: row.duration,
            author_id: row.author_id,
        }
    }
}

#[derive(sqlx::FromRow)]
struct AuthorRow {
    id: String,
    name: String,
}

impl From<AuthorRow> for AuthorResponse {
    fn from(row: AuthorRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
        }
    }
}

fn infrastructure(error: DbError) -> StoreError {
    StoreError::Infrastructure(Box::new(error))
}

#[derive(Debug, Clone)]
pub struct PgCourseReader {
    db: Db,
}

impl PgCourseReader {
    #[must_use]
    pub fn new(db: &Db) -> Self {
        Self { db: db.clone() }
    }
}

#[async_trait]
impl CourseReader for PgCourseReader {
    async fn by_id(&self, ctx: &Context, id: &CourseId) -> Result<CourseResponse, StoreError> {
        let query = sqlx::query_as::<_, CourseRow>(
            "SELECT id::text AS id, name, duration, author_id::text AS author_id FROM courses WHERE id = $1::uuid",
        )
        .bind(id.as_str());
        let row = self
            .db
            .fetch_optional(ctx, "course.by_id", query)
            .await
            .map_err(infrastructure)?;
        row.map(CourseResponse::from)
            .ok_or(StoreError::Domain(DomainError::CourseNotFound))
    }

    /// Keyset pagination: the first page has no lower bound, later pages start strictly after `after`.
    async fn page(
        &self,
        ctx: &Context,
        after: Option<&CourseId>,
        limit: usize,
    ) -> Result<Vec<CourseResponse>, StoreError> {
        let limit = i64::try_from(limit).map_err(|error| StoreError::Infrastructure(Box::new(error)))?;
        let query = match after {
            None => sqlx::query_as::<_, CourseRow>(
                "SELECT id::text AS id, name, duration, author_id::text AS author_id FROM courses ORDER BY id LIMIT $1",
            )
            .bind(limit),
            Some(after) => sqlx::query_as::<_, CourseRow>(
                "SELECT id::text AS id, name, duration, author_id::text AS author_id FROM courses \
                 WHERE id > $1::uuid ORDER BY id LIMIT $2",
            )
            .bind(after.as_str())
            .bind(limit),
        };
        let rows = self
            .db
            .fetch_all(ctx, "course.page", query)
            .await
            .map_err(infrastructure)?;
        Ok(rows.into_iter().map(CourseResponse::from).collect())
    }
}

#[derive(Debug, Clone)]
pub struct PgAuthorReader {
    db: Db,
}

impl PgAuthorReader {
    #[must_use]
    pub fn new(db: &Db) -> Self {
        Self { db: db.clone() }
    }
}

#[async_trait]
impl AuthorReader for PgAuthorReader {
    /// One statement for any number of ids.
    async fn by_ids(&self, ctx: &Context, ids: &[AuthorId]) -> Result<Vec<AuthorResponse>, StoreError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let ids: Vec<String> = ids.iter().map(|id| id.as_str().to_owned()).collect();
        let query =
            sqlx::query_as::<_, AuthorRow>("SELECT id::text AS id, name FROM authors WHERE id = ANY($1::uuid[])")
                .bind(ids);
        let rows = self
            .db
            .fetch_all(ctx, "author.by_ids", query)
            .await
            .map_err(infrastructure)?;
        Ok(rows.into_iter().map(AuthorResponse::from).collect())
    }
}
