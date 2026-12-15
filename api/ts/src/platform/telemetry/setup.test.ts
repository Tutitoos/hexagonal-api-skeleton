import { ExportResultCode } from "@opentelemetry/core";
import type { PushMetricExporter, ResourceMetrics } from "@opentelemetry/sdk-metrics";
import type { ReadableSpan, SpanExporter } from "@opentelemetry/sdk-trace";
import { describe, expect, it } from "vitest";
import { setupTelemetry, type TelemetryConfig } from "./setup.ts";

const base: TelemetryConfig = {
	enabled: true,
	exporter: "stdout",
	sampleRatio: 1,
	serviceName: "api-test",
	serviceVersion: "0.0.0",
};

// Unlike the SDK's in-memory exporter these keep what they receive across shutdown.
function sinks() {
	const spans: ReadableSpan[] = [];
	const metrics: ResourceMetrics[] = [];
	const spanExporter: SpanExporter = {
		export: (batch, done) => {
			spans.push(...batch);
			done({ code: ExportResultCode.SUCCESS });
		},
		shutdown: async () => {},
		forceFlush: async () => {},
	};
	const metricExporter: PushMetricExporter = {
		export: (batch, done) => {
			metrics.push(batch);
			done({ code: ExportResultCode.SUCCESS });
		},
		forceFlush: async () => {},
		shutdown: async () => {},
	};
	return { spans, metrics, exporters: { spans: spanExporter, metrics: metricExporter } };
}

describe("setupTelemetry", () => {
	it("returns a no-op that records nothing when disabled", async () => {
		const telemetry = setupTelemetry({ ...base, enabled: false });

		expect(telemetry.tracer.startSpan("request").isRecording()).toBe(false);
		await expect(telemetry.shutdown()).resolves.toBeUndefined();
	});

	it("exports the spans and metrics still buffered when shutdown runs", async () => {
		const sink = sinks();
		const telemetry = setupTelemetry(base, sink.exporters);
		telemetry.tracer.startSpan("buffered").end();
		telemetry.meter.createCounter("requests").add(1);
		expect(sink.spans).toEqual([]);

		await telemetry.shutdown();

		expect(sink.spans.map((s) => s.name)).toEqual(["buffered"]);
		const names = sink.metrics.flatMap((rm) => rm.scopeMetrics.flatMap((sm) => sm.metrics));
		expect(names.map((m) => m.descriptor.name)).toContain("requests");
	});

	it("records no spans when the sample ratio is zero", () => {
		const telemetry = setupTelemetry({ ...base, sampleRatio: 0 }, sinks().exporters);

		expect(telemetry.tracer.startSpan("root").isRecording()).toBe(false);
	});

	it("refuses a sample ratio outside 0..1", () => {
		expect(() => setupTelemetry({ ...base, sampleRatio: 1.5 }, sinks().exporters)).toThrow(/between 0 and 1/);
	});
});
