import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";
import { describe, expect, it } from "vitest";
import { AlreadyExistsError, InvalidArgumentError, NotFoundError } from "../../domain/index.ts";
import { ForbiddenError, UnauthenticatedError } from "../../kit/auth.ts";
import type { Command, CommandBus } from "../../kit/command.ts";
import { newContext, type Context } from "../../kit/context.ts";
import type { Query, QueryBus } from "../../kit/query.ts";
import { ADMIN_ID, AUTHOR_ID, COURSE_ID, as } from "../../testing/index.ts";
import { createMcpHandler, type McpLogger } from "./handler.ts";

class FakeCommandBus implements CommandBus {
	readonly calls: { ctx: Context; command: Command }[] = [];
	failWith: unknown;

	async dispatch(ctx: Context, command: Command): Promise<void> {
		this.calls.push({ ctx, command });
		if (this.failWith !== undefined) throw this.failWith;
	}
}

class FakeQueryBus implements QueryBus {
	readonly calls: { ctx: Context; query: Query<unknown> }[] = [];
	answer: unknown;
	failWith: unknown;

	async ask<R>(ctx: Context, query: Query<R>): Promise<R> {
		this.calls.push({ ctx, query });
		if (this.failWith !== undefined) throw this.failWith;
		return this.answer as R;
	}
}

class FakeLogger implements McpLogger {
	readonly entries: { obj: object; message: string }[] = [];

	error(obj: object, message: string): void {
		this.entries.push({ obj, message });
	}
}

const COURSE = { id: COURSE_ID, name: "Rust", duration: "10 hours", authorId: AUTHOR_ID };

function setup(ctx: Context = as(ADMIN_ID, "admin")) {
	const commands = new FakeCommandBus();
	const queries = new FakeQueryBus();
	const logger = new FakeLogger();
	const handler = createMcpHandler({ commandBus: commands, queryBus: queries, logger });
	const transport = new StreamableHTTPClientTransport(new URL("http://mcp.test/mcp"), {
		fetch: (input, init) => handler(new Request(input, init), ctx),
	});
	const client = new Client({ name: "test", version: "1.0.0" });
	return { client, transport, commands, queries, logger, handler };
}

async function connected(ctx?: Context) {
	const harness = setup(ctx);
	await harness.client.connect(harness.transport);
	return harness;
}

function textOf(content: unknown): string {
	const [first] = Array.isArray(content) ? content : [];
	return typeof first === "object" && first !== null && "text" in first && typeof first.text === "string"
		? first.text
		: "";
}

describe("MCP tools/list", () => {
	it("exposes exactly the four tools with their input schemas", async () => {
		const { client } = await connected();

		const { tools } = await client.listTools();

		expect(tools.map((t) => t.name).sort()).toEqual(["create_course", "get_course", "list_courses", "register_author"]);
		const byName = Object.fromEntries(tools.map((t) => [t.name, t]));
		expect(Object.keys(byName.create_course?.inputSchema.properties ?? {}).sort()).toEqual([
			"author_id",
			"duration",
			"id",
			"name",
		]);
		expect(byName.get_course?.inputSchema.required).toEqual(["id"]);
	});

	it("marks only the read tools as read-only", async () => {
		const { client } = await connected();

		const { tools } = await client.listTools();
		const readOnly = tools.filter((t) => t.annotations?.readOnlyHint === true).map((t) => t.name);

		expect(readOnly.sort()).toEqual(["get_course", "list_courses"]);
	});
});

describe("MCP tool dispatch", () => {
	it("sends register_author as a command with the caller's principal", async () => {
		const ctx = as(ADMIN_ID, "admin");
		const { client, commands } = await connected(ctx);

		const result = await client.callTool({
			name: "register_author",
			arguments: { id: AUTHOR_ID, name: "Ada" },
		});

		expect(result.isError).toBeFalsy();
		expect(commands.calls).toEqual([
			{ ctx, command: { type: "command.registering.author", id: AUTHOR_ID, name: "Ada" } },
		]);
	});

	it("maps create_course arguments onto the creating command", async () => {
		const { client, commands } = await connected();

		await client.callTool({
			name: "create_course",
			arguments: { id: COURSE_ID, name: "Rust", duration: "10 hours", author_id: AUTHOR_ID },
		});

		expect(commands.calls[0]?.command).toEqual({
			type: "command.creating.course",
			id: COURSE_ID,
			name: "Rust",
			duration: "10 hours",
			authorId: AUTHOR_ID,
		});
	});

	it("returns the course read model from get_course as structured content", async () => {
		const { client, queries } = await connected();
		queries.answer = COURSE;

		const result = await client.callTool({ name: "get_course", arguments: { id: COURSE_ID } });

		expect(queries.calls[0]?.query).toEqual({ type: "query.finding.course_by_id", id: COURSE_ID });
		expect(result.structuredContent).toEqual({
			id: COURSE_ID,
			name: "Rust",
			duration: "10 hours",
			author_id: AUTHOR_ID,
		});
	});

	it("defaults list_courses to a page of 20 and forwards the cursor", async () => {
		const { client, queries } = await connected();
		queries.answer = { items: [COURSE], endCursor: COURSE_ID, hasNextPage: true };

		const first = await client.callTool({ name: "list_courses", arguments: {} });
		await client.callTool({ name: "list_courses", arguments: { first: 5, after: COURSE_ID } });

		expect(queries.calls[0]?.query).toEqual({ type: "query.finding.courses", first: 20, after: "" });
		expect(queries.calls[1]?.query).toEqual({ type: "query.finding.courses", first: 5, after: COURSE_ID });
		expect(first.structuredContent).toEqual({
			courses: [{ id: COURSE_ID, name: "Rust", duration: "10 hours", author_id: AUTHOR_ID }],
			end_cursor: COURSE_ID,
			has_next_page: true,
		});
	});

	it("passes the caller's principal to the query bus", async () => {
		const ctx = as(AUTHOR_ID, "author");
		const { client, queries } = await connected(ctx);
		queries.answer = COURSE;

		await client.callTool({ name: "get_course", arguments: { id: COURSE_ID } });

		expect(queries.calls[0]?.ctx.principal).toEqual({ subject: AUTHOR_ID, roles: ["author"] });
	});
});

describe("MCP business errors", () => {
	it.each([
		["NOT_FOUND", () => new NotFoundError("course not found")],
		["FORBIDDEN", () => new ForbiddenError()],
		["UNAUTHENTICATED", () => new UnauthenticatedError()],
		["BAD_USER_INPUT", () => new InvalidArgumentError("name is empty")],
		["CONFLICT", () => new AlreadyExistsError("author already exists")],
	])("returns %s from a command as a tool error, not a protocol error", async (code, make) => {
		const { client, commands } = await connected();
		const error = make();
		commands.failWith = error;

		const result = await client.callTool({
			name: "register_author",
			arguments: { id: AUTHOR_ID, name: "Ada" },
		});

		expect(result.isError).toBe(true);
		expect(textOf(result.content)).toBe(`${code}: ${error.message}`);
	});

	it("returns NOT_FOUND from a query as a tool error", async () => {
		const { client, queries } = await connected();
		queries.failWith = new NotFoundError("course not found");

		const result = await client.callTool({ name: "get_course", arguments: { id: COURSE_ID } });

		expect(result.isError).toBe(true);
		expect(textOf(result.content)).toBe("NOT_FOUND: course not found");
	});

	it("hides internal error details and logs the cause once", async () => {
		const { client, commands, logger } = await connected();
		const cause = new Error("connection to db-7 refused");
		commands.failWith = cause;

		const result = await client.callTool({
			name: "create_course",
			arguments: { id: COURSE_ID, name: "Rust", duration: "10 hours", author_id: AUTHOR_ID },
		});

		expect(result.isError).toBe(true);
		expect(textOf(result.content)).toBe("INTERNAL: internal error");
		expect(logger.entries).toEqual([{ obj: { err: cause }, message: "mcp tool failed" }]);
	});

	it("does not log business errors", async () => {
		const { client, queries, logger } = await connected();
		queries.failWith = new NotFoundError("course not found");

		await client.callTool({ name: "get_course", arguments: { id: COURSE_ID } });

		expect(logger.entries).toEqual([]);
	});
});

describe("MCP malformed input", () => {
	it.each([
		["a wrong type", "create_course", { id: COURSE_ID, name: 42, duration: "10 hours", author_id: AUTHOR_ID }],
		["a missing required field", "get_course", {}],
		["a non-numeric page size", "list_courses", { first: "twenty" }],
	])("fails %s before any command or query runs", async (_label, name, args) => {
		const { client, commands, queries } = await connected();

		const result = await client.callTool({ name, arguments: args });

		expect(result.isError).toBe(true);
		expect(textOf(result.content)).toContain("Input validation error");
		expect(commands.calls).toEqual([]);
		expect(queries.calls).toEqual([]);
	});
});

describe("MCP statelessness", () => {
	it("answers each POST independently: no session id, the second caller's principal only", async () => {
		const commands = new FakeCommandBus();
		const queries = new FakeQueryBus();
		const handler = createMcpHandler({ commandBus: commands, queryBus: queries, logger: new FakeLogger() });
		const post = (body: object) =>
			new Request("http://mcp.test/mcp", {
				method: "POST",
				headers: { "content-type": "application/json", accept: "application/json, text/event-stream" },
				body: JSON.stringify(body),
			});
		const call = (id: number, name: string, args: object) => ({
			jsonrpc: "2.0",
			id,
			method: "tools/call",
			params: { name, arguments: args },
		});
		const args = { id: AUTHOR_ID, name: "Ada" };

		const first = await handler(post(call(1, "register_author", args)), as(ADMIN_ID, "admin"));
		const second = await handler(post(call(2, "register_author", args)), newContext());

		expect(first.headers.get("mcp-session-id")).toBeNull();
		expect(second.headers.get("mcp-session-id")).toBeNull();
		expect(commands.calls.map((c) => c.ctx.principal)).toEqual([{ subject: ADMIN_ID, roles: ["admin"] }, undefined]);
	});
});
