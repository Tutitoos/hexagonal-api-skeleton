import { z } from "zod";

export const MAX_TITLE_LENGTH = 120;

/** Allowlist: unknown fields (id, authorId, role...) are dropped, never forwarded. */
export const createCourseSchema = z.object({
	title: z.string().trim().min(1, "TITLE_REQUIRED").max(MAX_TITLE_LENGTH, "TITLE_TOO_LONG"),
});

export type CreateCourseInput = z.infer<typeof createCourseSchema>;
