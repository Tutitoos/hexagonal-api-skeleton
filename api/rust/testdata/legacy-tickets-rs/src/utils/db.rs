use std::sync::{LazyLock, Mutex, MutexGuard};

use rusqlite::Connection;

use crate::config::CONFIG;

// One connection for the whole process, shared by every route, service and controller.
static DB: LazyLock<Mutex<Connection>> = LazyLock::new(|| {
    let conn = Connection::open(&CONFIG.db_path).expect("open database");
    // Schema is created on every start; there are no migrations.
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS users (
            id INTEGER PRIMARY KEY,
            username TEXT UNIQUE NOT NULL,
            password TEXT NOT NULL,
            role TEXT NOT NULL DEFAULT 'customer'
        );
        CREATE TABLE IF NOT EXISTS tickets (
            id INTEGER PRIMARY KEY,
            title TEXT NOT NULL,
            description TEXT,
            status TEXT NOT NULL DEFAULT 'open',
            priority TEXT NOT NULL DEFAULT 'normal',
            assignee_id INTEGER REFERENCES users(id),
            customer_id INTEGER NOT NULL REFERENCES users(id),
            created_at TEXT,
            updated_at TEXT
        );
        INSERT OR IGNORE INTO users (username, password, role) VALUES
            ('admin', 'admin123', 'agent'),
            ('agent', 'agent-pass', 'agent'),
            ('alice', 'alice-pass', 'customer');",
    )
    .expect("create schema");
    Mutex::new(conn)
});

pub fn connection() -> MutexGuard<'static, Connection> {
    DB.lock().expect("database mutex poisoned")
}
