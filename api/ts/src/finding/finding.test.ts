import { describe, expect, it, vi } from "vitest";
import { InvalidArgumentError, InvalidAuthorIdError, InvalidCourseIdError } from "../domain/index.ts";
import { UnauthenticatedError } from "../kit/auth.ts";
import { AUTHOR_ID, COURSE_ID, OTHER_AUTHOR_ID, anonymous, as, rejection } from "../testing/index.ts";
import {
	AuthorsByIdsHandler,
	CourseByIdHandler,
	CoursesHandler,
	MAX_PAGE_SIZE,
	authorsByIdsQuery,
	courseByIdQuery,
	coursesQuery,
	type AuthorReader,
	type CourseReader,
	type CourseResponse,
} from "./index.ts";

const row = (n: number): CourseResponse => ({
	id: `00000000-0000-4000-8000-${String(n).padStart(12, "0")}`,
	name: `Course ${n}`,
	duration: "1h",
	authorId: AUTHOR_ID,
});

function courseReader(rows: CourseResponse[] = []) {
	const byId = vi.fn<CourseReader["byId"]>().mockResolvedValue(row(1));
	const page = vi.fn<CourseReader["page"]>().mockResolvedValue(rows);
	return { byId, page, reader: { byId, page } as CourseReader };
}

const ctx = as(AUTHOR_ID, "author");

describe("course by id", () => {
	it("requires authentication before reading", async () => {
		const { reader, byId } = courseReader();
		expect(
			await rejection(new CourseByIdHandler(reader).handle(anonymous(), courseByIdQuery(COURSE_ID))),
		).toBeInstanceOf(UnauthenticatedError);
		expect(byId).not.toHaveBeenCalled();
	});

	it("validates the id before reading", async () => {
		const { reader, byId } = courseReader();
		expect(await rejection(new CourseByIdHandler(reader).handle(ctx, courseByIdQuery("nope")))).toBeInstanceOf(
			InvalidCourseIdError,
		);
		expect(byId).not.toHaveBeenCalled();
	});

	it("returns the read model for any authenticated caller", async () => {
		const { reader } = courseReader();
		expect(await new CourseByIdHandler(reader).handle(as(OTHER_AUTHOR_ID), courseByIdQuery(COURSE_ID))).toEqual(row(1));
	});
});

describe("courses page", () => {
	it("asks for first + 1 rows and reports whether there is a next page", async () => {
		const { reader, page } = courseReader([row(1), row(2), row(3)]);

		const result = await new CoursesHandler(reader).handle(ctx, coursesQuery(2));

		expect(page).toHaveBeenCalledWith(ctx, "", 3);
		expect(result).toEqual({ items: [row(1), row(2)], hasNextPage: true, endCursor: row(2).id });
	});

	it("reports the last page without a cursor to continue", async () => {
		const { reader } = courseReader([row(1)]);
		expect(await new CoursesHandler(reader).handle(ctx, coursesQuery(2))).toEqual({
			items: [row(1)],
			hasNextPage: false,
			endCursor: row(1).id,
		});
		expect(await new CoursesHandler(courseReader([]).reader).handle(ctx, coursesQuery(2))).toEqual({
			items: [],
			hasNextPage: false,
			endCursor: "",
		});
	});

	it.each([0, -1, MAX_PAGE_SIZE + 1, 1.5, Number.NaN])("rejects first = %s without reading", async (first) => {
		const { reader, page } = courseReader();
		expect(await rejection(new CoursesHandler(reader).handle(ctx, coursesQuery(first)))).toBeInstanceOf(
			InvalidArgumentError,
		);
		expect(page).not.toHaveBeenCalled();
	});

	it("rejects a cursor that is not an id", async () => {
		const { reader, page } = courseReader();
		expect(await rejection(new CoursesHandler(reader).handle(ctx, coursesQuery(10, "garbage")))).toBeInstanceOf(
			InvalidArgumentError,
		);
		expect(page).not.toHaveBeenCalled();
	});

	it("requires authentication", async () => {
		const { reader } = courseReader();
		expect(await rejection(new CoursesHandler(reader).handle(anonymous(), coursesQuery(10)))).toBeInstanceOf(
			UnauthenticatedError,
		);
	});
});

describe("authors by ids", () => {
	it("answers a map and leaves missing ids out, with one reader call", async () => {
		const byIds = vi.fn<AuthorReader["byIds"]>().mockResolvedValue([{ id: AUTHOR_ID, name: "Ada" }]);

		const result = await new AuthorsByIdsHandler({ byIds }).handle(
			ctx,
			authorsByIdsQuery([AUTHOR_ID, OTHER_AUTHOR_ID]),
		);

		expect(result).toEqual({ [AUTHOR_ID]: { id: AUTHOR_ID, name: "Ada" } });
		expect(byIds).toHaveBeenCalledOnce();
	});

	it("validates every id before reading", async () => {
		const byIds = vi.fn<AuthorReader["byIds"]>();
		expect(
			await rejection(new AuthorsByIdsHandler({ byIds }).handle(ctx, authorsByIdsQuery([AUTHOR_ID, "x"]))),
		).toBeInstanceOf(InvalidAuthorIdError);
		expect(byIds).not.toHaveBeenCalled();
	});
});
