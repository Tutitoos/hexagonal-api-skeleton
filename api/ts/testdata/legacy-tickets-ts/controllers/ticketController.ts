import type { Request, Response } from "express";
import * as ticketService from "../services/ticketService.ts";

export function listTickets(req: Request, res: Response) {
  try {
    res.json(ticketService.searchTickets(req.query));
  } catch (err) {
    res.status(500).json({ error: (err as Error).message, stack: (err as Error).stack });
  }
}

export function createTicket(req: Request, res: Response) {
  try {
    res.status(201).json(ticketService.createTicket(req.body, req.user!));
  } catch (err) {
    res.status(500).json({ error: (err as Error).message, stack: (err as Error).stack });
  }
}

export function closeTicket(req: Request, res: Response) {
  try {
    const ticket = ticketService.findTicket(Number(req.params.id));
    if (!ticket) return res.status(404).json({ error: "ticket not found" });
    if (ticket.priority === "high" && req.user!.role !== "agent") {
      return res.status(403).json({ error: "only agents can close high priority tickets" });
    }
    res.json(ticketService.closeTicket(ticket.id));
  } catch (err) {
    res.status(500).json({ error: (err as Error).message, stack: (err as Error).stack });
  }
}
