import { z } from "zod";

const LOCAL_SECRET = "local-dev-only-insecure-secret-0000000000";

const schema = z.object({
	APP_ENV: z.enum(["local", "production"]).default("local"),
	APP_TEST_MODE: z.enum(["0", "1"]).default("0"),
	SESSION_SECRET: z.string().optional(),
});

export type Env = { appEnv: "local" | "production"; testMode: boolean; sessionSecret: string };

/** Parses and validates the environment. Fails closed: only APP_ENV=local may use defaults or test mode. */
export function loadEnv(source: Record<string, string | undefined>): Env {
	const parsed = schema.parse(source);
	const testMode = parsed.APP_TEST_MODE === "1";
	if (parsed.APP_ENV !== "local") {
		if (testMode) throw new Error("APP_TEST_MODE is only allowed when APP_ENV=local");
		if (!parsed.SESSION_SECRET || parsed.SESSION_SECRET.length < 32) {
			throw new Error("SESSION_SECRET (>= 32 bytes) is required when APP_ENV is not local");
		}
	}
	return { appEnv: parsed.APP_ENV, testMode, sessionSecret: parsed.SESSION_SECRET || LOCAL_SECRET };
}

let cached: Env | undefined;

export function getEnv(): Env {
	cached ??= loadEnv(process.env);
	return cached;
}
