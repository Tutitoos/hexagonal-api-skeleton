import { randomUUID } from "node:crypto";
import { DatabaseError } from "pg";
import { afterAll, beforeAll, beforeEach, describe, expect, it } from "vitest";
import {
	Author,
	AuthorAlreadyExistsError,
	AuthorNotFoundError,
	Course,
	CourseAlreadyExistsError,
	InvalidArgumentError,
} from "../../../domain/index.ts";
import { newContext, type Context } from "../../../kit/context.ts";
import { AUTHOR_ID, OTHER_AUTHOR_ID, rejection } from "../../../testing/index.ts";
import { Db } from "./pool.ts";
import { PgAuthorRepository, PgCourseRepository } from "./repository.ts";
import { startTestDatabase, testTelemetry, truncateAll, type TestDatabase } from "./testkit.ts";

const SKIP = !!process.env.SHORT;

const newCourse = (authorId = AUTHOR_ID): Course =>
	Course.create(randomUUID(), "Course", "10h", authorId, { eventId: randomUUID(), occurredOn: new Date() });

describe.skipIf(SKIP)("PgCourseRepository and PgAuthorRepository", () => {
	let db: TestDatabase;
	let ctx: Context;
	let courses: PgCourseRepository;
	let authors: PgAuthorRepository;

	beforeAll(async () => {
		db = await startTestDatabase();
	}, 120_000);

	afterAll(async () => {
		await db.stop();
	});

	beforeEach(async () => {
		await truncateAll(db.pool);
		const database = new Db(db.pool, testTelemetry().telemetry);
		ctx = newContext();
		courses = new PgCourseRepository(database);
		authors = new PgAuthorRepository(database);
		await authors.save(ctx, Author.create(AUTHOR_ID, "Ada"));
	});

	it("stores the course with its author reference", async () => {
		const course = newCourse();
		await courses.save(ctx, course);

		const { rows } = await db.pool.query<{ name: string; author_id: string }>(
			"SELECT name, author_id FROM courses WHERE id = $1",
			[course.id],
		);
		expect(rows).toEqual([{ name: "Course", author_id: AUTHOR_ID }]);
	});

	it("rejects a course whose duration is empty before any SQL runs", () => {
		expect(() =>
			Course.create(randomUUID(), "Course", " ", AUTHOR_ID, { eventId: "e", occurredOn: new Date() }),
		).toThrow(InvalidArgumentError);
	});

	it("maps a duplicate course id to CourseAlreadyExistsError", async () => {
		const course = newCourse();
		await courses.save(ctx, course);

		expect(await rejection(courses.save(ctx, course))).toBeInstanceOf(CourseAlreadyExistsError);
	});

	it("maps a duplicate author id to AuthorAlreadyExistsError", async () => {
		expect(await rejection(authors.save(ctx, Author.create(AUTHOR_ID, "Someone else")))).toBeInstanceOf(
			AuthorAlreadyExistsError,
		);
	});

	it("maps an unknown author to AuthorNotFoundError, and stores nothing", async () => {
		const error = await rejection(courses.save(ctx, newCourse(OTHER_AUTHOR_ID)));

		expect(error).toBeInstanceOf(AuthorNotFoundError);
		const { rows } = await db.pool.query("SELECT id FROM courses");
		expect(rows).toEqual([]);
	});

	it("lets other database errors through untouched", async () => {
		// A NUL byte is valid in the domain but rejected by PostgreSQL (SQLSTATE 22021): not a conflict, not a missing author.
		const error = await rejection(
			courses.save(
				ctx,
				Course.create(randomUUID(), "bad\u0000name", "10h", AUTHOR_ID, {
					eventId: randomUUID(),
					occurredOn: new Date(),
				}),
			),
		);

		expect(error).toBeInstanceOf(DatabaseError);
		expect(error).toMatchObject({ code: "22021" });
		expect(error).not.toBeInstanceOf(CourseAlreadyExistsError);
		expect(error).not.toBeInstanceOf(AuthorNotFoundError);
	});
});
