use std::fmt::{Debug, Display};

use actix_web::HttpResponse;
use serde_json::json;

pub mod ticket_controller;
pub mod user_controller;

// Raw error text and debug output go straight to the client.
pub fn internal_error(err: impl Display + Debug) -> HttpResponse {
    HttpResponse::InternalServerError().json(json!({ "error": err.to_string(), "stack": format!("{err:?}") }))
}
