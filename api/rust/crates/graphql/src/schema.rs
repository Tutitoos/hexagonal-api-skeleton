//! The GraphQL types and resolvers. A resolver turns its input into one command or query and maps the read model back;
//! no business rule lives here.

use std::sync::Arc;

use application::creating::CreateCourseCommand;
use application::finding::{AuthorResponse, CourseById, CourseResponse, Courses, CoursesPage};
use application::registering::RegisterAuthorCommand;
use async_graphql::dataloader::DataLoader;
use async_graphql::{ComplexObject, Context, EmptySubscription, ID, InputObject, Object, Result, Schema, SimpleObject};
use kit::{CommandBus, CommandBusExt, Context as Caller, QueryBus, QueryBusExt};

use crate::loader::AuthorLoader;
use crate::presenter::{Carried, gql};

/// The buses every resolver reaches. Stored once in the schema data.
pub(crate) struct Buses {
    pub(crate) commands: Arc<dyn CommandBus>,
    pub(crate) queries: Arc<dyn QueryBus>,
}

pub(crate) type GraphqlSchema = Schema<QueryRoot, MutationRoot, EmptySubscription>;

/// The schema as SDL. The committed `schema.graphql` pins it.
#[must_use]
pub fn sdl() -> String {
    Schema::new(QueryRoot, MutationRoot, EmptySubscription).sdl()
}

fn caller<'a>(ctx: &'a Context<'_>) -> &'a Caller {
    ctx.data_unchecked::<Caller>()
}

fn buses<'a>(ctx: &'a Context<'_>) -> &'a Buses {
    ctx.data_unchecked::<Buses>()
}

pub struct QueryRoot;

#[Object(name = "Query")]
impl QueryRoot {
    async fn course(&self, ctx: &Context<'_>, id: ID) -> Result<Course> {
        let course: CourseResponse = buses(ctx)
            .queries
            .ask(caller(ctx), CourseById { id: id.0 })
            .await
            .map_err(|error| gql(Carried::use_case(error)))?;
        Ok(course.into())
    }

    /// Paginated, first is capped at 100. Use pageInfo.endCursor as after.
    async fn courses(
        &self,
        ctx: &Context<'_>,
        #[graphql(default = 20)] first: i32,
        after: Option<String>,
    ) -> Result<CourseConnection> {
        let query = Courses {
            first: i64::from(first),
            after: after.unwrap_or_default(),
        };
        let page: CoursesPage = buses(ctx)
            .queries
            .ask(caller(ctx), query)
            .await
            .map_err(|error| gql(Carried::use_case(error)))?;
        Ok(page.into())
    }
}

pub struct MutationRoot;

#[Object(name = "Mutation")]
impl MutationRoot {
    async fn create_course(&self, ctx: &Context<'_>, input: CreateCourseInput) -> Result<CreateCoursePayload> {
        let payload = CreateCoursePayload { id: input.id.clone() };
        let command = CreateCourseCommand {
            id: input.id.0,
            name: input.name,
            duration: input.duration,
            author_id: input.author_id.0,
        };
        buses(ctx)
            .commands
            .dispatch(caller(ctx), command)
            .await
            .map_err(|error| gql(Carried::use_case(error)))?;
        Ok(payload)
    }

    async fn register_author(&self, ctx: &Context<'_>, input: RegisterAuthorInput) -> Result<RegisterAuthorPayload> {
        let payload = RegisterAuthorPayload { id: input.id.clone() };
        let command = RegisterAuthorCommand {
            id: input.id.0,
            name: input.name,
        };
        buses(ctx)
            .commands
            .dispatch(caller(ctx), command)
            .await
            .map_err(|error| gql(Carried::use_case(error)))?;
        Ok(payload)
    }
}

/// A course taught by one author.
#[derive(SimpleObject)]
#[graphql(complex)]
pub struct Course {
    pub id: ID,
    pub name: String,
    pub duration: String,
    #[graphql(skip)]
    pub author_id: String,
}

impl From<CourseResponse> for Course {
    fn from(course: CourseResponse) -> Self {
        Self {
            id: ID(course.id),
            name: course.name,
            duration: course.duration,
            author_id: course.author_id,
        }
    }
}

#[ComplexObject]
impl Course {
    async fn author(&self, ctx: &Context<'_>) -> Result<Author> {
        let loader = ctx.data_unchecked::<DataLoader<AuthorLoader>>();
        let author = loader.load_one(self.author_id.clone()).await.map_err(gql)?;
        author
            .map(Author::from)
            .ok_or_else(|| gql(Carried::use_case(application::finding::author_not_found())))
    }
}

#[derive(SimpleObject)]
pub struct Author {
    pub id: ID,
    pub name: String,
}

impl From<AuthorResponse> for Author {
    fn from(author: AuthorResponse) -> Self {
        Self {
            id: ID(author.id),
            name: author.name,
        }
    }
}

#[derive(SimpleObject)]
pub struct PageInfo {
    pub end_cursor: String,
    pub has_next_page: bool,
}

#[derive(SimpleObject)]
pub struct CourseConnection {
    pub nodes: Vec<Course>,
    pub page_info: PageInfo,
}

impl From<CoursesPage> for CourseConnection {
    fn from(page: CoursesPage) -> Self {
        Self {
            nodes: page.items.into_iter().map(Course::from).collect(),
            page_info: PageInfo {
                end_cursor: page.end_cursor,
                has_next_page: page.has_next_page,
            },
        }
    }
}

#[derive(InputObject)]
pub struct CreateCourseInput {
    /// UUID generated by the client.
    pub id: ID,
    pub name: String,
    pub duration: String,
    pub author_id: ID,
}

#[derive(SimpleObject)]
pub struct CreateCoursePayload {
    pub id: ID,
}

#[derive(InputObject)]
pub struct RegisterAuthorInput {
    /// UUID generated by the client.
    pub id: ID,
    pub name: String,
}

#[derive(SimpleObject)]
pub struct RegisterAuthorPayload {
    pub id: ID,
}
