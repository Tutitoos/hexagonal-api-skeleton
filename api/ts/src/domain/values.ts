import {
	EmptyAuthorNameError,
	EmptyCourseDurationError,
	EmptyCourseNameError,
	InvalidAuthorIdError,
	InvalidCourseIdError,
} from "./errors.ts";

// Value objects are branded strings: a CourseId can not be passed where an AuthorId is expected,
// and the only way to get one is the parser below, so a held value is always valid.
declare const brand: unique symbol;
type Brand<T, Name extends string> = T & { readonly [brand]: Name };

export type CourseId = Brand<string, "CourseId">;
export type CourseName = Brand<string, "CourseName">;
export type CourseDuration = Brand<string, "CourseDuration">;
export type AuthorId = Brand<string, "AuthorId">;
export type AuthorName = Brand<string, "AuthorName">;

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

function parseUuid(value: string, invalid: () => Error): string {
	if (!UUID.test(value)) throw invalid();
	return value.toLowerCase();
}

function nonEmpty(value: string, empty: () => Error): string {
	const trimmed = value.trim();
	if (trimmed === "") throw empty();
	return trimmed;
}

export const courseId = (value: string): CourseId => parseUuid(value, () => new InvalidCourseIdError()) as CourseId;
export const courseName = (value: string): CourseName =>
	nonEmpty(value, () => new EmptyCourseNameError()) as CourseName;
export const courseDuration = (value: string): CourseDuration =>
	nonEmpty(value, () => new EmptyCourseDurationError()) as CourseDuration;
export const authorId = (value: string): AuthorId => parseUuid(value, () => new InvalidAuthorIdError()) as AuthorId;
export const authorName = (value: string): AuthorName =>
	nonEmpty(value, () => new EmptyAuthorNameError()) as AuthorName;
