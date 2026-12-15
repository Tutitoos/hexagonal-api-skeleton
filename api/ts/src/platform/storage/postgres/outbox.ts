import {
	context,
	defaultTextMapGetter,
	defaultTextMapSetter,
	ROOT_CONTEXT,
	SpanKind,
	SpanStatusCode,
	trace,
	type Counter,
	type Link,
} from "@opentelemetry/api";
import type { DomainEvent, EventPublisher } from "../../../kit/event.ts";
import { newContext, type Context } from "../../../kit/context.ts";
import type { Transactor } from "../../../kit/transaction.ts";
import type { Telemetry } from "../../telemetry/types.ts";
import { toError } from "./errors.ts";
import type { Db } from "./pool.ts";

export type DecoderMap = Readonly<Record<string, (payload: unknown) => DomainEvent>>;

interface PendingRow {
	readonly id: string;
	readonly event_type: string;
	readonly payload: unknown;
	readonly trace_context: unknown;
}

interface GaugeRow {
	readonly pending: number;
	readonly oldest_age: number;
}

const INSERT_SQL = `INSERT INTO outbox (event_id, event_type, payload, occurred_on, trace_context)
	VALUES ($1, $2, $3, $4, $5)`;
const PENDING_SQL = `SELECT id, event_type, payload, trace_context FROM outbox
	WHERE published_at IS NULL ORDER BY id LIMIT $1 FOR UPDATE SKIP LOCKED`;
const MARK_PUBLISHED_SQL = "UPDATE outbox SET published_at = now() WHERE id = ANY($1::bigint[])";
const GAUGES_SQL = `SELECT count(*)::int AS pending,
	coalesce(extract(epoch FROM now() - min(occurred_on)), 0)::float8 AS oldest_age
	FROM outbox WHERE published_at IS NULL`;

const SAVEPOINT = "outbox_event";
const DEFAULT_BATCH_SIZE = 100;

/**
 * Stores events in the ambient transaction when there is one, so they commit or roll back with the aggregate.
 * Outside a transaction each insert commits on its own.
 * Stores the W3C trace context of the current span so the relay can link its span to the producer's trace.
 * `event.id` is stored as a uuid: the IdGenerator must produce uuids.
 */
export class Outbox implements EventPublisher {
	readonly #db: Db;
	readonly #telemetry: Telemetry;

	constructor(db: Db, telemetry: Telemetry) {
		this.#db = db;
		this.#telemetry = telemetry;
	}

	async publish(ctx: Context, events: readonly DomainEvent[]): Promise<void> {
		if (events.length === 0) return;
		const carrier: Record<string, string> = {};
		this.#telemetry.propagator.inject(context.active(), carrier, defaultTextMapSetter);
		const traceContext = JSON.stringify(carrier);
		for (const event of events) {
			await this.#db.query(ctx, "outbox.insert", INSERT_SQL, [
				event.id,
				event.type,
				JSON.stringify(event),
				event.occurredOn,
				traceContext,
			]);
		}
	}
}

export interface RelayOptions {
	readonly db: Db;
	readonly transactor: Transactor;
	/** The event bus: the relay publishes to it, its subscribers do the work. */
	readonly publisher: EventPublisher;
	/** One decoder per event type: rebuilds the domain event from its stored JSON. */
	readonly decoders: DecoderMap;
	readonly telemetry: Telemetry;
	readonly intervalMs: number;
	readonly batchSize?: number;
	readonly onError: (error: Error) => void;
}

/**
 * Drains the outbox into the publisher. Delivery is at-least-once: a publisher failure leaves its row pending.
 * Each event is published inside a savepoint, so a failed subscriber's own writes roll back while the events
 * published before it in the batch commit.
 * Polling creates no spans: each delivered event gets its own span, linked (not parented) to the producer's trace.
 * shortcut: a poison event blocks the queue behind it, add an attempts column and a dead-letter table when it happens.
 */
export class Relay {
	readonly #db: Db;
	readonly #transactor: Transactor;
	readonly #publisher: EventPublisher;
	readonly #decoders: DecoderMap;
	readonly #telemetry: Telemetry;
	readonly #intervalMs: number;
	readonly #batchSize: number;
	readonly #onError: (error: Error) => void;
	readonly #published: Counter;
	readonly #failed: Counter;

	constructor(options: RelayOptions) {
		this.#db = options.db;
		this.#transactor = options.transactor;
		this.#publisher = options.publisher;
		this.#decoders = options.decoders;
		this.#telemetry = options.telemetry;
		this.#intervalMs = options.intervalMs;
		this.#batchSize = options.batchSize ?? DEFAULT_BATCH_SIZE;
		this.#onError = options.onError;
		this.#published = options.telemetry.meter.createCounter("outbox.events.published", {
			description: "Outbox events delivered to the publisher.",
		});
		this.#failed = options.telemetry.meter.createCounter("outbox.events.failed", {
			description: "Outbox events whose delivery failed; they stay pending and are retried.",
		});
	}

	/** Publishes one batch and returns how many events it delivered. Throws after committing progress when a delivery fails. */
	async drain(ctx: Context): Promise<number> {
		// Filled inside the transaction; committed progress is kept, the failure is rethrown after the commit.
		const outcome: { failure?: Error } = {};
		const delivered = await this.#transactor.do(ctx, async (tx) => {
			const { rows } = await this.#db.query<PendingRow>(tx, "outbox.pending", PENDING_SQL, [this.#batchSize]);
			const done: string[] = [];
			for (const row of rows) {
				try {
					await this.#deliver(tx, row);
				} catch (error) {
					outcome.failure = toError(error);
					break;
				}
				done.push(row.id);
			}
			if (done.length > 0) {
				await this.#db.query(tx, "outbox.mark_published", MARK_PUBLISHED_SQL, [done]);
			}
			return done.length;
		});
		if (outcome.failure) throw outcome.failure;
		return delivered;
	}

	/** Drains until the outbox is empty, then sleeps `intervalMs`. Returns when `signal` aborts. */
	async run(signal: AbortSignal): Promise<void> {
		const ctx = newContext(undefined, signal);
		while (!signal.aborted) {
			try {
				let delivered: number;
				do {
					delivered = await this.drain(ctx);
				} while (delivered === this.#batchSize && !signal.aborted);
			} catch (error) {
				if (!signal.aborted) this.#onError(toError(error));
			}
			await sleep(this.#intervalMs, signal);
		}
	}

	async #deliver(ctx: Context, row: PendingRow): Promise<void> {
		const producer = trace.getSpanContext(
			this.#telemetry.propagator.extract(ROOT_CONTEXT, row.trace_context, defaultTextMapGetter),
		);
		const links: Link[] = producer && trace.isSpanContextValid(producer) ? [{ context: producer }] : [];
		const span = this.#telemetry.tracer.startSpan(
			`outbox publish ${row.event_type}`,
			{ kind: SpanKind.PRODUCER, links, attributes: { "event.type": row.event_type } },
			ROOT_CONTEXT,
		);
		const attributes = { "event.type": row.event_type };
		try {
			await this.#db.query(ctx, "outbox.savepoint", `SAVEPOINT ${SAVEPOINT}`);
			try {
				const event = this.#decode(row);
				await context.with(trace.setSpan(ROOT_CONTEXT, span), () => this.#publisher.publish(ctx, [event]));
			} catch (error) {
				await this.#db.query(ctx, "outbox.rollback_to", `ROLLBACK TO SAVEPOINT ${SAVEPOINT}`);
				throw error;
			}
			await this.#db.query(ctx, "outbox.release", `RELEASE SAVEPOINT ${SAVEPOINT}`);
			this.#published.add(1, attributes);
		} catch (error) {
			span.recordException(toError(error));
			span.setStatus({ code: SpanStatusCode.ERROR, message: "delivery failed" });
			this.#failed.add(1, attributes);
			throw error;
		} finally {
			span.end();
		}
	}

	#decode(row: PendingRow): DomainEvent {
		const decode = Object.hasOwn(this.#decoders, row.event_type) ? this.#decoders[row.event_type] : undefined;
		if (!decode) throw new Error(`no decoder for event type ${row.event_type}`);
		return decode(reviveOccurredOn(row.payload));
	}
}

/** JSON keeps dates as strings; decoders receive a real Date. */
function reviveOccurredOn(payload: unknown): unknown {
	if (typeof payload === "object" && payload !== null && "occurredOn" in payload) {
		const { occurredOn } = payload;
		if (typeof occurredOn === "string") return { ...payload, occurredOn: new Date(occurredOn) };
	}
	return payload;
}

// The executor form: tsconfig's lib (ES2023) predates Promise.withResolvers.
function sleep(ms: number, signal: AbortSignal): Promise<void> {
	return new Promise((resolve) => {
		const timer = setTimeout(done, ms);
		function done(): void {
			clearTimeout(timer);
			signal.removeEventListener("abort", done);
			resolve();
		}
		signal.addEventListener("abort", done, { once: true });
	});
}

/**
 * Gauges read from the database: `outbox.pending` and `outbox.oldest.age` (alert when the age keeps growing).
 * shortcut: OpenTelemetry observable callbacks are synchronous, so the gauges report the result of the previous
 * query and lag one collection interval; upgrade to a periodic refresh if that lag matters.
 */
export function registerOutboxMetrics(db: Db, telemetry: Telemetry, onError: (error: Error) => void): void {
	const pending = telemetry.meter.createObservableGauge("outbox.pending", {
		description: "Events waiting in the outbox.",
	});
	const oldest = telemetry.meter.createObservableGauge("outbox.oldest.age", {
		unit: "s",
		description: "Age of the oldest event waiting in the outbox.",
	});
	let snapshot = { pending: 0, oldest: 0 };
	telemetry.meter.addBatchObservableCallback(
		(result) => {
			result.observe(pending, snapshot.pending);
			result.observe(oldest, snapshot.oldest);
			void refresh();
		},
		[pending, oldest],
	);

	async function refresh(): Promise<void> {
		try {
			const ctx = newContext(undefined, AbortSignal.timeout(2000));
			const { rows } = await db.query<GaugeRow>(ctx, "outbox.gauges", GAUGES_SQL);
			const row = rows[0];
			if (row) snapshot = { pending: row.pending, oldest: row.oldest_age };
		} catch (error) {
			onError(toError(error));
		}
	}
}
