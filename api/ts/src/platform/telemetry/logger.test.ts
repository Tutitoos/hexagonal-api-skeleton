import { context, trace } from "@opentelemetry/api";
import { describe, expect, it } from "vitest";
import pino from "pino";
import { traceLogMixin } from "./logger.ts";
import { newTelemetryRecorder } from "./telemetrytest/index.ts";

const recorder = newTelemetryRecorder();

function logger() {
	const lines: Record<string, unknown>[] = [];
	const sink = { write: (line: string) => void lines.push(JSON.parse(line)) };
	return { log: pino({ mixin: traceLogMixin }, sink), lines };
}

describe("traceLogMixin", () => {
	it("adds the active span's trace and span ids to a record written inside the span", async () => {
		const { log, lines } = logger();
		const span = recorder.telemetry.tracer.startSpan("request");

		await context.with(trace.setSpan(context.active(), span), async () => log.info("inside"));

		expect(lines[0]).toMatchObject({
			msg: "inside",
			trace_id: span.spanContext().traceId,
			span_id: span.spanContext().spanId,
		});
	});

	it("adds no trace fields outside a span", () => {
		const { log, lines } = logger();

		log.info("outside");

		expect(lines[0]).not.toHaveProperty("trace_id");
		expect(lines[0]).not.toHaveProperty("span_id");
	});
});
