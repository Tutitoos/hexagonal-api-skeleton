import { Router } from "express";
import * as userController from "../controllers/userController.ts";

export const userRoutes = Router();

userRoutes.get("/", userController.listUsers);
userRoutes.post("/", userController.createUser);
