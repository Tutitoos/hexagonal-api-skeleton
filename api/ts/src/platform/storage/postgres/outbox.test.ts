import { randomUUID } from "node:crypto";
import { afterAll, beforeAll, beforeEach, describe, expect, it } from "vitest";
import { z } from "zod";
import { Author, COURSE_CREATED, Course } from "../../../domain/index.ts";
import type { DomainEvent, EventPublisher } from "../../../kit/event.ts";
import { newContext, type Context } from "../../../kit/context.ts";
import { AUTHOR_ID } from "../../../testing/index.ts";
import { Db } from "./pool.ts";
import { Outbox, Relay } from "./outbox.ts";
import { PgAuthorRepository, PgCourseRepository } from "./repository.ts";
import { startTestDatabase, testTelemetry, truncateAll, type TestDatabase, type TestTelemetry } from "./testkit.ts";
import { PgTransactor } from "./tx.ts";

const SKIP = !!process.env.SHORT;

// The composition root owns the decoders; the tests use a schema so a bad stored payload fails loudly.
const courseCreated = z.object({
	type: z.literal(COURSE_CREATED),
	id: z.string(),
	occurredOn: z.date(),
	aggregateId: z.string(),
	courseId: z.string(),
	name: z.string(),
	authorId: z.string(),
});
const decoders = { [COURSE_CREATED]: (payload: unknown) => courseCreated.parse(payload) };

const newCourse = (): Course =>
	Course.create(randomUUID(), "Course", "10h", AUTHOR_ID, { eventId: randomUUID(), occurredOn: new Date() });

const newEvents = (count: number): DomainEvent[] =>
	Array.from({ length: count }, () => newCourse().pullEvents()).flat();

const tick = (): Promise<void> => new Promise((resolve) => setImmediate(resolve));

/** Records each delivered event id; `failOn` decides which deliveries fail. */
function recordingPublisher(failOn: (event: DomainEvent) => boolean = () => false): {
	publisher: EventPublisher;
	received: string[];
} {
	const received: string[] = [];
	const publisher: EventPublisher = {
		publish: async (_ctx, events) => {
			for (const event of events) {
				if (failOn(event)) throw new Error("subscriber unavailable");
				received.push(event.id);
				await tick();
			}
		},
	};
	return { publisher, received };
}

describe.skipIf(SKIP)("Outbox and Relay", () => {
	let db: TestDatabase;
	let t: TestTelemetry;
	let ctx: Context;
	let database: Db;
	let transactor: PgTransactor;
	let outbox: Outbox;

	const count = async (table: "courses" | "outbox" | "authors"): Promise<number> =>
		Number((await db.pool.query<{ n: string }>(`SELECT count(*) AS n FROM ${table}`)).rows[0]?.n);

	const relayWith = (publisher: EventPublisher, batchSize?: number): Relay =>
		new Relay({
			db: database,
			transactor,
			publisher,
			decoders,
			telemetry: t.telemetry,
			intervalMs: 10,
			...(batchSize === undefined ? {} : { batchSize }),
			onError: () => {},
		});

	beforeAll(async () => {
		db = await startTestDatabase();
	}, 120_000);

	afterAll(async () => {
		await db.stop();
	});

	beforeEach(async () => {
		await truncateAll(db.pool);
		t = testTelemetry();
		ctx = newContext();
		database = new Db(db.pool, t.telemetry);
		transactor = new PgTransactor(database);
		outbox = new Outbox(database, t.telemetry);
		await new PgAuthorRepository(database).save(ctx, Author.create(AUTHOR_ID, "Ada"));
	});

	describe("Outbox", () => {
		it("stores the events in the same transaction as the aggregate, so both commit together", async () => {
			const course = newCourse();

			await transactor.do(ctx, async (tx) => {
				await new PgCourseRepository(database).save(tx, course);
				await outbox.publish(tx, course.pullEvents());
			});

			expect(await count("courses")).toBe(1);
			expect(await count("outbox")).toBe(1);
		});

		it("rolls the events back with the aggregate when the work throws after the save", async () => {
			const course = newCourse();

			await expect(
				transactor.do(ctx, async (tx) => {
					await new PgCourseRepository(database).save(tx, course);
					await outbox.publish(tx, course.pullEvents());
					throw new Error("the request failed after the save");
				}),
			).rejects.toThrow("the request failed after the save");

			expect(await count("courses")).toBe(0);
			expect(await count("outbox")).toBe(0);
		});
	});

	describe("Relay", () => {
		it("delivers each event once and never again after success", async () => {
			const events = newEvents(3);
			await outbox.publish(ctx, events);
			const { publisher, received } = recordingPublisher();
			const relay = relayWith(publisher);

			expect(await relay.drain(ctx)).toBe(3);
			expect(await relay.drain(ctx)).toBe(0);

			expect(received.sort()).toEqual(events.map((e) => e.id).sort());
			expect(await count("outbox")).toBe(3);
			const pending = await db.pool.query("SELECT id FROM outbox WHERE published_at IS NULL");
			expect(pending.rows).toEqual([]);
		});

		it("keeps the failed event pending and delivers it on the next drain, in order", async () => {
			const events = newEvents(3);
			await outbox.publish(ctx, events);
			const [, failing] = events;
			let failed = false;
			const { publisher, received } = recordingPublisher((event) => {
				if (event.id !== failing?.id || failed) return false;
				failed = true;
				return true;
			});
			const relay = relayWith(publisher);

			await expect(relay.drain(ctx)).rejects.toThrow("subscriber unavailable");
			expect(received).toEqual([events[0]?.id]);

			expect(await relay.drain(ctx)).toBe(2);
			expect(received).toEqual(events.map((e) => e.id));
		});

		it("undoes a failed subscriber's own database writes but keeps the events published before it", async () => {
			const events = newEvents(2);
			await outbox.publish(ctx, events);
			const [, failing] = events;
			const orphan = randomUUID();
			const publisher: EventPublisher = {
				publish: async (tx, batch) => {
					for (const event of batch) {
						if (event.id !== failing?.id) continue;
						await database.query(tx, "test.subscriber_write", "INSERT INTO authors (id, name) VALUES ($1, $2)", [
							orphan,
							"half written",
						]);
						throw new Error("subscriber failed after writing");
					}
				},
			};
			const relay = relayWith(publisher);

			await expect(relay.drain(ctx)).rejects.toThrow("subscriber failed after writing");

			const { rows } = await db.pool.query("SELECT id FROM authors WHERE id = $1", [orphan]);
			expect(rows).toEqual([]);
			expect(await count("outbox")).toBe(2);
			const pending = await db.pool.query("SELECT id FROM outbox WHERE published_at IS NULL");
			expect(pending.rows).toHaveLength(1);
		});

		it("delivers every event exactly once when two relays drain at the same time", async () => {
			const events = newEvents(40);
			for (const event of events) await outbox.publish(ctx, [event]);
			const { publisher, received } = recordingPublisher();
			const drainAll = async (relay: Relay): Promise<void> => {
				let delivered: number;
				do {
					delivered = await relay.drain(ctx);
				} while (delivered > 0);
			};

			await Promise.all([drainAll(relayWith(publisher, 4)), drainAll(relayWith(publisher, 4))]);

			expect(received).toHaveLength(40);
			expect(new Set(received).size).toBe(40);
			expect(new Set(received)).toEqual(new Set(events.map((e) => e.id)));
		});

		it("links each delivery span to the producer's trace instead of parenting it, and polling creates no spans", async () => {
			const events = newEvents(1);
			let producerTraceId = "";
			await t.telemetry.tracer.startActiveSpan("POST /courses", async (span) => {
				producerTraceId = span.spanContext().traceId;
				await outbox.publish(ctx, events);
				span.end();
			});
			t.spans.reset();
			const { publisher } = recordingPublisher();

			await relayWith(publisher).drain(ctx);

			const finished = t.spans.getFinishedSpans();
			expect(finished.map((s) => s.name)).toEqual(["outbox publish course.created"]);
			const [delivery] = finished;
			expect(delivery?.links.map((link) => link.context.traceId)).toEqual([producerTraceId]);
			expect(delivery?.spanContext().traceId).not.toBe(producerTraceId);
			expect(delivery?.parentSpanContext).toBeUndefined();
		});

		it("returns from run once the signal aborts", async () => {
			await outbox.publish(ctx, newEvents(2));
			const controller = new AbortController();
			const { publisher } = recordingPublisher((): boolean => {
				controller.abort();
				return false;
			});

			await expect(relayWith(publisher).run(controller.signal)).resolves.toBeUndefined();
		});
	});
});
