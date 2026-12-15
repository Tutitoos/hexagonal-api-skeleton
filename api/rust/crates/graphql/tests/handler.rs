//! Behaviour of the GraphQL handler over fake buses: the exact commands and queries, the error presenter, the dataloader,
//! the limits and the introspection rules.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use application::creating::CreateCourseCommand;
use application::finding::{CourseReader, CourseResponse, Courses, CoursesHandler, CoursesPage};
use application::registering::RegisterAuthorCommand;
use async_trait::async_trait;
use axum::body::Body;
use axum::extract::Request;
use domain::{CourseId, DomainError, StoreError};
use graphql::{GraphqlConfig, create_handler};
use kit::{AuthError, BoxError, Context};
use serde_json::{Value, json};
use support::*;
use tracing::instrument::WithSubscriber;

fn create_variables() -> Value {
    json!({"input": {"id": COURSE_ID, "name": "Intro", "duration": "10h", "authorId": AUTHOR_ID}})
}

fn create_body() -> Value {
    json!({"query": CREATE, "variables": create_variables()})
}

fn create_command() -> CreateCourseCommand {
    CreateCourseCommand {
        id: COURSE_ID.to_owned(),
        name: "Intro".to_owned(),
        duration: "10h".to_owned(),
        author_id: AUTHOR_ID.to_owned(),
    }
}

fn aliases(count: usize) -> String {
    let fields: Vec<String> = (0..count)
        .map(|i| format!("a{i}: course(id: \"{COURSE_ID}\") {{ id name duration author {{ id name }} }}"))
        .collect();
    format!("{{ {} }}", fields.join(" "))
}

#[tokio::test]
async fn create_course_dispatches_the_exact_command_with_the_principal() {
    let commands = Arc::new(FakeCommandBus::default());
    let handler = handler(commands.clone(), Arc::new(FakeQueryBus::default()), false);

    let (status, body) = send(&handler, &create_body(), as_user(AUTHOR_ID)).await;

    assert_eq!(status, 200);
    assert_eq!(body, json!({"data": {"createCourse": {"id": COURSE_ID}}}));
    let calls = commands.calls.lock().unwrap();
    assert_eq!(
        *calls,
        vec![(Some(principal(AUTHOR_ID)), Dispatched::CreateCourse(create_command()))]
    );
}

#[tokio::test]
async fn register_author_dispatches_the_exact_command_for_an_anonymous_caller() {
    let commands = Arc::new(FakeCommandBus::default());
    let handler = handler(commands.clone(), Arc::new(FakeQueryBus::default()), false);
    let body = json!({
        "query": "mutation($input: RegisterAuthorInput!) { registerAuthor(input: $input) { id } }",
        "variables": {"input": {"id": AUTHOR_ID, "name": "Ada"}},
    });

    let (status, response) = send(&handler, &body, Context::anonymous()).await;

    assert_eq!(status, 200);
    assert_eq!(response, json!({"data": {"registerAuthor": {"id": AUTHOR_ID}}}));
    let expected = RegisterAuthorCommand {
        id: AUTHOR_ID.to_owned(),
        name: "Ada".to_owned(),
    };
    assert_eq!(
        *commands.calls.lock().unwrap(),
        vec![(None, Dispatched::RegisterAuthor(expected))]
    );
}

#[tokio::test]
async fn course_by_id_maps_the_course_with_its_author_and_asks_the_exact_queries() {
    let queries = Arc::new(FakeQueryBus {
        courses: vec![course()],
        authors: vec![ada()],
        ..FakeQueryBus::default()
    });
    let handler = handler(Arc::new(FakeCommandBus::default()), queries.clone(), false);

    let (_, body) = send(
        &handler,
        &json!({"query": COURSE_BY_ID, "variables": {"id": COURSE_ID}}),
        as_user(AUTHOR_ID),
    )
    .await;

    assert_eq!(
        body,
        json!({"data": {"course": {
            "id": COURSE_ID, "name": "Intro", "duration": "10h",
            "author": {"id": AUTHOR_ID, "name": "Ada"},
        }}})
    );
    let asked = queries.asked.lock().unwrap();
    assert_eq!(
        *asked,
        vec![
            (Some(principal(AUTHOR_ID)), Asked::Course(COURSE_ID.to_owned())),
            (Some(principal(AUTHOR_ID)), Asked::Authors(vec![AUTHOR_ID.to_owned()])),
        ]
    );
}

#[tokio::test]
async fn courses_page_has_nodes_and_page_info_and_first_defaults_to_twenty() {
    let queries = Arc::new(FakeQueryBus {
        courses: vec![course()],
        ..FakeQueryBus::default()
    });
    let handler = handler(Arc::new(FakeCommandBus::default()), queries.clone(), false);

    let (_, page) = send(
        &handler,
        &json!({"query": "{ courses(first: 2, after: \"c0\") { nodes { id } pageInfo { endCursor hasNextPage } } }"}),
        as_user(AUTHOR_ID),
    )
    .await;
    let (_, default_page) = send(
        &handler,
        &json!({"query": "{ courses { nodes { id } } }"}),
        as_user(AUTHOR_ID),
    )
    .await;

    assert_eq!(
        page,
        json!({"data": {"courses": {
            "nodes": [{"id": COURSE_ID}],
            "pageInfo": {"endCursor": COURSE_ID, "hasNextPage": false},
        }}})
    );
    assert_eq!(default_page["data"]["courses"]["nodes"], json!([{"id": COURSE_ID}]));
    let asked = queries.asked.lock().unwrap();
    assert_eq!(
        asked.iter().map(|(_, query)| query).collect::<Vec<_>>(),
        vec![
            &Asked::Courses {
                first: 2,
                after: "c0".to_owned()
            },
            &Asked::Courses {
                first: 20,
                after: String::new()
            },
        ]
    );
}

struct CountingReader {
    reads: Arc<AtomicUsize>,
}

#[async_trait]
impl CourseReader for CountingReader {
    async fn by_id(&self, _ctx: &Context, _id: &CourseId) -> Result<CourseResponse, StoreError> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        Err(StoreError::Domain(DomainError::CourseNotFound))
    }

    async fn page(
        &self,
        _ctx: &Context,
        _after: Option<&CourseId>,
        _limit: usize,
    ) -> Result<Vec<CourseResponse>, StoreError> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        Ok(Vec::new())
    }
}

#[tokio::test]
async fn first_above_one_hundred_is_bad_user_input_before_any_read() {
    let reads = Arc::new(AtomicUsize::new(0));
    let mut queries = bus::InMemoryQueryBus::default();
    queries
        .register::<Courses, CoursesPage, _>(CoursesHandler::new(Arc::new(CountingReader { reads: reads.clone() })))
        .unwrap();
    let handler = create_handler(GraphqlConfig::new(
        Arc::new(FakeCommandBus::default()),
        Arc::new(queries),
        false,
    ));

    let (_, body) = send(
        &handler,
        &json!({"query": "{ courses(first: 101) { nodes { id } } }"}),
        as_user(AUTHOR_ID),
    )
    .await;

    assert_eq!(body["errors"][0]["message"], "first must be between 1 and 100");
    assert_eq!(body["errors"][0]["extensions"]["code"], "BAD_USER_INPUT");
    assert_eq!(reads.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn business_errors_keep_their_message_and_map_to_their_code() {
    type Failure = fn() -> BoxError;
    let cases: [(Failure, &str, &str); 5] = [
        (
            || Box::new(DomainError::EmptyCourseName),
            "BAD_USER_INPUT",
            "course name can not be empty",
        ),
        (
            || Box::new(DomainError::CourseNotFound),
            "NOT_FOUND",
            "course not found",
        ),
        (
            || Box::new(DomainError::CourseAlreadyExists),
            "CONFLICT",
            "course already exists",
        ),
        (
            || Box::new(AuthError::Unauthenticated),
            "UNAUTHENTICATED",
            "authentication required",
        ),
        (|| Box::new(AuthError::Forbidden), "FORBIDDEN", "forbidden"),
    ];
    for (fail, code, message) in cases {
        let handler = handler(
            Arc::new(FakeCommandBus::failing(fail)),
            Arc::new(FakeQueryBus::default()),
            false,
        );

        let (status, body) = send(&handler, &create_body(), as_user(AUTHOR_ID)).await;

        assert_eq!(status, 200, "{code}");
        assert_eq!(body["errors"][0]["message"], message, "{code}");
        assert_eq!(body["errors"][0]["extensions"]["code"], code);
    }
}

#[tokio::test]
async fn an_internal_error_hides_its_cause_and_is_logged_exactly_once() {
    let commands = Arc::new(FakeCommandBus::failing(|| {
        Box::new(std::io::Error::other(
            "connect ECONNREFUSED 10.0.0.5:5432 password=hunter2",
        ))
    }));
    let handler = handler(commands, Arc::new(FakeQueryBus::default()), false);
    let logs = Captured::default();

    let (status, body) = send(&handler, &create_body(), as_user(AUTHOR_ID))
        .with_subscriber(logs.subscriber())
        .await;

    assert_eq!(status, 200);
    assert_eq!(body["errors"][0]["message"], "internal error");
    assert_eq!(body["errors"][0]["extensions"]["code"], "INTERNAL");
    assert!(!body.to_string().contains("hunter2"));
    assert_eq!(logs.text().matches("graphql internal error").count(), 1);
}

#[tokio::test]
async fn an_unknown_field_or_a_syntax_error_is_bad_user_input_before_any_bus_call() {
    for query in ["{ cours(id: \"1\") { id } }", "{ course(id: }"] {
        let queries = Arc::new(FakeQueryBus {
            courses: vec![course()],
            ..FakeQueryBus::default()
        });
        let handler = handler(Arc::new(FakeCommandBus::default()), queries.clone(), false);

        let (_, body) = send(&handler, &json!({ "query": query }), as_user(AUTHOR_ID)).await;

        assert_eq!(body["errors"][0]["extensions"]["code"], "BAD_USER_INPUT", "{query}");
        assert!(queries.asked.lock().unwrap().is_empty(), "{query}");
    }
}

#[tokio::test]
async fn field_suggestions_show_only_in_the_local_env() {
    let query = json!({"query": "{ cours(id: \"1\") { id } }"});
    let production = handler(
        Arc::new(FakeCommandBus::default()),
        Arc::new(FakeQueryBus::default()),
        false,
    );
    let local = handler(
        Arc::new(FakeCommandBus::default()),
        Arc::new(FakeQueryBus::default()),
        true,
    );

    let (_, hidden) = send(&production, &query, as_user(AUTHOR_ID)).await;
    let (_, shown) = send(&local, &query, as_user(AUTHOR_ID)).await;

    assert!(
        !hidden["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("Did you mean")
    );
    assert!(shown["errors"][0]["message"].as_str().unwrap().contains("Did you mean"));
}

#[tokio::test]
async fn the_authors_of_a_page_of_courses_come_from_one_authors_query() {
    let second = CourseResponse {
        id: "44444444-4444-4444-8444-444444444444".to_owned(),
        author_id: OTHER_AUTHOR_ID.to_owned(),
        ..course()
    };
    let third = CourseResponse {
        id: "55555555-5555-4555-8555-555555555555".to_owned(),
        ..course()
    };
    let queries = Arc::new(FakeQueryBus {
        courses: vec![course(), second, third],
        authors: vec![ada(), grace()],
        ..FakeQueryBus::default()
    });
    let handler = handler(Arc::new(FakeCommandBus::default()), queries.clone(), false);

    let (_, body) = send(
        &handler,
        &json!({"query": "{ courses(first: 3) { nodes { author { name } } } }"}),
        as_user(AUTHOR_ID),
    )
    .await;

    assert_eq!(
        body["data"]["courses"]["nodes"],
        json!([{"author": {"name": "Ada"}}, {"author": {"name": "Grace"}}, {"author": {"name": "Ada"}}])
    );
    let asked = queries.asked.lock().unwrap();
    let author_queries: Vec<&Asked> = asked
        .iter()
        .map(|(_, query)| query)
        .filter(|query| matches!(query, Asked::Authors(_)))
        .collect();
    assert_eq!(author_queries.len(), 1);
    let Asked::Authors(ids) = author_queries[0] else {
        panic!("not an authors query");
    };
    let mut ids = ids.clone();
    ids.sort();
    assert_eq!(ids, vec![AUTHOR_ID.to_owned(), OTHER_AUTHOR_ID.to_owned()]);
}

#[tokio::test]
async fn a_query_over_the_complexity_limit_never_reaches_a_bus() {
    let queries = Arc::new(FakeQueryBus {
        courses: vec![course()],
        authors: vec![ada()],
        ..FakeQueryBus::default()
    });
    let handler = handler(Arc::new(FakeCommandBus::default()), queries.clone(), false);

    // Seven fields per alias: 50 aliases run 350 fields, above the default limit of 300.
    let (_, body) = send(&handler, &json!({"query": aliases(50)}), as_user(AUTHOR_ID)).await;

    assert_eq!(body["errors"][0]["extensions"]["code"], "BAD_USER_INPUT");
    assert!(
        body["errors"][0]["message"].as_str().unwrap().contains("complex"),
        "{body}"
    );
    assert!(queries.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_query_under_the_complexity_limit_runs() {
    let queries = Arc::new(FakeQueryBus {
        courses: vec![course()],
        authors: vec![ada()],
        ..FakeQueryBus::default()
    });
    let handler = handler(Arc::new(FakeCommandBus::default()), queries, false);

    // 42 aliases run 294 fields: under the default limit of 300.
    let (_, body) = send(&handler, &json!({"query": aliases(42)}), as_user(AUTHOR_ID)).await;

    assert!(body.get("errors").is_none(), "{body}");
    assert_eq!(body["data"].as_object().unwrap().len(), 42);
}

#[tokio::test]
async fn a_query_deeper_than_the_depth_limit_never_reaches_a_bus() {
    let queries = Arc::new(FakeQueryBus {
        courses: vec![course()],
        ..FakeQueryBus::default()
    });
    let handler = create_handler(GraphqlConfig {
        max_depth: 2,
        ..GraphqlConfig::new(Arc::new(FakeCommandBus::default()), queries.clone(), false)
    });

    // course -> author -> name is three levels deep.
    let (_, body) = send(
        &handler,
        &json!({"query": "{ course(id: \"33333333-3333-4333-8333-333333333333\") { author { name } } }"}),
        as_user(AUTHOR_ID),
    )
    .await;

    assert_eq!(body["errors"][0]["extensions"]["code"], "BAD_USER_INPUT");
    assert!(
        body["errors"][0]["message"].as_str().unwrap().contains("nested"),
        "{body}"
    );
    assert!(queries.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_body_over_one_mebibyte_is_refused_before_it_is_parsed() {
    let queries = Arc::new(FakeQueryBus::default());
    let handler = handler(Arc::new(FakeCommandBus::default()), queries.clone(), false);
    let padding = "x".repeat(1024 * 1024);
    let body = format!("{{\"query\":\"{{ __typename }}\",\"padding\":\"{padding}\"}}");
    let request = Request::builder()
        .method("POST")
        .uri("/graphql")
        .body(Body::from(body))
        .unwrap();

    let response = handler(request, as_user(AUTHOR_ID)).await;

    assert_eq!(response.status(), 413);
    assert!(queries.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_body_that_is_not_a_graphql_request_is_a_bad_request() {
    let handler = handler(
        Arc::new(FakeCommandBus::default()),
        Arc::new(FakeQueryBus::default()),
        false,
    );
    let request = Request::builder()
        .method("POST")
        .uri("/graphql")
        .body(Body::from("not json"))
        .unwrap();

    let response = handler(request, as_user(AUTHOR_ID)).await;
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: Value = serde_json::from_slice(&bytes).unwrap();

    assert_eq!(body["errors"][0]["extensions"]["code"], "BAD_USER_INPUT");
}

#[tokio::test]
async fn a_request_outliving_its_timeout_answers_504_with_a_generic_message() {
    let queries = Arc::new(FakeQueryBus {
        hang: true,
        ..FakeQueryBus::default()
    });
    let handler = create_handler(GraphqlConfig {
        request_timeout: Duration::from_millis(20),
        ..GraphqlConfig::new(Arc::new(FakeCommandBus::default()), queries, false)
    });

    let (status, body) = send(
        &handler,
        &json!({"query": COURSE_BY_ID, "variables": {"id": COURSE_ID}}),
        as_user(AUTHOR_ID),
    )
    .await;

    assert_eq!(status, 504);
    assert_eq!(body["errors"][0]["message"], "internal error");
    assert_eq!(body["errors"][0]["extensions"]["code"], "INTERNAL");
}

#[tokio::test]
async fn introspection_is_refused_outside_the_local_env() {
    let query = json!({"query": "{ __schema { queryType { name } } }"});
    let production = handler(
        Arc::new(FakeCommandBus::default()),
        Arc::new(FakeQueryBus::default()),
        false,
    );
    let local = handler(
        Arc::new(FakeCommandBus::default()),
        Arc::new(FakeQueryBus::default()),
        true,
    );

    let (_, refused) = send(&production, &query, as_user(AUTHOR_ID)).await;
    let (_, served) = send(&local, &query, as_user(AUTHOR_ID)).await;

    // Refused: the schema is not served, not even its root type name.
    assert_eq!(refused["data"], json!({"__schema": null}));
    assert_eq!(served["data"], json!({"__schema": {"queryType": {"name": "Query"}}}));
}
