import { afterAll, beforeAll, beforeEach, describe, expect, it } from "vitest";
import { newContext } from "../../../kit/context.ts";
import { Db, createPool } from "./pool.ts";
import { startTestDatabase, testTelemetry, truncateAll, type TestDatabase, type TestTelemetry } from "./testkit.ts";

const SKIP = !!process.env.SHORT;
const SECRET = "sensitive-value-7c1e";

describe.skipIf(SKIP)("Db", () => {
	let db: TestDatabase;
	let t: TestTelemetry;

	beforeAll(async () => {
		db = await startTestDatabase();
	}, 120_000);

	afterAll(async () => {
		await db.stop();
	});

	beforeEach(async () => {
		t = testTelemetry();
		await truncateAll(db.pool);
	});

	it("bounds every statement by the configured timeout", async () => {
		const pool = createPool({
			connectionString: db.connectionString,
			max: 1,
			dbTimeoutMs: 100,
			onError: () => {},
		});
		try {
			// Both timeouts are set; whichever fires first (client query_timeout or server statement_timeout) ends it.
			await expect(new Db(pool, t.telemetry).query(newContext(), "sleep", "SELECT pg_sleep(5)")).rejects.toThrow(
				/timeout/i,
			);
		} finally {
			await pool.end();
		}
	});

	it("records the operation label on the span, never the SQL or its parameters", async () => {
		const database = new Db(db.pool, t.telemetry);
		await t.telemetry.tracer.startActiveSpan("request", async (parent) => {
			await database.query(newContext(), "course.by_id", "SELECT $1::text AS secret", [SECRET]);
			parent.end();
		});

		const span = t.spans.getFinishedSpans().find((s) => s.name === "db.course.by_id");
		expect(span).toBeDefined();
		expect(JSON.stringify(span?.attributes)).not.toContain(SECRET);
		expect(JSON.stringify(span?.attributes)).not.toContain("SELECT");
		expect(span?.attributes["db.operation.name"]).toBe("course.by_id");
	});

	it("opens no span without a recording parent, so background polling creates no traces", async () => {
		await new Db(db.pool, t.telemetry).query(newContext(), "poll", "SELECT 1");

		expect(t.spans.getFinishedSpans()).toEqual([]);
	});

	it("gives up on an aborted context before touching the database", async () => {
		const controller = new AbortController();
		controller.abort();

		await expect(
			new Db(db.pool, t.telemetry).query(newContext(undefined, controller.signal), "x", "SELECT 1"),
		).rejects.toThrow(/aborted/);
	});
});
