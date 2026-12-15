// End to end through the real composition root: HTTP -> JWT -> GraphQL -> buses -> PostgreSQL -> outbox -> relay.
import { PostgreSqlContainer, type StartedPostgreSqlContainer } from "@testcontainers/postgresql";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { JwtService } from "../platform/auth/jwt.ts";
import { loadConfig } from "./config.ts";
import { run } from "./index.ts";

const SECRET = "0123456789abcdef0123456789abcdef";
const ADMIN = "11111111-1111-4111-8111-111111111111";
const AUTHOR = "22222222-2222-4222-8222-222222222222";
const COURSE = "33333333-3333-4333-8333-333333333333";

describe.skipIf(!!process.env["SHORT"])("api end to end", () => {
	let pg: StartedPostgreSqlContainer;
	const stop = new AbortController();
	let done: Promise<void>;
	let base = "";
	let admin = "";

	beforeAll(async () => {
		pg = await new PostgreSqlContainer("postgres:17-alpine").start();
		const port = 18000 + Math.floor(Math.random() * 1000);
		base = `http://127.0.0.1:${port}`;
		const config = loadConfig({
			APP_ENV: "production",
			APP_HOST: "127.0.0.1",
			APP_PORT: String(port),
			APP_DBURL: pg.getConnectionUri(),
			APP_DBMIGRATE: "true",
			APP_JWTSECRET: SECRET,
			APP_MCPENABLED: "true",
		});
		done = run(config, stop.signal);
		admin = await new JwtService(config.jwt).sign(ADMIN, ["admin"]);
		// The server boots in-process and exposes no ready signal: poll the real socket (fake timers can't open one).
		for (let i = 0; i < 100; i++) {
			if ((await fetch(`${base}/health`).catch(() => undefined))?.ok) return;
			await new Promise((r) => setTimeout(r, 100));
		}
		throw new Error("server did not start");
	}, 120_000);

	afterAll(async () => {
		stop.abort();
		await done;
		await pg.stop();
	});

	const gql = (query: string, token?: string) =>
		fetch(`${base}/graphql`, {
			method: "POST",
			headers: { "content-type": "application/json", ...(token ? { authorization: `Bearer ${token}` } : {}) },
			body: JSON.stringify({ query }),
		}).then(
			(r) => r.json() as Promise<{ data?: Record<string, unknown>; errors?: { extensions: { code: string } }[] }>,
		);

	it("registers an author and creates a course, then reads it back with its author", async () => {
		const reg = await gql(`mutation { registerAuthor(input: {id: "${AUTHOR}", name: "Ada"}) { id } }`, admin);
		expect(reg.errors).toBeUndefined();
		const created = await gql(
			`mutation { createCourse(input: {id: "${COURSE}", name: "Hexagonal", duration: "2h", authorId: "${AUTHOR}"}) { id } }`,
			admin,
		);
		expect(created.errors).toBeUndefined();
		const read = await gql(`{ course(id: "${COURSE}") { id name author { name } } }`, admin);
		expect(read.data).toEqual({ course: { id: COURSE, name: "Hexagonal", author: { name: "Ada" } } });
	});

	it("answers UNAUTHENTICATED without a token and 401 with a bad one", async () => {
		const anon = await gql(`{ courses { nodes { id } } }`);
		expect(anon.errors?.[0]?.extensions.code).toBe("UNAUTHENTICATED");
		const bad = await fetch(`${base}/graphql`, {
			method: "POST",
			headers: { authorization: "Bearer nope" },
			body: "{}",
		});
		expect(bad.status).toBe(401);
	});

	it("is production by default: no introspection, no playground", async () => {
		const intro = await gql(`{ __schema { types { name } } }`, admin);
		expect(intro.errors).toBeDefined();
		expect((await fetch(`${base}/playground`)).status).toBe(404);
	});

	it("serves MCP only because it was enabled, behind the same JWT", async () => {
		const noToken = await fetch(`${base}/mcp`, {
			method: "POST",
			headers: { authorization: "Bearer nope" },
			body: "{}",
		});
		expect(noToken.status).toBe(401);
		expect((await fetch(`${base}/api/courses`)).status).toBe(404);
	});
});
