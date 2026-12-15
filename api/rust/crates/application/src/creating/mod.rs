//! Create a course (write side). Policy: admins create for anyone; authors only for themselves (the JWT `sub` is their author id).
//! The policy is decided before any validation or port call.

use std::sync::Arc;

use async_trait::async_trait;
use domain::{Course, CourseRepository, EventMeta};
use kit::{
    AuthError, BoxError, Clock, Command, CommandHandler, Context, EventPublisher, IdGenerator, Role, Transactor,
    TxFuture, TxWork, has_role, require_principal,
};

use crate::AppError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateCourseCommand {
    pub id: String,
    pub name: String,
    pub duration: String,
    pub author_id: String,
}

impl Command for CreateCourseCommand {
    const TYPE: &'static str = "command.creating.course";
}

/// Ports and time sources of the course creation.
#[derive(Clone)]
pub struct CourseDeps {
    pub courses: Arc<dyn CourseRepository>,
    /// The transactional outbox: stores the events in the same transaction as the course.
    pub publisher: Arc<dyn EventPublisher>,
    pub transactor: Arc<dyn Transactor>,
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn IdGenerator>,
}

pub struct CourseService {
    deps: CourseDeps,
}

impl CourseService {
    #[must_use]
    pub fn new(deps: CourseDeps) -> Self {
        Self { deps }
    }

    /// Saves the course and its event atomically: a stored course always has its event.
    ///
    /// # Errors
    /// Validation errors before the transaction; storage or outbox failures inside it.
    pub async fn create_course(&self, ctx: &Context, command: CreateCourseCommand) -> Result<(), AppError> {
        let meta = EventMeta {
            event_id: self.deps.ids.next_id(),
            occurred_on: self.deps.clock.now(),
        };
        let course = Course::create(&command.id, &command.name, &command.duration, &command.author_id, meta)?;
        let courses = Arc::clone(&self.deps.courses);
        let publisher = Arc::clone(&self.deps.publisher);
        let work: TxWork = Box::new(move |tx| -> TxFuture<'_> {
            Box::pin(async move {
                let mut course = course;
                courses.save(tx, &course).await.map_err(AppError::from)?;
                publisher.publish(tx, &course.pull_events()).await?;
                Ok(())
            })
        });
        self.deps.transactor.run(ctx, work).await.map_err(AppError::from_box)
    }
}

/// Handler of `CreateCourseCommand`. Authorizes, then delegates to the service.
pub struct CreateCourseHandler {
    service: CourseService,
}

impl CreateCourseHandler {
    #[must_use]
    pub fn new(service: CourseService) -> Self {
        Self { service }
    }
}

#[async_trait]
impl CommandHandler<CreateCourseCommand> for CreateCourseHandler {
    async fn handle(&self, ctx: &Context, command: CreateCourseCommand) -> Result<(), BoxError> {
        authorize(ctx, &command)?;
        Ok(self.service.create_course(ctx, command).await?)
    }
}

fn authorize(ctx: &Context, command: &CreateCourseCommand) -> Result<(), AppError> {
    let principal = require_principal(ctx)?;
    if has_role(principal, Role::Admin) {
        return Ok(());
    }
    if has_role(principal, Role::Author) && principal.subject.eq_ignore_ascii_case(&command.author_id) {
        return Ok(());
    }
    Err(AuthError::Forbidden.into())
}
