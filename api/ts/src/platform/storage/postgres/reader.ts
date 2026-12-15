import { CourseNotFoundError } from "../../../domain/index.ts";
import type { AuthorReader, AuthorResponse, CourseReader, CourseResponse } from "../../../finding/index.ts";
import type { Context } from "../../../kit/context.ts";
import type { Db } from "./pool.ts";

interface CourseRow {
	readonly id: string;
	readonly name: string;
	readonly duration: string;
	readonly author_id: string;
}

interface AuthorRow {
	readonly id: string;
	readonly name: string;
}

const COURSE_COLUMNS = "id, name, duration, author_id";

export class PgCourseReader implements CourseReader {
	readonly #db: Db;

	constructor(db: Db) {
		this.#db = db;
	}

	async byId(ctx: Context, id: string): Promise<CourseResponse> {
		const { rows } = await this.#db.query<CourseRow>(
			ctx,
			"course.by_id",
			`SELECT ${COURSE_COLUMNS} FROM courses WHERE id = $1`,
			[id],
		);
		const row = rows[0];
		if (!row) throw new CourseNotFoundError();
		return { id: row.id, name: row.name, duration: row.duration, authorId: row.author_id };
	}

	/** Keyset pagination: the first page has no lower bound, later ones start strictly after `after`. */
	async page(ctx: Context, after: string, limit: number): Promise<CourseResponse[]> {
		const { rows } =
			after === ""
				? await this.#db.query<CourseRow>(
						ctx,
						"course.page",
						`SELECT ${COURSE_COLUMNS} FROM courses ORDER BY id LIMIT $1`,
						[limit],
					)
				: await this.#db.query<CourseRow>(
						ctx,
						"course.page",
						`SELECT ${COURSE_COLUMNS} FROM courses WHERE id > $1 ORDER BY id LIMIT $2`,
						[after, limit],
					);
		return rows.map((row) => ({ id: row.id, name: row.name, duration: row.duration, authorId: row.author_id }));
	}
}

export class PgAuthorReader implements AuthorReader {
	readonly #db: Db;

	constructor(db: Db) {
		this.#db = db;
	}

	/** One round trip for any number of ids. */
	async byIds(ctx: Context, ids: readonly string[]): Promise<AuthorResponse[]> {
		const { rows } = await this.#db.query<AuthorRow>(
			ctx,
			"author.by_ids",
			"SELECT id, name FROM authors WHERE id = ANY($1::uuid[])",
			[ids],
		);
		return rows.map((row) => ({ id: row.id, name: row.name }));
	}
}
