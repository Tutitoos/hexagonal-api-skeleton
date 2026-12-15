import { Router } from "express";
import { login } from "../controllers/userController.ts";
import { requireAuth } from "../middleware/requireAuth.ts";
import { ticketRoutes } from "./tickets.ts";
import { userRoutes } from "./users.ts";

export const apiRoutes = Router();

apiRoutes.post("/login", login);
apiRoutes.use(requireAuth);
apiRoutes.use("/tickets", ticketRoutes);
apiRoutes.use("/users", userRoutes);
