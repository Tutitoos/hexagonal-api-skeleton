import { context } from "@opentelemetry/api";
import { AsyncLocalStorageContextManager } from "@opentelemetry/context-async-hooks";
import { W3CTraceContextPropagator } from "@opentelemetry/core";
import { OTLPMetricExporter } from "@opentelemetry/exporter-metrics-otlp-http";
import { OTLPTraceExporter } from "@opentelemetry/exporter-trace-otlp-http";
import { resourceFromAttributes } from "@opentelemetry/resources";
import {
	ConsoleMetricExporter,
	MeterProvider,
	PeriodicExportingMetricReader,
	type PushMetricExporter,
} from "@opentelemetry/sdk-metrics";
import {
	BatchSpanProcessor,
	ConsoleSpanExporter,
	ParentBasedSampler,
	type SpanExporter,
	TraceIdRatioBasedSampler,
	TracerProvider,
} from "@opentelemetry/sdk-trace";
import { noopTelemetry } from "./noop.ts";
import type { Telemetry } from "./types.ts";

export interface TelemetryConfig {
	readonly enabled: boolean;
	/** `otlp` reads the standard `OTEL_EXPORTER_OTLP_*` variables; `stdout` prints to the console. */
	readonly exporter: "otlp" | "stdout";
	/** Parent-based head sampling: a root span is kept with this probability. */
	readonly sampleRatio: number;
	readonly serviceName: string;
	readonly serviceVersion: string;
}

/** Where the signals go. Tests inject in-memory exporters; production omits them and uses `exporter`. */
export interface TelemetryExporters {
	readonly spans: SpanExporter;
	readonly metrics: PushMetricExporter;
}

/** Makes the async-local context the global one; the only OpenTelemetry global this package sets. */
export function registerContextManager(): void {
	context.setGlobalContextManager(new AsyncLocalStorageContextManager().enable());
}

export function setupTelemetry(config: TelemetryConfig, exporters?: TelemetryExporters): Telemetry {
	if (!config.enabled) return noopTelemetry();
	if (config.sampleRatio < 0 || config.sampleRatio > 1) {
		throw new RangeError(`sample ratio must be between 0 and 1, got ${config.sampleRatio}`);
	}

	const destinations = exporters ?? exportersFor(config.exporter);
	const resource = resourceFromAttributes({
		"service.name": config.serviceName,
		"service.version": config.serviceVersion,
	});
	const tracerProvider = new TracerProvider({
		resource,
		sampler: new ParentBasedSampler({ root: new TraceIdRatioBasedSampler(config.sampleRatio) }),
		spanProcessors: [new BatchSpanProcessor({ exporter: destinations.spans })],
	});
	const meterProvider = new MeterProvider({
		resource,
		readers: [new PeriodicExportingMetricReader({ exporter: destinations.metrics })],
	});
	registerContextManager();

	return {
		tracer: tracerProvider.getTracer(config.serviceName, config.serviceVersion),
		meter: meterProvider.getMeter(config.serviceName, config.serviceVersion),
		propagator: new W3CTraceContextPropagator(),
		async shutdown() {
			await tracerProvider.shutdown();
			await meterProvider.shutdown();
		},
	};
}

function exportersFor(exporter: TelemetryConfig["exporter"]): TelemetryExporters {
	return exporter === "otlp"
		? { spans: new OTLPTraceExporter(), metrics: new OTLPMetricExporter() }
		: { spans: new ConsoleSpanExporter(), metrics: new ConsoleMetricExporter() };
}
