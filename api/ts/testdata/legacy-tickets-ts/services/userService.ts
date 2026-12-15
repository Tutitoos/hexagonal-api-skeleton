import type { User } from "../models/user.ts";
import { db } from "../utils/db.ts";

export function createUser(input: Partial<User>) {
  const user = { role: "customer", ...input };
  const result = db
    .prepare("INSERT INTO users (username, password, role) VALUES (?, ?, ?)")
    .run(user.username, user.password, user.role);
  return db.prepare("SELECT * FROM users WHERE id = ?").get(result.lastInsertRowid);
}
