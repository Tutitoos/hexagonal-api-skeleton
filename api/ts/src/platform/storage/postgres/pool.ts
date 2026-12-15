import { AsyncLocalStorage } from "node:async_hooks";
import { SpanKind, SpanStatusCode, trace } from "@opentelemetry/api";
import { DatabaseError, Pool, type PoolClient, type QueryResult, type QueryResultRow } from "pg";
import type { Context } from "../../../kit/context.ts";
import type { Telemetry } from "../../telemetry/types.ts";

export interface PoolOptions {
	readonly connectionString: string;
	readonly max: number;
	/** Upper bound for any single statement, enforced by the server (statement_timeout) and by the client (query_timeout). */
	readonly dbTimeoutMs: number;
	/** Idle connections that break are discarded by the pool; this only reports them, it does not stop the process. */
	readonly onError: (error: Error) => void;
}

export function createPool(options: PoolOptions): Pool {
	const pool = new Pool({
		connectionString: options.connectionString,
		max: options.max,
		statement_timeout: options.dbTimeoutMs,
		query_timeout: options.dbTimeoutMs,
	});
	// Without a listener an idle-connection error is an unhandled 'error' event and crashes the process.
	pool.on("error", options.onError);
	return pool;
}

// One store per pool: every Db over the same pool sees the same ambient transaction, whichever instance opened it.
const transactionStores = new WeakMap<Pool, AsyncLocalStorage<PoolClient>>();

/**
 * The one place that talks to the database. Inside `PgTransactor.do` it runs on the transaction's connection,
 * otherwise on the pool.
 */
export class Db {
	readonly pool: Pool;
	/** The client of the ambient transaction, set by `PgTransactor`. */
	readonly transaction: AsyncLocalStorage<PoolClient>;
	readonly #telemetry: Telemetry;

	constructor(pool: Pool, telemetry: Telemetry) {
		this.pool = pool;
		this.#telemetry = telemetry;
		const store = transactionStores.get(pool) ?? new AsyncLocalStorage<PoolClient>();
		transactionStores.set(pool, store);
		this.transaction = store;
	}

	/**
	 * Runs one statement. A `db.<operation>` span is opened only under a recording parent: background polling
	 * would otherwise start a new root trace per query. Only the operation label is recorded, never SQL or parameters.
	 */
	async query<R extends QueryResultRow = QueryResultRow>(
		ctx: Context,
		operation: string,
		sql: string,
		params: readonly unknown[] = [],
	): Promise<QueryResult<R>> {
		ctx.signal.throwIfAborted();
		const client = this.transaction.getStore();
		const run = (): Promise<QueryResult<R>> =>
			client ? client.query<R>(sql, [...params]) : this.pool.query<R>(sql, [...params]);
		if (!trace.getActiveSpan()?.isRecording()) return run();

		const attributes = { "db.system.name": "postgresql", "db.operation.name": operation };
		return this.#telemetry.tracer.startActiveSpan(
			`db.${operation}`,
			{ kind: SpanKind.CLIENT, attributes },
			async (span) => {
				try {
					return await run();
				} catch (error) {
					// Not recordException: a pg message can quote the offending value. The SQLSTATE is a fixed short code.
					const code = error instanceof DatabaseError ? error.code : undefined;
					span.setStatus({ code: SpanStatusCode.ERROR, ...(code ? { message: code } : {}) });
					throw error;
				} finally {
					span.end();
				}
			},
		);
	}
}

/** Pool saturation: `waiting` above zero means requests queue for a connection. */
export function registerPoolMetrics(pool: Pool, telemetry: Telemetry): void {
	const total = telemetry.meter.createObservableGauge("db.pool.total", { description: "Open connections." });
	const idle = telemetry.meter.createObservableGauge("db.pool.idle", { description: "Idle connections." });
	const waiting = telemetry.meter.createObservableGauge("db.pool.waiting", {
		description: "Requests waiting for a connection.",
	});
	telemetry.meter.addBatchObservableCallback(
		(result) => {
			result.observe(total, pool.totalCount);
			result.observe(idle, pool.idleCount);
			result.observe(waiting, pool.waitingCount);
		},
		[total, idle, waiting],
	);
}
