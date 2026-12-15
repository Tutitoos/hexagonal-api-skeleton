import { SpanKind, SpanStatusCode } from "@opentelemetry/api";
import { GraphQLError } from "graphql";
import { createSchema, createYoga } from "graphql-yoga";
import { Hono } from "hono";
import { afterEach, describe, expect, it } from "vitest";
import { CourseNotFoundError } from "../../domain/index.ts";
import type { Command } from "../../kit/command.ts";
import { anonymous } from "../../testing/index.ts";
import { InMemoryCommandBus, InMemoryQueryBus } from "../bus/inmemory.ts";
import { codeOf, publicMessage } from "../errcode/index.ts";
import type { Query } from "../../kit/query.ts";
import { instrumentCommandBus, instrumentQueryBus } from "./bus.ts";
import { graphqlTelemetry } from "./graphql.ts";
import { httpTelemetry } from "./http.ts";
import { newTelemetryRecorder } from "./telemetrytest/index.ts";

const recorder = newTelemetryRecorder();
afterEach(() => recorder.reset());

const SECRET = "SECRET-7f3c9a";
const TRACE_ID = "4bf92f3577b34da6a3ce929d0e0e4736";
const PARENT_SPAN_ID = "00f067aa0ba902b7";

interface FindCourse extends Query<{ name: string }> {
	readonly type: "find_course";
	readonly courseId: string;
}
interface CreateCourse extends Command {
	readonly type: "create_course";
	readonly name: string;
}

function buildApp() {
	const telemetry = recorder.telemetry;
	const queries = new InMemoryQueryBus();
	queries.register("find_course", {
		handle: async (_ctx, query) => {
			const { courseId } = query as FindCourse;
			if (courseId === "missing") throw new CourseNotFoundError();
			return { name: "Algebra" };
		},
	});
	const commands = new InMemoryCommandBus();
	commands.register("create_course", {
		handle: async (_ctx, command) => {
			if ((command as CreateCourse).name === "explode") throw new Error("disk on fire");
		},
	});
	const ask = instrumentQueryBus(queries, telemetry);
	const dispatch = instrumentCommandBus(commands, telemetry);

	const yoga = createYoga({
		schema: createSchema({
			typeDefs: /* GraphQL */ `
				type Course {
					name: String!
				}
				type Query {
					course(id: ID!): Course
				}
				type Mutation {
					createCourse(name: String!): Boolean
				}
			`,
			resolvers: {
				Query: {
					course: async (_root, args: { id: string }) => {
						try {
							return await ask.ask(anonymous(), { type: "find_course", courseId: args.id } as FindCourse);
						} catch (error) {
							// The presenter's mapping: a client sees a stable code and a safe message, never a raw error.
							throw new GraphQLError(publicMessage(error), { extensions: { code: codeOf(error) } });
						}
					},
				},
				Mutation: {
					createCourse: async (_root, args: { name: string }) => {
						try {
							await dispatch.dispatch(anonymous(), { type: "create_course", name: args.name } as CreateCourse);
							return true;
						} catch (error) {
							throw new GraphQLError(publicMessage(error), { extensions: { code: codeOf(error) } });
						}
					},
				},
			},
		}),
		plugins: [graphqlTelemetry(telemetry)],
		graphqlEndpoint: "/graphql",
		logging: false,
		maskedErrors: false,
	});

	const app = new Hono();
	app.use("*", httpTelemetry(telemetry));
	app.get("/health", (c) => c.text("ok"));
	app.get("/items/:id", (c) => c.text("item"));
	app.on(["GET", "POST"], "/graphql", (c) => yoga.fetch(c.req.raw));
	return app;
}

const graphql = (query: string, headers: Record<string, string> = {}, variables?: Record<string, unknown>) =>
	new Request("http://localhost/graphql", {
		method: "POST",
		headers: { "content-type": "application/json", ...headers },
		body: JSON.stringify({ query, variables }),
	});

const byName = (name: string) => recorder.spans().find((s) => s.name === name);

describe("one trace per request", () => {
	it("continues the incoming traceparent: HTTP, GraphQL and bus spans share it and nest in order", async () => {
		const response = await buildApp().request(
			graphql('{ course(id: "c-1") { name } }', { traceparent: `00-${TRACE_ID}-${PARENT_SPAN_ID}-01` }),
		);
		expect(response.status).toBe(200);

		const http = recorder.spans().find((s) => s.kind === SpanKind.SERVER);
		const gql = byName("graphql query course");
		const bus = byName("app.query find_course");
		expect([http, gql, bus].map((s) => s?.spanContext().traceId)).toEqual([TRACE_ID, TRACE_ID, TRACE_ID]);
		expect(http?.parentSpanContext?.spanId).toBe(PARENT_SPAN_ID);
		expect(gql?.parentSpanContext?.spanId).toBe(http?.spanContext().spanId);
		expect(bus?.parentSpanContext?.spanId).toBe(gql?.spanContext().spanId);
	});

	it("starts a fresh trace when no traceparent is sent", async () => {
		await buildApp().request(graphql('{ course(id: "c-1") { name } }'));

		const http = recorder.spans().find((s) => s.kind === SpanKind.SERVER);
		expect(http?.parentSpanContext).toBeUndefined();
		expect(byName("app.query find_course")?.spanContext().traceId).toBe(http?.spanContext().traceId);
	});

	it("does not trace the health probe", async () => {
		const response = await buildApp().request("/health");

		expect(response.status).toBe(200);
		expect(recorder.spans()).toEqual([]);
	});

	it("labels the HTTP span with the route pattern, never the raw path", async () => {
		await buildApp().request("/items/42");

		const http = recorder.spans().find((s) => s.kind === SpanKind.SERVER);
		expect(http?.attributes["http.route"]).toBe("/items/:id");
		expect(JSON.stringify(http?.attributes)).not.toContain("42");
	});

	it("reports a business error as the GraphQL outcome without failing any span", async () => {
		const response = await buildApp().request(graphql('{ course(id: "missing") { name } }'));

		expect(response.status).toBe(200);
		expect(byName("graphql query course")?.attributes["app.outcome"]).toBe("not_found");
		expect(byName("graphql query course")?.status.code).toBe(SpanStatusCode.UNSET);
		expect(byName("app.query find_course")?.status.code).toBe(SpanStatusCode.UNSET);
		expect(recorder.spans().find((s) => s.kind === SpanKind.SERVER)?.status.code).not.toBe(SpanStatusCode.ERROR);
	});

	it("fails the GraphQL span for an internal error", async () => {
		await buildApp().request(graphql('mutation { createCourse(name: "explode") }'));

		const gql = byName("graphql mutation createCourse");
		expect(gql?.attributes["app.outcome"]).toBe("internal");
		expect(gql?.status.code).toBe(SpanStatusCode.ERROR);
	});
});

describe("sensitive data", () => {
	it("keeps a secret from the document and variables out of every span attribute and metric label", async () => {
		await buildApp().request(
			graphql(`mutation ClientChosenName { createCourse(name: "${SECRET}") }`, {}, { token: SECRET }),
		);
		await buildApp().request(
			new Request("http://localhost/graphql", {
				method: "POST",
				headers: { "content-type": "application/json" },
				body: JSON.stringify({
					query: "mutation M($name: String!) { createCourse(name: $name) }",
					variables: { name: SECRET },
				}),
			}),
		);

		const spanAttributes = JSON.stringify(recorder.spans().map((s) => s.attributes));
		const durations = await recorder.histogram("graphql.server.operation.duration");
		const commandLabels = JSON.stringify(await recorder.histogram("app.command.duration"));
		expect(spanAttributes).not.toContain(SECRET);
		expect(JSON.stringify(durations)).not.toContain(SECRET);
		expect(commandLabels).not.toContain(SECRET);
	});

	it("never uses the client operation name as a metric label, though the span may carry it", async () => {
		await buildApp().request(graphql('mutation ClientChosenName { createCourse(name: "ok") }'));

		const [point] = await recorder.histogram("graphql.server.operation.duration");
		expect(Object.keys(point?.attributes ?? {}).sort()).toEqual(
			["app.outcome", "graphql.operation.type", "graphql.root_field"].sort(),
		);
		expect(JSON.stringify(point?.attributes)).not.toContain("ClientChosenName");
		expect(byName("graphql mutation createCourse")?.attributes["graphql.operation.name"]).toBe("ClientChosenName");
	});
});
