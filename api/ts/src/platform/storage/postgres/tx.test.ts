import { randomUUID } from "node:crypto";
import { afterAll, beforeAll, beforeEach, describe, expect, it } from "vitest";
import { Author, Course, CourseAlreadyExistsError } from "../../../domain/index.ts";
import { newContext, type Context } from "../../../kit/context.ts";
import { AUTHOR_ID, rejection } from "../../../testing/index.ts";
import { Db, createPool } from "./pool.ts";
import { PgAuthorRepository, PgCourseRepository } from "./repository.ts";
import { startTestDatabase, testTelemetry, truncateAll, type TestDatabase, type TestTelemetry } from "./testkit.ts";
import { PgTransactor } from "./tx.ts";

const SKIP = !!process.env.SHORT;

const newCourse = (): Course =>
	Course.create(randomUUID(), "Course", "10h", AUTHOR_ID, { eventId: randomUUID(), occurredOn: new Date() });

describe.skipIf(SKIP)("PgTransactor", () => {
	let db: TestDatabase;
	let t: TestTelemetry;
	let transactor: PgTransactor;
	let courses: PgCourseRepository;
	let ctx: Context;

	const courseCount = async (): Promise<number> =>
		Number((await db.pool.query<{ n: string }>("SELECT count(*) AS n FROM courses")).rows[0]?.n);

	beforeAll(async () => {
		db = await startTestDatabase();
	}, 120_000);

	afterAll(async () => {
		await db.stop();
	});

	beforeEach(async () => {
		await truncateAll(db.pool);
		t = testTelemetry();
		const database = new Db(db.pool, t.telemetry);
		transactor = new PgTransactor(database);
		courses = new PgCourseRepository(database);
		ctx = newContext();
		await new PgAuthorRepository(database).save(ctx, Author.create(AUTHOR_ID, "Ada"));
	});

	it("commits the work when it returns", async () => {
		await transactor.do(ctx, (tx) => courses.save(tx, newCourse()));

		expect(await courseCount()).toBe(1);
	});

	it("rolls back everything the work wrote when it throws, and rethrows the same error", async () => {
		const boom = new Error("boom");

		expect(
			await rejection(
				transactor.do(ctx, async (tx) => {
					await courses.save(tx, newCourse());
					throw boom;
				}),
			),
		).toBe(boom);
		expect(await courseCount()).toBe(0);
	});

	it("joins a nested call to the outer transaction, so an outer failure undoes the inner write", async () => {
		await rejection(
			transactor.do(ctx, async (outer) => {
				await transactor.do(outer, (inner) => courses.save(inner, newCourse()));
				throw new Error("outer failed");
			}),
		);

		expect(await courseCount()).toBe(0);
	});

	it("returns every connection after failures, including database errors", async () => {
		const pool = createPool({ connectionString: db.connectionString, max: 2, dbTimeoutMs: 5_000, onError: () => {} });
		const smallDb = new Db(pool, t.telemetry);
		const small = new PgTransactor(smallDb);
		const smallCourses = new PgCourseRepository(smallDb);
		try {
			const duplicate = newCourse();
			for (let i = 0; i < 5; i++) {
				await rejection(
					small.do(ctx, async (tx) => {
						await smallCourses.save(tx, duplicate);
						await smallCourses.save(tx, duplicate); // the second insert violates the primary key
					}),
				);
			}
			// With max 2, a leaked connection would stall this transaction forever.
			await small.do(ctx, (tx) => smallCourses.save(tx, newCourse()));

			expect(pool.idleCount).toBe(pool.totalCount);
			expect(pool.waitingCount).toBe(0);
			expect(await courseCount()).toBe(1);
		} finally {
			await pool.end();
		}
	});

	it("passes the database error to the caller unchanged, so its class survives the rollback", async () => {
		const duplicate = newCourse();

		expect(
			await rejection(
				transactor.do(ctx, async (tx) => {
					await courses.save(tx, duplicate);
					await courses.save(tx, duplicate);
				}),
			),
		).toBeInstanceOf(CourseAlreadyExistsError);
	});
});
