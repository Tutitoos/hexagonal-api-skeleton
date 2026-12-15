import { randomUUID } from "node:crypto";
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { Author, Course, CourseNotFoundError } from "../../../domain/index.ts";
import { newContext, type Context } from "../../../kit/context.ts";
import { AUTHOR_ID, OTHER_AUTHOR_ID, rejection } from "../../../testing/index.ts";
import { Db } from "./pool.ts";
import { PgAuthorReader, PgCourseReader } from "./reader.ts";
import { PgAuthorRepository, PgCourseRepository } from "./repository.ts";
import { startTestDatabase, testTelemetry, truncateAll, type TestDatabase } from "./testkit.ts";

const SKIP = !!process.env.SHORT;

describe.skipIf(SKIP)("PgCourseReader and PgAuthorReader", () => {
	let db: TestDatabase;
	let ctx: Context;
	let database: Db;
	let courses: PgCourseReader;
	let authors: PgAuthorReader;

	beforeAll(async () => {
		db = await startTestDatabase();
	}, 120_000);

	afterAll(async () => {
		await db.stop();
	});

	beforeEach(async () => {
		await truncateAll(db.pool);
		database = new Db(db.pool, testTelemetry().telemetry);
		ctx = newContext();
		courses = new PgCourseReader(database);
		authors = new PgAuthorReader(database);
	});

	const seedCourse = (courseId: string, authorId = AUTHOR_ID): Promise<void> =>
		new PgCourseRepository(database).save(
			ctx,
			Course.create(courseId, `Course ${courseId.slice(0, 4)}`, "10h", authorId, {
				eventId: randomUUID(),
				occurredOn: new Date(),
			}),
		);

	describe("courses", () => {
		beforeEach(async () => {
			await new PgAuthorRepository(database).save(ctx, Author.create(AUTHOR_ID, "Ada"));
		});

		it("returns the stored course by id", async () => {
			const id = randomUUID();
			await seedCourse(id);

			expect(await courses.byId(ctx, id)).toEqual({
				id,
				name: `Course ${id.slice(0, 4)}`,
				duration: "10h",
				authorId: AUTHOR_ID,
			});
		});

		it("throws CourseNotFoundError for an unknown id", async () => {
			expect(await rejection(courses.byId(ctx, randomUUID()))).toBeInstanceOf(CourseNotFoundError);
		});

		it("pages by id: each page starts strictly after the cursor and the last page is empty", async () => {
			const ids = Array.from({ length: 5 }, () => randomUUID()).sort();
			for (const id of ids) await seedCourse(id);

			const first = await courses.page(ctx, "", 2);
			const second = await courses.page(ctx, first.at(-1)?.id ?? "", 2);
			const third = await courses.page(ctx, second.at(-1)?.id ?? "", 2);
			const rest = await courses.page(ctx, third.at(-1)?.id ?? "", 2);

			expect(first.map((c) => c.id)).toEqual(ids.slice(0, 2));
			expect(second.map((c) => c.id)).toEqual(ids.slice(2, 4));
			expect(third.map((c) => c.id)).toEqual(ids.slice(4));
			expect(rest).toEqual([]);
		});

		it("never returns more than the limit", async () => {
			for (const id of Array.from({ length: 3 }, () => randomUUID())) await seedCourse(id);

			expect(await courses.page(ctx, "", 2)).toHaveLength(2);
		});
	});

	describe("authors", () => {
		it("loads any number of authors in a single query", async () => {
			const repo = new PgAuthorRepository(database);
			const ids = Array.from({ length: 5 }, () => randomUUID());
			for (const [i, id] of ids.entries()) await repo.save(ctx, Author.create(id, `Author ${i}`));
			const spy = vi.spyOn(db.pool, "query");

			try {
				const found = await authors.byIds(ctx, ids);

				expect(found).toHaveLength(5);
				expect(spy).toHaveBeenCalledTimes(1);
			} finally {
				spy.mockRestore();
			}
		});

		it("returns only the authors that exist, and no rows for an empty list", async () => {
			const repo = new PgAuthorRepository(database);
			await repo.save(ctx, Author.create(AUTHOR_ID, "Ada"));

			expect(await authors.byIds(ctx, [AUTHOR_ID, OTHER_AUTHOR_ID])).toEqual([{ id: AUTHOR_ID, name: "Ada" }]);
			expect(await authors.byIds(ctx, [])).toEqual([]);
		});
	});
});
