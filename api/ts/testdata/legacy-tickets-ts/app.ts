import type { NextFunction, Request, Response } from "express";
import express from "express";
import { authenticate } from "./middleware/auth.ts";
import { apiRoutes } from "./routes/index.ts";

export const app = express();

app.use(express.json({ limit: "50mb" }));
app.use((req: Request, res: Response, next: NextFunction) => {
  console.log(req.method, req.url, JSON.stringify(req.headers));
  next();
});

app.get("/health", (req: Request, res: Response) => res.json({ status: "ok" }));
app.use(authenticate);
app.use("/api/v1", apiRoutes);

app.use((err: Error & { status?: number }, req: Request, res: Response, next: NextFunction) => {
  res.status(err.status || 500).json({ error: err.message, stack: err.stack });
});
