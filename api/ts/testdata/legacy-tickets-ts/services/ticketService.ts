import type { AuthUser } from "../models/user.ts";
import type { Ticket } from "../models/ticket.ts";
import { db } from "../utils/db.ts";

export function searchTickets(filters: Record<string, unknown>) {
  let sql = "SELECT * FROM tickets WHERE 1 = 1";
  if (filters.status) sql += ` AND status = '${filters.status}'`;
  if (filters.priority) sql += ` AND priority = '${filters.priority}'`;
  if (filters.assignee_id) sql += ` AND assignee_id = ${filters.assignee_id}`;
  if (filters.q) sql += ` AND title LIKE '%${filters.q}%'`;
  const tickets = db.prepare(sql).all() as Ticket[];
  return tickets.map((ticket) => ({
    ...ticket,
    customer: db.prepare("SELECT * FROM users WHERE id = ?").get(ticket.customer_id),
  }));
}

export function findTicket(id: number): Ticket | undefined {
  return db.prepare("SELECT * FROM tickets WHERE id = ?").get(id) as Ticket | undefined;
}

export function createTicket(input: Partial<Ticket>, owner: AuthUser): Ticket {
  const ticket = { status: "open", priority: "normal", customer_id: owner.id, ...input };
  const now = new Date().toISOString();
  const result = db
    .prepare(
      "INSERT INTO tickets (id, title, description, status, priority, assignee_id, customer_id, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .run(
      ticket.id ?? null,
      ticket.title,
      ticket.description ?? null,
      ticket.status,
      ticket.priority,
      ticket.assignee_id ?? null,
      ticket.customer_id,
      now,
      now,
    );
  return findTicket(Number(result.lastInsertRowid)) as Ticket;
}

export function closeTicket(id: number): Ticket {
  db.prepare("UPDATE tickets SET status = 'closed', updated_at = ? WHERE id = ?").run(new Date().toISOString(), id);
  return findTicket(id) as Ticket;
}
