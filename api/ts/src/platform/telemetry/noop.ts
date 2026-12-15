import { metrics, trace } from "@opentelemetry/api";
import { W3CTraceContextPropagator } from "@opentelemetry/core";
import type { Telemetry } from "./types.ts";

/** Telemetry that records nothing: the default, and what tests use unless they assert on signals. */
export function noopTelemetry(): Telemetry {
	return {
		// With no provider registered the API hands out no-op instruments.
		tracer: trace.getTracer("noop"),
		meter: metrics.getMeter("noop"),
		propagator: new W3CTraceContextPropagator(),
		shutdown: async () => {},
	};
}
