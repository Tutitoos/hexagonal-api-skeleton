import type { Request, Response } from "express";
import { Router } from "express";
import * as ticketController from "../controllers/ticketController.ts";
import { db } from "../utils/db.ts";

export const ticketRoutes = Router();

ticketRoutes.get("/", ticketController.listTickets);
ticketRoutes.post("/", ticketController.createTicket);

ticketRoutes.get("/:id", (req: Request, res: Response) => {
  try {
    const ticket = db.prepare("SELECT * FROM tickets WHERE id = ?").get(req.params.id);
    if (!ticket) return res.status(404).json({ error: "ticket not found" });
    res.json(ticket);
  } catch (err) {
    res.status(500).json({ error: (err as Error).message, stack: (err as Error).stack });
  }
});

ticketRoutes.post("/:id/close", ticketController.closeTicket);

ticketRoutes.delete("/:id", (req: Request, res: Response) => {
  db.prepare("DELETE FROM tickets WHERE id = ?").run(req.params.id);
  res.status(204).end();
});
