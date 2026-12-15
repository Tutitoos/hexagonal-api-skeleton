use std::collections::HashMap;

use actix_web::{web, HttpResponse};
use serde_json::json;

use crate::controllers::internal_error;
use crate::models::{AuthUser, Ticket};
use crate::services::ticket_service;

pub async fn list(query: web::Query<HashMap<String, String>>) -> HttpResponse {
    match ticket_service::search_tickets(&query) {
        Ok(tickets) => HttpResponse::Ok().json(tickets),
        Err(err) => internal_error(err),
    }
}

pub async fn create(body: web::Json<Ticket>, user: web::ReqData<AuthUser>) -> HttpResponse {
    match ticket_service::create_ticket(body.into_inner(), &user) {
        Ok(ticket) => HttpResponse::Created().json(ticket),
        Err(err) => internal_error(err),
    }
}

pub async fn close(path: web::Path<i64>, user: web::ReqData<AuthUser>) -> HttpResponse {
    let id = path.into_inner();
    let ticket = match ticket_service::find_ticket(id) {
        Ok(Some(ticket)) => ticket,
        Ok(None) => return HttpResponse::NotFound().json(json!({ "error": "ticket not found" })),
        Err(err) => return internal_error(err),
    };
    // Business rule in the controller: only agents may close high priority tickets.
    if ticket.priority == "high" && user.role != "agent" {
        return HttpResponse::Forbidden().json(json!({ "error": "only agents can close high priority tickets" }));
    }
    match ticket_service::close_ticket(id) {
        Ok(closed) => HttpResponse::Ok().json(closed),
        Err(err) => internal_error(err),
    }
}
