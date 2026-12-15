// Read side: queries, read models and read ports. Policy: any authenticated caller can read.
import { authorId, courseId, InvalidArgumentError } from "../domain/index.ts";
import { requirePrincipal } from "../kit/auth.ts";
import type { Context } from "../kit/context.ts";
import type { Query, QueryHandler } from "../kit/query.ts";

/** Caps every paginated query. */
export const MAX_PAGE_SIZE = 100;

export interface CourseResponse {
	readonly id: string;
	readonly name: string;
	readonly duration: string;
	readonly authorId: string;
}

export interface AuthorResponse {
	readonly id: string;
	readonly name: string;
}

/** A page of courses. `endCursor` is empty when there is no more data. */
export interface CoursesPage {
	readonly items: readonly CourseResponse[];
	readonly endCursor: string;
	readonly hasNextPage: boolean;
}

/** Authors by id. Missing ids are absent. */
export type AuthorsResponse = Readonly<Record<string, AuthorResponse>>;

/** Read port for courses. `byId` throws CourseNotFoundError. */
export interface CourseReader {
	byId(ctx: Context, id: string): Promise<CourseResponse>;
	/** Keyset pagination on id: rows with id > `after` (empty = from the start), at most `limit`. */
	page(ctx: Context, after: string, limit: number): Promise<CourseResponse[]>;
}

/** Read port for authors: one batched call for any number of ids. */
export interface AuthorReader {
	byIds(ctx: Context, ids: readonly string[]): Promise<AuthorResponse[]>;
}

export const COURSE_BY_ID = "query.finding.course_by_id";
export const COURSES = "query.finding.courses";
export const AUTHORS_BY_IDS = "query.finding.authors_by_ids";

export interface CourseByIdQuery extends Query<CourseResponse> {
	readonly type: typeof COURSE_BY_ID;
	readonly id: string;
}
export interface CoursesQuery extends Query<CoursesPage> {
	readonly type: typeof COURSES;
	readonly first: number;
	readonly after: string;
}
export interface AuthorsByIdsQuery extends Query<AuthorsResponse> {
	readonly type: typeof AUTHORS_BY_IDS;
	readonly ids: readonly string[];
}

export const courseByIdQuery = (id: string): CourseByIdQuery => ({ type: COURSE_BY_ID, id });
export const coursesQuery = (first: number, after = ""): CoursesQuery => ({ type: COURSES, first, after });
export const authorsByIdsQuery = (ids: readonly string[]): AuthorsByIdsQuery => ({ type: AUTHORS_BY_IDS, ids });

export class CourseByIdHandler implements QueryHandler {
	readonly #reader: CourseReader;

	constructor(reader: CourseReader) {
		this.#reader = reader;
	}

	async handle(ctx: Context, query: Query<unknown>): Promise<CourseResponse> {
		const q = query as CourseByIdQuery;
		requirePrincipal(ctx);
		return this.#reader.byId(ctx, courseId(q.id));
	}
}

export class CoursesHandler implements QueryHandler {
	readonly #reader: CourseReader;

	constructor(reader: CourseReader) {
		this.#reader = reader;
	}

	async handle(ctx: Context, query: Query<unknown>): Promise<CoursesPage> {
		const q = query as CoursesQuery;
		requirePrincipal(ctx);
		if (!Number.isInteger(q.first) || q.first < 1 || q.first > MAX_PAGE_SIZE) {
			throw new InvalidArgumentError(`first must be between 1 and ${MAX_PAGE_SIZE}`);
		}
		let after = "";
		if (q.after !== "") {
			try {
				after = courseId(q.after);
			} catch {
				throw new InvalidArgumentError("invalid cursor");
			}
		}
		const rows = await this.#reader.page(ctx, after, q.first + 1); // +1 tells us whether there is a next page
		const items = rows.slice(0, q.first);
		return { items, hasNextPage: rows.length > q.first, endCursor: items.at(-1)?.id ?? "" };
	}
}

export class AuthorsByIdsHandler implements QueryHandler {
	readonly #reader: AuthorReader;

	constructor(reader: AuthorReader) {
		this.#reader = reader;
	}

	async handle(ctx: Context, query: Query<unknown>): Promise<AuthorsResponse> {
		const q = query as AuthorsByIdsQuery;
		requirePrincipal(ctx);
		const authors = await this.#reader.byIds(ctx, q.ids.map(authorId));
		return Object.fromEntries(authors.map((a) => [a.id, a]));
	}
}
