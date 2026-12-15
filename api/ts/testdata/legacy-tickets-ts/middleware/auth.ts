import type { NextFunction, Request, Response } from "express";
import { verifyToken } from "../utils/jwt.ts";

export function authenticate(req: Request, res: Response, next: NextFunction) {
  const header = req.headers.authorization;
  if (!header) return next();
  try {
    const claims = verifyToken(header.replace("Bearer ", ""));
    req.user = { id: claims.id, role: claims.role, username: claims.username };
  } catch {
    return res.status(401).json({ error: "invalid token" });
  }
  next();
}
