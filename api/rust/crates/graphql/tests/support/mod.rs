//! Fakes for the buses and the test plumbing, shared by the graphql tests. The fakes record what the resolvers asked for.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::any::Any;
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::sync::{Arc, Mutex};

use application::creating::CreateCourseCommand;
use application::finding::{AuthorResponse, AuthorsByIds, CourseById, CourseResponse, Courses, CoursesPage};
use application::registering::RegisterAuthorCommand;
use async_trait::async_trait;
use axum::body::Body;
use axum::extract::Request;
use domain::DomainError;
use graphql::{GraphqlConfig, GraphqlHandler, create_handler};
use kit::{BoxError, CommandBus, Context, Principal, QueryBus};
use tracing_subscriber::fmt::MakeWriter;

pub const COURSE_ID: &str = "33333333-3333-4333-8333-333333333333";
pub const AUTHOR_ID: &str = "11111111-1111-4111-8111-111111111111";
pub const OTHER_AUTHOR_ID: &str = "22222222-2222-4222-8222-222222222222";

pub const CREATE: &str = "mutation($input: CreateCourseInput!) { createCourse(input: $input) { id } }";
pub const COURSE_BY_ID: &str = "query($id: ID!) { course(id: $id) { id name duration author { id name } } }";

pub fn course() -> CourseResponse {
    CourseResponse {
        id: COURSE_ID.to_owned(),
        name: "Intro".to_owned(),
        duration: "10h".to_owned(),
        author_id: AUTHOR_ID.to_owned(),
    }
}

pub fn ada() -> AuthorResponse {
    AuthorResponse {
        id: AUTHOR_ID.to_owned(),
        name: "Ada".to_owned(),
    }
}

pub fn grace() -> AuthorResponse {
    AuthorResponse {
        id: OTHER_AUTHOR_ID.to_owned(),
        name: "Grace".to_owned(),
    }
}

pub fn principal(subject: &str) -> Principal {
    Principal {
        subject: subject.to_owned(),
        roles: vec!["author".to_owned()],
    }
}

pub fn as_user(subject: &str) -> Context {
    Context::with_principal(principal(subject))
}

#[derive(Debug, PartialEq)]
pub enum Dispatched {
    CreateCourse(CreateCourseCommand),
    RegisterAuthor(RegisterAuthorCommand),
}

/// Records every command with the principal it arrived with. `fail_with` makes every dispatch fail.
#[derive(Default)]
pub struct FakeCommandBus {
    pub calls: Mutex<Vec<(Option<Principal>, Dispatched)>>,
    pub fail_with: Mutex<Option<fn() -> BoxError>>,
}

impl FakeCommandBus {
    pub fn failing(fail: fn() -> BoxError) -> Self {
        Self {
            fail_with: Mutex::new(Some(fail)),
            ..Self::default()
        }
    }
}

#[async_trait]
impl CommandBus for FakeCommandBus {
    async fn dispatch_erased(
        &self,
        ctx: &Context,
        _type_name: &'static str,
        command: Box<dyn Any + Send>,
    ) -> Result<(), BoxError> {
        let dispatched = match command.downcast::<CreateCourseCommand>() {
            Ok(command) => Dispatched::CreateCourse(*command),
            Err(other) => match other.downcast::<RegisterAuthorCommand>() {
                Ok(command) => Dispatched::RegisterAuthor(*command),
                Err(_) => return Err("unexpected command type".into()),
            },
        };
        self.calls.lock().unwrap().push((ctx.principal.clone(), dispatched));
        let failure = *self.fail_with.lock().unwrap();
        match failure {
            Some(make) => Err(make()),
            None => Ok(()),
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Asked {
    Course(String),
    Courses { first: i64, after: String },
    Authors(Vec<String>),
}

/// A query bus over fixed rows. Every question is recorded with the caller's principal.
#[derive(Default)]
pub struct FakeQueryBus {
    pub asked: Mutex<Vec<(Option<Principal>, Asked)>>,
    pub courses: Vec<CourseResponse>,
    pub authors: Vec<AuthorResponse>,
    /// Never answers: the timeout test needs a query that outlives its deadline.
    pub hang: bool,
}

#[async_trait]
impl QueryBus for FakeQueryBus {
    async fn ask_erased(
        &self,
        ctx: &Context,
        _type_name: &'static str,
        query: Box<dyn Any + Send>,
    ) -> Result<Box<dyn Any + Send>, BoxError> {
        if self.hang {
            std::future::pending::<()>().await;
        }
        let (asked, answer): (Asked, Box<dyn Any + Send>) = match query.downcast::<CourseById>() {
            Ok(query) => {
                let found = self.courses.iter().find(|row| row.id == query.id).cloned();
                let answer = found.ok_or_else(|| -> BoxError { Box::new(DomainError::CourseNotFound) })?;
                (Asked::Course(query.id), Box::new(answer))
            }
            Err(other) => match other.downcast::<Courses>() {
                Ok(query) => {
                    let page = CoursesPage {
                        items: self.courses.clone(),
                        end_cursor: self.courses.last().map_or_else(String::new, |row| row.id.clone()),
                        has_next_page: false,
                    };
                    let asked = Asked::Courses {
                        first: query.first,
                        after: query.after,
                    };
                    (asked, Box::new(page))
                }
                Err(other) => match other.downcast::<AuthorsByIds>() {
                    Ok(query) => {
                        let answer: BTreeMap<String, AuthorResponse> = self
                            .authors
                            .iter()
                            .filter(|author| query.ids.contains(&author.id))
                            .map(|author| (author.id.clone(), author.clone()))
                            .collect();
                        (Asked::Authors(query.ids), Box::new(answer))
                    }
                    Err(_) => return Err("unexpected query type".into()),
                },
            },
        };
        self.asked.lock().unwrap().push((ctx.principal.clone(), asked));
        Ok(answer)
    }
}

/// Builds the handler over the fakes.
pub fn handler(commands: Arc<FakeCommandBus>, queries: Arc<FakeQueryBus>, local: bool) -> GraphqlHandler {
    create_handler(GraphqlConfig::new(commands, queries, local))
}

/// The POST /graphql request every test sends.
pub fn post(body: &serde_json::Value) -> Request {
    Request::builder()
        .method("POST")
        .uri("/graphql")
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

/// Runs one request and reads the status and JSON body.
pub async fn send(handler: &GraphqlHandler, body: &serde_json::Value, caller: Context) -> (u16, serde_json::Value) {
    let response = handler(post(body), caller).await;
    let status = response.status().as_u16();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

/// Collects the tracing output written while it is the subscriber's writer.
#[derive(Clone, Default)]
pub struct Captured(pub Arc<Mutex<Vec<u8>>>);

impl Captured {
    pub fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }

    pub fn subscriber(&self) -> impl tracing::Subscriber + Send + Sync + use<> {
        tracing_subscriber::fmt()
            .with_writer(self.clone())
            .with_ansi(false)
            .finish()
    }
}

impl Write for Captured {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Captured {
    type Writer = Captured;

    fn make_writer(&'a self) -> Captured {
        self.clone()
    }
}
