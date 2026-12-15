use async_trait::async_trait;
use domain::{Author, AuthorRepository, Course, CourseRepository, DomainError, StoreError};
use kit::Context;

use crate::db::{Db, DbError};

const UNIQUE_VIOLATION: &str = "23505";
const FOREIGN_KEY_VIOLATION: &str = "23503";
const COURSE_AUTHOR_FK: &str = "courses_author_id_fkey";

/// Whether the database rejected a statement with `code`, and for `constraint` when one is given.
fn violates(error: &DbError, code: &str, constraint: Option<&str>) -> bool {
    let DbError::Sql(sqlx::Error::Database(database)) = error else {
        return false;
    };
    database.code().as_deref() == Some(code) && constraint.is_none_or(|name| database.constraint() == Some(name))
}

fn infrastructure(error: DbError) -> StoreError {
    StoreError::Infrastructure(Box::new(error))
}

#[derive(Debug, Clone)]
pub struct PgCourseRepository {
    db: Db,
}

impl PgCourseRepository {
    #[must_use]
    pub fn new(db: &Db) -> Self {
        Self { db: db.clone() }
    }
}

#[async_trait]
impl CourseRepository for PgCourseRepository {
    async fn save(&self, ctx: &Context, course: &Course) -> Result<(), StoreError> {
        let query =
            sqlx::query("INSERT INTO courses (id, name, duration, author_id) VALUES ($1::uuid, $2, $3, $4::uuid)")
                .bind(course.id().as_str())
                .bind(course.name().as_str())
                .bind(course.duration().as_str())
                .bind(course.author_id().as_str());
        match self.db.execute(ctx, "course.insert", query).await {
            Ok(_) => Ok(()),
            Err(error) if violates(&error, UNIQUE_VIOLATION, None) => Err(DomainError::CourseAlreadyExists.into()),
            Err(error) if violates(&error, FOREIGN_KEY_VIOLATION, Some(COURSE_AUTHOR_FK)) => {
                Err(DomainError::AuthorNotFound.into())
            }
            Err(error) => Err(infrastructure(error)),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PgAuthorRepository {
    db: Db,
}

impl PgAuthorRepository {
    #[must_use]
    pub fn new(db: &Db) -> Self {
        Self { db: db.clone() }
    }
}

#[async_trait]
impl AuthorRepository for PgAuthorRepository {
    async fn save(&self, ctx: &Context, author: &Author) -> Result<(), StoreError> {
        let query = sqlx::query("INSERT INTO authors (id, name) VALUES ($1::uuid, $2)")
            .bind(author.id().as_str())
            .bind(author.name().as_str());
        match self.db.execute(ctx, "author.insert", query).await {
            Ok(_) => Ok(()),
            Err(error) if violates(&error, UNIQUE_VIOLATION, None) => Err(DomainError::AuthorAlreadyExists.into()),
            Err(error) => Err(infrastructure(error)),
        }
    }
}
