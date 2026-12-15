import { SpanStatusCode } from "@opentelemetry/api";
import { afterEach, describe, expect, it } from "vitest";
import { CourseNotFoundError, InvalidArgumentError } from "../../domain/index.ts";
import { ForbiddenError } from "../../kit/auth.ts";
import { anonymous, rejection } from "../../testing/index.ts";
import { InMemoryCommandBus, InMemoryQueryBus } from "../bus/inmemory.ts";
import { instrumentCommandBus, instrumentQueryBus } from "./bus.ts";
import { newTelemetryRecorder } from "./telemetrytest/index.ts";

const recorder = newTelemetryRecorder();
afterEach(() => recorder.reset());

function commandBus(handle: () => Promise<void>) {
	const inner = new InMemoryCommandBus();
	inner.register("create_course", { handle });
	return instrumentCommandBus(inner, recorder.telemetry);
}

function queryBus(handle: () => Promise<unknown>) {
	const inner = new InMemoryQueryBus();
	inner.register("find_course", { handle });
	return instrumentQueryBus(inner, recorder.telemetry);
}

describe("instrumentCommandBus", () => {
	it("records one span and one duration sample labelled only by type and outcome", async () => {
		await commandBus(async () => {}).dispatch(anonymous(), { type: "create_course" });

		const [span, ...rest] = recorder.spans();
		expect(rest).toEqual([]);
		expect(span?.name).toBe("app.command create_course");
		expect(span?.attributes).toEqual({ "app.command.type": "create_course", "app.outcome": "ok" });
		expect(span?.status.code).toBe(SpanStatusCode.UNSET);

		const points = await recorder.histogram("app.command.duration");
		expect(points.map((p) => p.attributes)).toEqual([{ "app.command.type": "create_course", "app.outcome": "ok" }]);
		expect(points[0]?.count).toBe(1);
	});

	it.each([
		["not_found", new CourseNotFoundError()],
		["bad_user_input", new InvalidArgumentError("bad")],
		["forbidden", new ForbiddenError()],
	])("records a business error as outcome %s without failing the span", async (outcome, error) => {
		const bus = commandBus(async () => {
			throw error;
		});

		expect(await rejection(bus.dispatch(anonymous(), { type: "create_course" }))).toBe(error);

		const [span] = recorder.spans();
		expect(span?.attributes["app.outcome"]).toBe(outcome);
		expect(span?.status.code).toBe(SpanStatusCode.UNSET);
		expect(span?.events).toEqual([]);
		const points = await recorder.histogram("app.command.duration");
		expect(points.map((p) => p.attributes["app.outcome"])).toEqual([outcome]);
	});

	it("marks the span failed and records the exception only for an unknown (internal) error", async () => {
		const boom = new Error("connection refused: password=hunter2");
		const bus = commandBus(async () => {
			throw boom;
		});

		expect(await rejection(bus.dispatch(anonymous(), { type: "create_course" }))).toBe(boom);

		const [span] = recorder.spans();
		expect(span?.attributes["app.outcome"]).toBe("internal");
		expect(span?.status).toEqual({ code: SpanStatusCode.ERROR, message: "internal error" });
		expect(span?.events.map((e) => e.name)).toEqual(["exception"]);
	});

	it("reports a missing handler as internal", async () => {
		const bus = instrumentCommandBus(new InMemoryCommandBus(), recorder.telemetry);

		await rejection(bus.dispatch(anonymous(), { type: "nobody_listens" }));

		expect(recorder.spans()[0]?.attributes["app.outcome"]).toBe("internal");
	});
});

describe("instrumentQueryBus", () => {
	it("records one span and one duration sample and returns the response untouched", async () => {
		const response = { id: "x" };
		const result = await queryBus(async () => response).ask(anonymous(), { type: "find_course" });

		expect(result).toBe(response);
		const [span, ...rest] = recorder.spans();
		expect(rest).toEqual([]);
		expect(span?.name).toBe("app.query find_course");
		expect(span?.attributes).toEqual({ "app.query.type": "find_course", "app.outcome": "ok" });
		const points = await recorder.histogram("app.query.duration");
		expect(points.map((p) => p.attributes)).toEqual([{ "app.query.type": "find_course", "app.outcome": "ok" }]);
	});

	it("records not_found without failing the span, and an unknown error as internal", async () => {
		await rejection(
			queryBus(async () => {
				throw new CourseNotFoundError();
			}).ask(anonymous(), { type: "find_course" }),
		);
		await rejection(
			queryBus(async () => {
				throw new TypeError("oops");
			}).ask(anonymous(), { type: "find_course" }),
		);

		const [first, second] = recorder.spans();
		expect(first?.attributes["app.outcome"]).toBe("not_found");
		expect(first?.status.code).toBe(SpanStatusCode.UNSET);
		expect(second?.attributes["app.outcome"]).toBe("internal");
		expect(second?.status.code).toBe(SpanStatusCode.ERROR);
	});
});
