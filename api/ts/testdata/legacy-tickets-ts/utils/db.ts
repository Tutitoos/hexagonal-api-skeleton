import { DatabaseSync } from "node:sqlite";
import { config } from "../config/config.ts";

// One connection for the whole process, shared by every route, service and controller.
export const db = new DatabaseSync(config.dbPath);

// Schema is created on every start; there are no migrations.
db.exec(`
  CREATE TABLE IF NOT EXISTS users (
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
`);

db.exec(`
  INSERT OR IGNORE INTO users (username, password, role) VALUES
    ('admin', 'admin123', 'agent'),
    ('agent', 'agent-pass', 'agent'),
    ('alice', 'alice-pass', 'customer');
`);
