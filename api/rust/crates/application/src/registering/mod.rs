//! Register an author (write side). Policy: admin only.

use std::sync::Arc;

use async_trait::async_trait;
use domain::{Author, AuthorRepository};
use kit::{AuthError, BoxError, Command, CommandHandler, Context, Role, has_role, require_principal};

use crate::AppError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterAuthorCommand {
    pub id: String,
    pub name: String,
}

impl Command for RegisterAuthorCommand {
    const TYPE: &'static str = "command.registering.author";
}

pub struct AuthorService {
    authors: Arc<dyn AuthorRepository>,
}

impl AuthorService {
    #[must_use]
    pub fn new(authors: Arc<dyn AuthorRepository>) -> Self {
        Self { authors }
    }

    /// # Errors
    /// Validation errors before the store is touched; duplicate ids and storage failures from it.
    pub async fn register_author(&self, ctx: &Context, id: &str, name: &str) -> Result<(), AppError> {
        let author = Author::create(id, name)?;
        self.authors.save(ctx, &author).await?;
        Ok(())
    }
}

pub struct RegisterAuthorHandler {
    service: AuthorService,
}

impl RegisterAuthorHandler {
    #[must_use]
    pub fn new(service: AuthorService) -> Self {
        Self { service }
    }
}

#[async_trait]
impl CommandHandler<RegisterAuthorCommand> for RegisterAuthorHandler {
    async fn handle(&self, ctx: &Context, command: RegisterAuthorCommand) -> Result<(), BoxError> {
        let principal = require_principal(ctx).map_err(AppError::from)?;
        if !has_role(principal, Role::Admin) {
            return Err(AppError::from(AuthError::Forbidden).into());
        }
        Ok(self.service.register_author(ctx, &command.id, &command.name).await?)
    }
}
