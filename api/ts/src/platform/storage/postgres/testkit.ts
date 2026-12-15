// Helpers for the integration tests of this folder. Production code never imports this file.
import { context } from "@opentelemetry/api";
import { AsyncLocalStorageContextManager } from "@opentelemetry/context-async-hooks";
import { W3CTraceContextPropagator } from "@opentelemetry/core";
import { MeterProvider } from "@opentelemetry/sdk-metrics";
import { InMemorySpanExporter, SimpleSpanProcessor, TracerProvider } from "@opentelemetry/sdk-trace";
import { PostgreSqlContainer } from "@testcontainers/postgresql";
import { Pool } from "pg";
import type { Telemetry } from "../../telemetry/types.ts";
import { migrateUp } from "./migrate.ts";

export interface TestDatabase {
	readonly pool: Pool;
	readonly connectionString: string;
	stop(): Promise<void>;
}

/** Starts one PostgreSQL container with the real migrations applied. Call it once per test file, in `beforeAll`. */
export async function startTestDatabase(): Promise<TestDatabase> {
	const container = await new PostgreSqlContainer("postgres:17-alpine").start();
	const connectionString = container.getConnectionUri();
	const pool = new Pool({ connectionString });
	await migrateUp(pool);
	return {
		pool,
		connectionString,
		stop: async () => {
			await pool.end();
			await container.stop();
		},
	};
}

/** Empties the tables so each test starts from nothing. */
export async function truncateAll(pool: Pool): Promise<void> {
	await pool.query("TRUNCATE outbox, courses, authors");
}

export interface TestTelemetry {
	readonly telemetry: Telemetry;
	readonly spans: InMemorySpanExporter;
}

/**
 * Real SDK providers that keep finished spans in memory. The async-hooks context manager is what makes the
 * active span follow `await`, which the storage adapter relies on.
 */
export function testTelemetry(): TestTelemetry {
	context.setGlobalContextManager(new AsyncLocalStorageContextManager().enable());
	const spans = new InMemorySpanExporter();
	const tracerProvider = new TracerProvider({ spanProcessors: [new SimpleSpanProcessor({ exporter: spans })] });
	const meterProvider = new MeterProvider();
	const telemetry: Telemetry = {
		tracer: tracerProvider.getTracer("test"),
		meter: meterProvider.getMeter("test"),
		propagator: new W3CTraceContextPropagator(),
		shutdown: async () => {
			await tracerProvider.shutdown();
			await meterProvider.shutdown();
		},
	};
	return { telemetry, spans };
}
