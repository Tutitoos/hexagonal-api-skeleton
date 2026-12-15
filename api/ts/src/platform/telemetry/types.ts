import type { Meter, TextMapPropagator, Tracer } from "@opentelemetry/api";

/**
 * What the platform adapters receive: instruments and a propagator, injected by the composition root.
 * Application, domain and kit never see it (the architecture gate forbids OpenTelemetry there).
 */
export interface Telemetry {
	readonly tracer: Tracer;
	readonly meter: Meter;
	readonly propagator: TextMapPropagator;
	/** Flushes and stops the providers. Call it before closing the database pool: gauge callbacks query it. */
	shutdown(): Promise<void>;
}
