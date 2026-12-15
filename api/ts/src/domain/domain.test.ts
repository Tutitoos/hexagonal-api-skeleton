import { describe, expect, it } from "vitest";
import {
	Author,
	AuthorAlreadyExistsError,
	Course,
	CourseNotFoundError,
	EmptyAuthorNameError,
	EmptyCourseDurationError,
	EmptyCourseNameError,
	InvalidArgumentError,
	InvalidAuthorIdError,
	InvalidCourseIdError,
	NotFoundError,
	courseId,
	isCourseCreated,
} from "./index.ts";

const ID = "33333333-3333-4333-8333-333333333333";
const AUTHOR = "11111111-1111-4111-8111-111111111111";
const meta = { eventId: "e-1", occurredOn: new Date("2026-01-01T00:00:00Z") };

describe("value objects", () => {
	it("accept a UUID in any case and normalise it", () => {
		expect(courseId(ID.toUpperCase())).toBe(ID);
	});

	it.each([
		["not a uuid", "abc"],
		["empty", ""],
		["sql in the id", `${ID}'; drop table courses;--`],
	])("reject a course id that is %s as an invalid argument", (_name, value) => {
		expect(() => courseId(value)).toThrow(InvalidCourseIdError);
		expect(() => courseId(value)).toThrow(InvalidArgumentError);
	});
});

describe("Course.create", () => {
	it("builds a course and records exactly one CourseCreatedEvent", () => {
		const course = Course.create(ID, "  Hexagonal  ", "4h", AUTHOR, meta);

		expect(course.name).toBe("Hexagonal");
		const events = course.pullEvents();
		expect(events).toHaveLength(1);
		const [event] = events;
		expect(event && isCourseCreated(event)).toBe(true);
		expect(event).toMatchObject({ type: "course.created", id: "e-1", aggregateId: ID, courseId: ID, authorId: AUTHOR });
	});

	it("forgets the events once pulled", () => {
		const course = Course.create(ID, "Name", "4h", AUTHOR, meta);
		course.pullEvents();
		expect(course.pullEvents()).toEqual([]);
	});

	it.each([
		["bad id", ["x", "Name", "4h", AUTHOR], InvalidCourseIdError],
		["blank name", [ID, "   ", "4h", AUTHOR], EmptyCourseNameError],
		["blank duration", [ID, "Name", "", AUTHOR], EmptyCourseDurationError],
		["bad author id", [ID, "Name", "4h", "nope"], InvalidAuthorIdError],
	] as const)("rejects %s", (_name, args, error) => {
		const [id, name, duration, author] = args;
		expect(() => Course.create(id, name, duration, author, meta)).toThrow(error);
	});
});

describe("Author.create", () => {
	it("rejects an empty name and a bad id", () => {
		expect(() => Author.create(AUTHOR, " ")).toThrow(EmptyAuthorNameError);
		expect(() => Author.create("x", "Ada")).toThrow(InvalidAuthorIdError);
		expect(Author.create(AUTHOR, "Ada").name).toBe("Ada");
	});
});

describe("error categories", () => {
	it("keeps not-found and already-exists apart from invalid arguments", () => {
		expect(new CourseNotFoundError()).toBeInstanceOf(NotFoundError);
		expect(new CourseNotFoundError()).not.toBeInstanceOf(InvalidArgumentError);
		expect(new AuthorAlreadyExistsError().message).toBe("author already exists");
	});
});
