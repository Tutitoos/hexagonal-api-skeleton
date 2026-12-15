import { SignJWT } from "jose";
import { pino } from "pino";
import { describe, expect, it } from "vitest";
import { CREATE_COURSE } from "../../creating/index.ts";
import type { Context } from "../../kit/context.ts";
import { AUTHOR_ID, COURSE_ID } from "../../testing/index.ts";
import { JwtService } from "../auth/jwt.ts";
import { InMemoryCommandBus, InMemoryQueryBus } from "../bus/inmemory.ts";
import { createGraphqlHandler } from "../graphql/index.ts";
import { type App, type AppDeps, createApp, type McpHandler } from "./index.ts";

const SECRET = "test-secret-with-at-least-32-bytes!!";
const ISSUER = "https://issuer.test";
const AUDIENCE = "hexagonal-api";
const jwt = new JwtService({ secret: SECRET, issuer: ISSUER, audience: AUDIENCE });

const CREATE_BODY = {
	query: "mutation($input: CreateCourseInput!) { createCourse(input: $input) { id } }",
	variables: { input: { id: COURSE_ID, name: "Intro", duration: "10h", authorId: AUTHOR_ID } },
};

type Options = Partial<Pick<AppDeps, "env" | "mcp" | "middleware">>;

function harness(options: Options = {}): { app: App; seen: Context[]; logs: Record<string, unknown>[] } {
	const logs: Record<string, unknown>[] = [];
	const logger = pino({ level: "debug" }, { write: (line: string) => logs.push(JSON.parse(line)) });
	const commands = new InMemoryCommandBus();
	const seen: Context[] = [];
	commands.register(CREATE_COURSE, {
		handle: async (ctx) => {
			seen.push(ctx);
		},
	});
	const env = options.env ?? "test";
	const app = createApp({
		logger,
		tokens: jwt,
		graphql: createGraphqlHandler({ commandBus: commands, queryBus: new InMemoryQueryBus(), logger, env }),
		...options,
		env,
	});
	return { app, seen, logs };
}

function createCourse(app: App, headers: Record<string, string> = {}) {
	return app.request("/graphql", {
		method: "POST",
		headers: { "content-type": "application/json", ...headers },
		body: JSON.stringify(CREATE_BODY),
	});
}

async function expiredToken(): Promise<string> {
	const now = Math.floor(Date.now() / 1000);
	return new SignJWT({ roles: ["author"] })
		.setProtectedHeader({ alg: "HS256" })
		.setSubject(AUTHOR_ID)
		.setIssuer(ISSUER)
		.setAudience(AUDIENCE)
		.setIssuedAt(now - 7200)
		.setExpirationTime(now - 3600)
		.sign(new TextEncoder().encode(SECRET));
}

describe("public surface", () => {
	it("answers GET /health with 200 without authentication, even with a bad token", async () => {
		const { app } = harness();

		const response = await app.request("/health", { headers: { Authorization: "Bearer not-a-jwt" } });

		expect(response.status).toBe(200);
		expect(await response.json()).toEqual({ status: "ok" });
	});

	it("answers 404 to unknown routes", async () => {
		const { app } = harness();

		expect((await app.request("/nope")).status).toBe(404);
	});

	it.each([
		["GET", "/courses"],
		["POST", "/courses"],
		["GET", "/courses/1"],
		["PUT", "/courses/1"],
		["DELETE", "/courses/1"],
		["GET", "/api/courses"],
		["GET", "/api/v1/courses"],
		["GET", "/authors"],
		["POST", "/authors"],
		["GET", "/graphql"],
	])("has no REST business route: %s %s", async (method, path) => {
		const { app } = harness();

		expect((await app.request(path, { method })).status).toBe(404);
	});

	it("has no /mcp route without an MCP handler", async () => {
		const { app } = harness();

		expect((await app.request("/mcp")).status).toBe(404);
	});

	it("routes /mcp to the MCP handler with the caller's context", async () => {
		const mcp: McpHandler = async (_request, ctx) => new Response(ctx.principal?.subject ?? "anonymous");
		const { app } = harness({ mcp });
		const token = await jwt.sign(AUTHOR_ID, ["author"]);

		const response = await app.request("/mcp", { headers: { Authorization: `Bearer ${token}` } });

		expect(await response.text()).toBe(AUTHOR_ID);
	});

	it("serves the playground only in the local env", async () => {
		const local = harness({ env: "local" });
		const production = harness({ env: "production" });

		const html = await local.app.request("/playground");

		expect(html.status).toBe(200);
		expect(await html.text()).toMatch(/graphiql/i);
		expect((await production.app.request("/playground")).status).toBe(404);
	});
});

describe("authentication", () => {
	it.each([
		["a token that is not a JWT", "Bearer not-a-jwt"],
		["a non-Bearer scheme", "Basic dXNlcjpwYXNz"],
		["an empty Bearer token", "Bearer "],
	])("answers 401 with WWW-Authenticate to %s, with no body", async (_label, authorization) => {
		const { app, seen } = harness();

		const response = await createCourse(app, { Authorization: authorization });

		expect(response.status).toBe(401);
		expect(response.headers.get("WWW-Authenticate")).toBe('Bearer error="invalid_token"');
		expect(await response.text()).toBe("");
		expect(seen).toHaveLength(0);
	});

	it("answers 401 to an expired token", async () => {
		const { app, seen } = harness();

		const response = await createCourse(app, { Authorization: `Bearer ${await expiredToken()}` });

		expect(response.status).toBe(401);
		expect(response.headers.get("WWW-Authenticate")).toBe('Bearer error="invalid_token"');
		expect(seen).toHaveLength(0);
	});

	it("lets a request without a token reach GraphQL as an anonymous caller", async () => {
		const { app, seen } = harness();

		const response = await createCourse(app);

		expect(response.status).toBe(200);
		expect(seen).toHaveLength(1);
		expect(seen[0]?.principal).toBeUndefined();
	});

	it("puts the verified Principal in the Context the command bus receives", async () => {
		const { app, seen } = harness();
		const token = await jwt.sign(AUTHOR_ID, ["author"]);

		await createCourse(app, { Authorization: `Bearer ${token}` });

		expect(seen[0]?.principal).toEqual({ subject: AUTHOR_ID, roles: ["author"] });
	});
});

describe("recovery and logging", () => {
	it("answers a generic 500 when a middleware fails, and logs the cause", async () => {
		const { app, logs } = harness({
			middleware: [
				async () => {
					throw new Error("database password hunter2");
				},
			],
		});

		const response = await app.request("/health");

		expect(response.status).toBe(500);
		expect(await response.text()).toBe("internal error");
		expect(logs.some((l) => l.msg === "request failed")).toBe(true);
	});

	it("logs one line per request with method, path, status and duration, and no headers", async () => {
		const { app, logs } = harness();

		await app.request("/health", { headers: { "X-Secret": "abc-secret" } });

		const lines = logs.filter((l) => l.msg === "http request");
		expect(lines).toHaveLength(1);
		expect(lines[0]).toMatchObject({ method: "GET", path: "/health", status: 200 });
		expect(lines[0]).toHaveProperty("durationMs");
		expect(JSON.stringify(lines[0])).not.toContain("abc-secret");
	});
});
