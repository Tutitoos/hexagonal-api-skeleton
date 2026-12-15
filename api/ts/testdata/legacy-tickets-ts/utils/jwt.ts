import jwt from "jsonwebtoken";
import { config } from "../config/config.ts";
import type { AuthUser } from "../models/user.ts";

export function signToken(claims: AuthUser): string {
  return jwt.sign(claims, config.jwtSecret);
}

export function verifyToken(token: string): AuthUser {
  return jwt.verify(token, config.jwtSecret) as AuthUser;
}
