import type { AuthUser } from "./user.ts";

declare module "express-serve-static-core" {
  interface Request {
    user?: AuthUser;
  }
}
