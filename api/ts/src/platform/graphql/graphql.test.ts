import { pino } from "pino";
import { describe, expect, it } from "vitest";
import { CREATE_COURSE } from "../../creating/index.ts";
import { AlreadyExistsError, InvalidArgumentError, NotFoundError } from "../../domain/index.ts";
import {
	AUTHORS_BY_IDS,
	authorsByIdsQuery,
	COURSE_BY_ID,
	COURSES,
	CoursesHandler,
	type CourseReader,
} from "../../finding/index.ts";
import { ForbiddenError, UnauthenticatedError } from "../../kit/auth.ts";
import type { Command } from "../../kit/command.ts";
import type { Context } from "../../kit/context.ts";
import type { Query } from "../../kit/query.ts";
import { REGISTER_AUTHOR } from "../../registering/index.ts";
import { anonymous, AUTHOR_ID, as, COURSE_ID, OTHER_AUTHOR_ID } from "../../testing/index.ts";
import { InMemoryCommandBus, InMemoryQueryBus } from "../bus/inmemory.ts";
import { createGraphqlHandler, type GraphqlDeps, type GraphqlHandler } from "./index.ts";

type Body = {
	data?: Record<string, unknown> | null;
	errors?: { message: string; extensions?: Record<string, unknown> }[];
};
type Call<T> = { ctx: Context; message: T };
type Options = Partial<Pick<GraphqlDeps, "env" | "complexityLimit" | "depthLimit" | "requestTimeoutMs">>;
interface Harness {
	handler: GraphqlHandler;
	logs: Record<string, unknown>[];
	commands: InMemoryCommandBus;
	queries: InMemoryQueryBus;
	commandCalls: Call<Command>[];
	queryCalls: Call<Query<unknown>>[];
}

const course = { id: COURSE_ID, name: "Intro", duration: "10h", authorId: AUTHOR_ID };
const author = { id: AUTHOR_ID, name: "Ada" };
const otherAuthor = { id: OTHER_AUTHOR_ID, name: "Grace" };

const CREATE = "mutation($input: CreateCourseInput!) { createCourse(input: $input) { id } }";
const CREATE_VARIABLES = { input: { id: COURSE_ID, name: "Intro", duration: "10h", authorId: AUTHOR_ID } };
const COURSE_BY_ID_QUERY = "query($id: ID!) { course(id: $id) { id name duration author { id name } } }";

function harness(options: Options = {}): Harness {
	const logs: Record<string, unknown>[] = [];
	const logger = pino({ level: "debug" }, { write: (line: string) => logs.push(JSON.parse(line)) });
	const commands = new InMemoryCommandBus();
	const queries = new InMemoryQueryBus();
	const commandCalls: Call<Command>[] = [];
	const queryCalls: Call<Query<unknown>>[] = [];
	const handler = createGraphqlHandler({
		commandBus: commands,
		queryBus: queries,
		logger,
		env: "test",
		...options,
	});
	return { handler, logs, commands, queries, commandCalls, queryCalls };
}

function onCommand(h: Harness, type: string, run: () => void | Promise<void> = () => {}) {
	h.commands.register(type, {
		handle: async (ctx, command) => {
			h.commandCalls.push({ ctx, message: command });
			await run();
		},
	});
}

function onQuery(h: Harness, type: string, answer: (query: Query<unknown>) => unknown) {
	h.queries.register(type, {
		handle: async (ctx, query) => {
			h.queryCalls.push({ ctx, message: query });
			return answer(query);
		},
	});
}

function seedCourse(h: Harness, courses: unknown[] = [course]) {
	onQuery(h, COURSE_BY_ID, () => course);
	onQuery(h, COURSES, () => ({ items: courses, endCursor: "", hasNextPage: false }));
	onQuery(h, AUTHORS_BY_IDS, () => ({ [AUTHOR_ID]: author, [OTHER_AUTHOR_ID]: otherAuthor }));
}

async function send(handler: GraphqlHandler, body: unknown, ctx: Context = anonymous()) {
	const response = await handler(
		new Request("http://test/graphql", {
			method: "POST",
			headers: { "content-type": "application/json" },
			body: JSON.stringify(body),
		}),
		ctx,
	);
	return { status: response.status, body: (await response.json()) as Body };
}

describe("resolvers", () => {
	it("dispatches the exact create command with the caller's principal", async () => {
		const h = harness();
		onCommand(h, CREATE_COURSE);
		const ctx = as(AUTHOR_ID, "author");

		const { status, body } = await send(h.handler, { query: CREATE, variables: CREATE_VARIABLES }, ctx);

		expect(status).toBe(200);
		expect(body).toEqual({ data: { createCourse: { id: COURSE_ID } } });
		expect(h.commandCalls).toHaveLength(1);
		expect(h.commandCalls[0]?.ctx.principal).toEqual(ctx.principal);
		expect(h.commandCalls[0]?.message).toEqual({
			type: CREATE_COURSE,
			id: COURSE_ID,
			name: "Intro",
			duration: "10h",
			authorId: AUTHOR_ID,
		});
	});

	it("dispatches the exact register-author command", async () => {
		const h = harness();
		onCommand(h, REGISTER_AUTHOR);

		const { body } = await send(
			h.handler,
			{
				query: "mutation($input: RegisterAuthorInput!) { registerAuthor(input: $input) { id } }",
				variables: { input: { id: AUTHOR_ID, name: "Ada" } },
			},
			as("admin", "admin"),
		);

		expect(body).toEqual({ data: { registerAuthor: { id: AUTHOR_ID } } });
		expect(h.commandCalls.map((c) => c.message)).toEqual([{ type: REGISTER_AUTHOR, id: AUTHOR_ID, name: "Ada" }]);
	});

	it("asks for the exact course by id and maps it, author included", async () => {
		const h = harness();
		seedCourse(h);

		const { body } = await send(h.handler, { query: COURSE_BY_ID_QUERY, variables: { id: COURSE_ID } }, as("u"));

		expect(body.data).toEqual({
			course: { id: COURSE_ID, name: "Intro", duration: "10h", author: { id: AUTHOR_ID, name: "Ada" } },
		});
		expect(h.queryCalls.map((c) => c.message)).toEqual([
			{ type: COURSE_BY_ID, id: COURSE_ID },
			{ type: AUTHORS_BY_IDS, ids: [AUTHOR_ID] },
		]);
	});

	it("paginates courses with nodes and pageInfo, first defaulting to 20", async () => {
		const h = harness();
		onQuery(h, COURSES, () => ({ items: [course], endCursor: "c1", hasNextPage: true }));

		const page = await send(h.handler, {
			query: '{ courses(first: 2, after: "c0") { nodes { id } pageInfo { endCursor hasNextPage } } }',
		});
		await send(h.handler, { query: "{ courses { nodes { id } } }" });

		expect(page.body.data).toEqual({
			courses: { nodes: [{ id: COURSE_ID }], pageInfo: { endCursor: "c1", hasNextPage: true } },
		});
		expect(h.queryCalls.map((c) => c.message)).toEqual([
			{ type: COURSES, first: 2, after: "c0" },
			{ type: COURSES, first: 20, after: "" },
		]);
	});

	it("rejects first above 100 in the query handler, before any read", async () => {
		const h = harness();
		let reads = 0;
		const reader: CourseReader = {
			byId: async () => {
				throw new Error("unused");
			},
			page: async () => {
				reads++;
				return [];
			},
		};
		h.queries.register(COURSES, new CoursesHandler(reader));

		const { body } = await send(h.handler, { query: "{ courses(first: 101) { nodes { id } } }" }, as("u"));

		expect(body.errors?.[0]).toMatchObject({
			message: "first must be between 1 and 100",
			extensions: { code: "BAD_USER_INPUT" },
		});
		expect(reads).toBe(0);
	});
});

describe("error presenter", () => {
	it.each([
		["BAD_USER_INPUT", new InvalidArgumentError("course name can not be empty")],
		["NOT_FOUND", new NotFoundError("course not found")],
		["CONFLICT", new AlreadyExistsError("course already exists")],
		["UNAUTHENTICATED", new UnauthenticatedError()],
		["FORBIDDEN", new ForbiddenError()],
	])("maps %s to its code, keeps the message, answers HTTP 200", async (code, error) => {
		const h = harness();
		onCommand(h, CREATE_COURSE, () => {
			throw error;
		});

		const { status, body } = await send(h.handler, { query: CREATE, variables: CREATE_VARIABLES }, as("u"));

		expect(status).toBe(200);
		expect(body.errors?.[0]).toMatchObject({ message: error.message, extensions: { code } });
		expect(h.logs.filter((l) => l.msg === "graphql internal error")).toHaveLength(0);
	});

	it("hides an internal error behind a generic message and logs it exactly once", async () => {
		const h = harness();
		onCommand(h, CREATE_COURSE, () => {
			throw new Error("connect ECONNREFUSED 10.0.0.5:5432 password=hunter2");
		});

		const { status, body } = await send(h.handler, { query: CREATE, variables: CREATE_VARIABLES }, as("u"));

		expect(status).toBe(200);
		expect(body.errors?.[0]).toMatchObject({ message: "internal error", extensions: { code: "INTERNAL" } });
		expect(JSON.stringify(body)).not.toMatch(/hunter2|ECONNREFUSED|stack/);
		expect(h.logs.filter((l) => l.msg === "graphql internal error")).toHaveLength(1);
	});

	it.each([
		["an unknown field", '{ cours(id: "1") { id } }'],
		["a syntax error", "{ course(id: }"],
	])("tags %s as BAD_USER_INPUT before any bus call", async (_label, query) => {
		const h = harness();
		seedCourse(h);

		const { body } = await send(h.handler, { query }, as("u"));

		expect(body.errors?.[0]?.extensions).toMatchObject({ code: "BAD_USER_INPUT" });
		expect(h.queryCalls).toHaveLength(0);
	});

	it.each([
		["test", false],
		["local", true],
	])("shows field suggestions only in the local env (%s)", async (env, suggests) => {
		const h = harness({ env });

		const { body } = await send(h.handler, { query: '{ cours(id: "1") { id } }' }, as("u"));

		expect(body.errors?.[0]?.message.includes("Did you mean")).toBe(suggests);
	});
});

describe("dataloader", () => {
	it("loads the authors of a page of courses with a single authors query", async () => {
		const h = harness();
		const courses = [
			course,
			{ ...course, id: "c2", authorId: OTHER_AUTHOR_ID },
			{ ...course, id: "c3", authorId: AUTHOR_ID },
		];
		onQuery(h, COURSES, () => ({ items: courses, endCursor: "c3", hasNextPage: false }));
		onQuery(h, AUTHORS_BY_IDS, () => ({ [AUTHOR_ID]: author, [OTHER_AUTHOR_ID]: otherAuthor }));

		const { body } = await send(h.handler, { query: "{ courses(first: 3) { nodes { author { name } } } }" }, as("u"));

		expect(body.data).toEqual({
			courses: { nodes: [{ author: { name: "Ada" } }, { author: { name: "Grace" } }, { author: { name: "Ada" } }] },
		});
		const authorQueries = h.queryCalls.filter((c) => c.message.type === AUTHORS_BY_IDS);
		expect(authorQueries.map((c) => c.message)).toEqual([authorsByIdsQuery([AUTHOR_ID, OTHER_AUTHOR_ID])]);
	});
});

describe("limits", () => {
	const aliases = (count: number) =>
		`{ ${Array.from(
			{ length: count },
			(_, i) => `a${i}: course(id: "${COURSE_ID}") { id name duration author { id name } }`,
		).join(" ")} }`;

	it("rejects a query over the complexity limit before any bus call", async () => {
		const h = harness();
		seedCourse(h);

		// 7 fields per alias: 50 aliases execute 350 fields, above the default 300.
		const { body } = await send(h.handler, { query: aliases(50) }, as("u"));

		expect(body.errors?.[0]?.extensions).toMatchObject({ code: "BAD_USER_INPUT" });
		expect(h.queryCalls).toHaveLength(0);
	});

	it("runs a query under the complexity limit", async () => {
		const h = harness();
		seedCourse(h);

		const { body } = await send(h.handler, { query: aliases(42) }, as("u"));

		expect(body.errors).toBeUndefined();
		expect(Object.keys(body.data ?? {})).toHaveLength(42);
	});

	it("rejects a query deeper than the depth limit before any bus call", async () => {
		const h = harness({ depthLimit: 2 });
		seedCourse(h);

		// course -> author -> name is 3 levels deep.
		const { body } = await send(h.handler, { query: '{ course(id: "1") { author { name } } }' }, as("u"));

		expect(body.errors?.[0]?.extensions).toMatchObject({ code: "BAD_USER_INPUT" });
		expect(h.queryCalls).toHaveLength(0);
	});

	it("answers 413 to a body above 1 MiB without reaching a bus", async () => {
		const h = harness();
		seedCourse(h);

		const response = await h.handler(
			new Request("http://test/graphql", {
				method: "POST",
				headers: { "content-type": "application/json" },
				body: JSON.stringify({ query: "{ __typename }", padding: "x".repeat(1024 * 1024 + 1) }),
			}),
			anonymous(),
		);

		expect(response.status).toBe(413);
		expect(h.queryCalls).toHaveLength(0);
	});

	it("answers 504 when the request outlives its timeout", async () => {
		const h = harness({ requestTimeoutMs: 20 });
		onQuery(h, COURSE_BY_ID, () => new Promise(() => {}));

		const { status, body } = await send(
			h.handler,
			{ query: COURSE_BY_ID_QUERY, variables: { id: COURSE_ID } },
			as("u"),
		);

		expect(status).toBe(504);
		expect(body.errors?.[0]).toMatchObject({ message: "internal error", extensions: { code: "INTERNAL" } });
	});
});

describe("introspection", () => {
	const INTROSPECTION = "{ __schema { queryType { name } } }";

	it("is refused outside the local env", async () => {
		const h = harness({ env: "production" });

		const { body } = await send(h.handler, { query: INTROSPECTION }, as("u"));

		expect(body.data).toBeUndefined();
		expect(body.errors?.[0]).toMatchObject({ extensions: { code: "BAD_USER_INPUT" } });
		expect(body.errors?.[0]?.message).toContain("introspection");
	});

	it("is served in the local env", async () => {
		const h = harness({ env: "local" });

		const { body } = await send(h.handler, { query: INTROSPECTION }, as("u"));

		expect(body.data).toEqual({ __schema: { queryType: { name: "Query" } } });
	});
});
