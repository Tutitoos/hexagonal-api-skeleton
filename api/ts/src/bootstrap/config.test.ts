import { describe, expect, it } from "vitest";
import { DEV_JWT_SECRET, loadConfig, parseDuration } from "./config.ts";

const SECRET = "0123456789abcdef0123456789abcdef";
const production = { APP_DBURL: "postgres://u:p@db:5432/app", APP_JWTSECRET: SECRET };

describe("loadConfig", () => {
	it("keeps every optional adapter off by default", () => {
		const config = loadConfig(production);
		expect(config).toMatchObject({ env: "production", mcpEnabled: false, otelEnabled: false, dbMigrate: false });
	});

	it("enables the switches by environment", () => {
		const config = loadConfig({
			...production,
			APP_MCPENABLED: "true",
			APP_OTELENABLED: "true",
			APP_DBMIGRATE: "true",
		});
		expect(config).toMatchObject({ mcpEnabled: true, otelEnabled: true, dbMigrate: true });
	});

	it("defaults to production, so a forgotten APP_ENV never turns on the playground or a dev secret", () => {
		expect(() => loadConfig({})).toThrow(/APP_JWTSECRET/);
	});

	it.each([
		["a missing secret", { APP_DBURL: production.APP_DBURL }],
		["a short secret", { ...production, APP_JWTSECRET: "short" }],
	])("refuses %s outside local", (_name, env) => {
		expect(() => loadConfig(env)).toThrow(/at least 32 bytes/);
	});

	it("never prints the secret it refuses", () => {
		const attempt = () => loadConfig({ ...production, APP_JWTSECRET: "short-secret-value" });
		expect(attempt).toThrow();
		try {
			attempt();
		} catch (error) {
			expect(String(error)).not.toContain("short-secret-value");
		}
	});

	it("refuses a missing database URL outside local", () => {
		expect(() => loadConfig({ APP_JWTSECRET: SECRET })).toThrow(/APP_DBURL/);
	});

	it("falls back to an insecure dev secret and a local database only when APP_ENV=local", () => {
		const config = loadConfig({ APP_ENV: "local" });
		expect(config.jwt.secret).toBe(DEV_JWT_SECRET);
		expect(config.dbUrl).toContain("localhost");
	});

	it("rejects out-of-range values with a readable message", () => {
		expect(() => loadConfig({ ...production, APP_PORT: "70000" })).toThrow(/APP_PORT/);
		expect(() => loadConfig({ ...production, APP_MCPENABLED: "yes" })).toThrow(/APP_MCPENABLED/);
		expect(() => loadConfig({ ...production, APP_DBTIMEOUT: "soon" })).toThrow(/invalid duration/);
	});
});

describe("parseDuration", () => {
	it.each([
		["500ms", 500],
		["10s", 10_000],
		["2m", 120_000],
		["1h", 3_600_000],
	])("%s", (text, ms) => {
		expect(parseDuration(text)).toBe(ms);
	});
});
