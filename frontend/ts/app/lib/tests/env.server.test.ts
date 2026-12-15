// @vitest-environment node
import { describe, expect, it } from "vitest";
import { loadEnv } from "../env.server";

describe("loadEnv fails closed", () => {
	it("allows insecure defaults only in local", () => {
		expect(loadEnv({}).appEnv).toBe("local");
		expect(loadEnv({ APP_TEST_MODE: "1" }).testMode).toBe(true);
	});

	it("requires a long SESSION_SECRET outside local", () => {
		expect(() => loadEnv({ APP_ENV: "production" })).toThrow(/SESSION_SECRET/);
		expect(() => loadEnv({ APP_ENV: "production", SESSION_SECRET: "short" })).toThrow(/SESSION_SECRET/);
		expect(loadEnv({ APP_ENV: "production", SESSION_SECRET: "x".repeat(32) }).appEnv).toBe("production");
	});

	it("refuses test mode outside local", () => {
		expect(() => loadEnv({ APP_ENV: "production", APP_TEST_MODE: "1", SESSION_SECRET: "x".repeat(32) })).toThrow(
			/APP_TEST_MODE/,
		);
	});
});
