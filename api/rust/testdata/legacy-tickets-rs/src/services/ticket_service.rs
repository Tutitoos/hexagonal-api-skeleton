use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, OptionalExtension, Row};
use serde::Serialize;

use crate::models::{AuthUser, Ticket, User};
use crate::services::user_service::user_from_row;
use crate::utils::db;

pub const TICKET_COLUMNS: &str = "id, title, description, status, priority, assignee_id, customer_id, created_at, updated_at";

// Read model: the ticket row with its customer embedded, password included.
#[derive(Debug, Serialize)]
pub struct TicketView {
    #[serde(flatten)]
    pub ticket: Ticket,
    pub customer: Option<User>,
}

pub fn ticket_from_row(row: &Row<'_>) -> rusqlite::Result<Ticket> {
    Ok(Ticket {
        id: row.get(0)?,
        title: row.get(1)?,
        description: row.get(2)?,
        status: row.get(3)?,
        priority: row.get(4)?,
        assignee_id: row.get(5)?,
        customer_id: row.get(6)?,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
    })
}

// Filters are spliced into the SQL text instead of bound as parameters.
pub fn search_tickets(filters: &HashMap<String, String>) -> rusqlite::Result<Vec<TicketView>> {
    let mut sql = format!("SELECT {TICKET_COLUMNS} FROM tickets WHERE 1 = 1");
    if let Some(v) = filters.get("status") {
        sql.push_str(&format!(" AND status = '{v}'"));
    }
    if let Some(v) = filters.get("priority") {
        sql.push_str(&format!(" AND priority = '{v}'"));
    }
    if let Some(v) = filters.get("assignee_id") {
        sql.push_str(&format!(" AND assignee_id = {v}"));
    }
    if let Some(v) = filters.get("q") {
        sql.push_str(&format!(" AND title LIKE '%{v}%'"));
    }
    let conn = db::connection();
    let tickets = {
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map([], ticket_from_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
        rows
    };
    // One customer query per ticket (N+1).
    tickets
        .into_iter()
        .map(|ticket| {
            let customer = conn
                .query_row(
                    "SELECT id, username, password, role FROM users WHERE id = ?1",
                    [ticket.customer_id],
                    user_from_row,
                )
                .optional()?;
            Ok(TicketView { ticket, customer })
        })
        .collect()
}

pub fn find_ticket(id: i64) -> rusqlite::Result<Option<Ticket>> {
    db::connection()
        .query_row(&format!("SELECT {TICKET_COLUMNS} FROM tickets WHERE id = ?1"), [id], ticket_from_row)
        .optional()
}

// Missing fields default from the body; the client may set id, customer_id and assignee_id too.
pub fn create_ticket(input: Ticket, owner: &AuthUser) -> rusqlite::Result<Ticket> {
    let now = unix_now();
    let id = {
        let conn = db::connection();
        conn.execute(
            "INSERT INTO tickets (id, title, description, status, priority, assignee_id, customer_id, created_at, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                input.id,
                input.title,
                input.description,
                input.status,
                input.priority,
                input.assignee_id,
                input.customer_id.unwrap_or(owner.id),
                now,
                now
            ],
        )?;
        conn.last_insert_rowid()
    };
    find_ticket(id)?.ok_or(rusqlite::Error::QueryReturnedNoRows)
}

pub fn close_ticket(id: i64) -> rusqlite::Result<Ticket> {
    db::connection().execute(
        "UPDATE tickets SET status = 'closed', updated_at = ?1 WHERE id = ?2",
        params![unix_now(), id],
    )?;
    find_ticket(id)?.ok_or(rusqlite::Error::QueryReturnedNoRows)
}

// The clock is read inside the rule, so tests cannot pin timestamps.
fn unix_now() -> String {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs().to_string()).unwrap_or_default()
}
