use actix_web::{http::StatusCode, test, App};
use legacy_tickets_rs::routes;
use serde_json::{json, Value};

// Runs against an in-memory database, as the TS smoke test does.
#[actix_web::test]
async fn agent_logs_in_opens_a_ticket_and_sees_it_in_the_list() {
    std::env::set_var("DB_PATH", ":memory:");
    let app = test::init_service(App::new().configure(routes::configure)).await;

    let login = test::TestRequest::post()
        .uri("/api/v1/login")
        .set_json(json!({ "username": "agent", "password": "agent-pass" }))
        .to_request();
    let resp = test::call_service(&app, login).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = test::read_body_json(resp).await;
    let auth = format!("Bearer {}", body["token"].as_str().unwrap());

    let created = test::TestRequest::post()
        .uri("/api/v1/tickets")
        .insert_header(("authorization", auth.as_str()))
        .set_json(json!({ "title": "Printer on fire", "description": "Floor 2", "priority": "normal" }))
        .to_request();
    let resp = test::call_service(&app, created).await;
    assert_eq!(resp.status(), StatusCode::CREATED);

    let list = test::TestRequest::get()
        .uri("/api/v1/tickets")
        .insert_header(("authorization", auth.as_str()))
        .to_request();
    let tickets: Value = test::call_and_read_body_json(&app, list).await;
    let titles: Vec<&str> = tickets.as_array().unwrap().iter().map(|t| t["title"].as_str().unwrap()).collect();
    assert_eq!(titles, vec!["Printer on fire"]);
}
