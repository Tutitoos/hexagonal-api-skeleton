use rusqlite::{params, Row};

use crate::models::User;
use crate::utils::db;

pub fn user_from_row(row: &Row<'_>) -> rusqlite::Result<User> {
    Ok(User { id: row.get(0)?, username: row.get(1)?, password: row.get(2)?, role: row.get(3)? })
}

// Writes the caller's password and role as sent, then returns the stored row.
pub fn create_user(input: User) -> rusqlite::Result<User> {
    let id = {
        let conn = db::connection();
        conn.execute(
            "INSERT INTO users (username, password, role) VALUES (?1, ?2, ?3)",
            params![input.username, input.password, input.role],
        )?;
        conn.last_insert_rowid()
    };
    db::connection().query_row("SELECT id, username, password, role FROM users WHERE id = ?1", [id], user_from_row)
}
