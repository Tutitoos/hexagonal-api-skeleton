use actix_web::{web, HttpResponse};
use rusqlite::OptionalExtension;
use serde_json::json;

use crate::controllers::internal_error;
use crate::services::ticket_service::{ticket_from_row, TICKET_COLUMNS};
use crate::utils::db;

// Route-level SQL: the handler talks to the database directly and returns the row as the response.
pub async fn get_ticket(path: web::Path<String>) -> HttpResponse {
    let found = db::connection()
        .query_row(
            &format!("SELECT {TICKET_COLUMNS} FROM tickets WHERE id = ?1"),
            [path.as_str()],
            ticket_from_row,
        )
        .optional();
    match found {
        Ok(Some(ticket)) => HttpResponse::Ok().json(ticket),
        Ok(None) => HttpResponse::NotFound().json(json!({ "error": "ticket not found" })),
        Err(err) => internal_error(err),
    }
}

// Hard delete, with no ownership check: any logged-in user can remove any ticket.
pub async fn delete_ticket(path: web::Path<String>) -> HttpResponse {
    match db::connection().execute("DELETE FROM tickets WHERE id = ?1", [path.as_str()]) {
        Ok(_) => HttpResponse::NoContent().finish(),
        Err(err) => internal_error(err),
    }
}
