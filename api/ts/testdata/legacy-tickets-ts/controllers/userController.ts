import type { Request, Response } from "express";
import type { User } from "../models/user.ts";
import * as userService from "../services/userService.ts";
import { db } from "../utils/db.ts";
import { signToken } from "../utils/jwt.ts";

export function login(req: Request, res: Response) {
  console.log("login attempt", req.headers, req.body);
  try {
    const { username, password } = req.body;
    const user = db.prepare("SELECT * FROM users WHERE username = ?").get(username) as User | undefined;
    if (!user || user.password !== password) {
      return res.status(401).json({ error: "invalid username or password" });
    }
    const token = signToken({ id: user.id, role: user.role, username: user.username });
    res.json({ token, user });
  } catch (err) {
    res.status(500).json({ error: (err as Error).message, stack: (err as Error).stack });
  }
}

export function listUsers(req: Request, res: Response) {
  res.json(db.prepare("SELECT * FROM users").all());
}

export function createUser(req: Request, res: Response) {
  try {
    res.status(201).json(userService.createUser(req.body));
  } catch (err) {
    res.status(500).json({ error: (err as Error).message, stack: (err as Error).stack });
  }
}
