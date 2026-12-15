// Shared by the bus and GraphQL instrumentation: one duration histogram shape and one failure rule.
import { type Histogram, type Span, SpanStatusCode } from "@opentelemetry/api";
import type { Telemetry } from "./types.ts";

export const INTERNAL = "internal";

const DURATION_BUCKETS = [0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1, 2.5, 5, 10];

export function durationHistogram(telemetry: Telemetry, name: string, description: string): Histogram {
	return telemetry.meter.createHistogram(name, {
		unit: "s",
		description,
		advice: { explicitBucketBoundaries: DURATION_BUCKETS },
	});
}

/** Only an INTERNAL outcome fails the span: business errors are answers the caller asked for, not faults. */
export function failIfInternal(span: Span, outcome: string, error: unknown): void {
	if (outcome !== INTERNAL) return;
	span.recordException(error instanceof Error ? error : { message: String(error) });
	span.setStatus({ code: SpanStatusCode.ERROR, message: "internal error" });
}
