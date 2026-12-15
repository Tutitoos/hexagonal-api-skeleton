// Test-only: a telemetry whose spans and metrics can be asserted on synchronously. Production never imports it.
import type { Attributes } from "@opentelemetry/api";
import { W3CTraceContextPropagator } from "@opentelemetry/core";
import {
	AggregationTemporality,
	DataPointType,
	InMemoryMetricExporter,
	MeterProvider,
	PeriodicExportingMetricReader,
} from "@opentelemetry/sdk-metrics";
import { InMemorySpanExporter, type ReadableSpan, SimpleSpanProcessor, TracerProvider } from "@opentelemetry/sdk-trace";
import { registerContextManager } from "../setup.ts";
import type { Telemetry } from "../types.ts";

export interface HistogramPoint {
	readonly attributes: Attributes;
	readonly count: number;
	readonly sum: number | undefined;
}

export interface TelemetryRecorder {
	readonly telemetry: Telemetry;
	/** Spans that ended since the last reset, in end order. */
	spans(): ReadableSpan[];
	/** Histogram points recorded for `name` since the last call (drained). */
	histogram(name: string): Promise<HistogramPoint[]>;
	reset(): Promise<void>;
}

export function newTelemetryRecorder(): TelemetryRecorder {
	registerContextManager();
	const spanExporter = new InMemorySpanExporter();
	// Delta temporality: each collection yields only what happened since the previous one, so tests never see
	// counts leaked from an earlier test.
	const metricExporter = new InMemoryMetricExporter(AggregationTemporality.DELTA);
	const tracerProvider = new TracerProvider({
		spanProcessors: [new SimpleSpanProcessor({ exporter: spanExporter })],
	});
	const meterProvider = new MeterProvider({
		readers: [new PeriodicExportingMetricReader({ exporter: metricExporter, exportIntervalMillis: 60_000 })],
	});

	const drain = async () => {
		await meterProvider.forceFlush();
		const collected = metricExporter.getMetrics();
		metricExporter.reset();
		return collected;
	};

	return {
		telemetry: {
			tracer: tracerProvider.getTracer("test"),
			meter: meterProvider.getMeter("test"),
			propagator: new W3CTraceContextPropagator(),
			async shutdown() {
				await tracerProvider.shutdown();
				await meterProvider.shutdown();
			},
		},
		spans: () => spanExporter.getFinishedSpans(),
		async histogram(name) {
			const points = (await drain()).flatMap((rm) =>
				rm.scopeMetrics.flatMap((sm) =>
					sm.metrics.flatMap((metric) => {
						if (metric.descriptor.name !== name || metric.dataPointType !== DataPointType.HISTOGRAM) return [];
						return metric.dataPoints;
					}),
				),
			);
			return points.map((point) => ({
				attributes: point.attributes,
				count: point.value.count,
				sum: point.value.sum,
			}));
		},
		async reset() {
			await drain();
			spanExporter.reset();
		},
	};
}
