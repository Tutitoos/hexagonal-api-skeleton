import { DatabaseError } from "pg";
import {
	AuthorAlreadyExistsError,
	AuthorNotFoundError,
	CourseAlreadyExistsError,
	type Author,
	type AuthorRepository,
	type Course,
	type CourseRepository,
} from "../../../domain/index.ts";
import type { Context } from "../../../kit/context.ts";
import type { Db } from "./pool.ts";

const UNIQUE_VIOLATION = "23505";
const FOREIGN_KEY_VIOLATION = "23503";
const COURSE_AUTHOR_FK = "courses_author_id_fkey";

export class PgCourseRepository implements CourseRepository {
	readonly #db: Db;

	constructor(db: Db) {
		this.#db = db;
	}

	async save(ctx: Context, course: Course): Promise<void> {
		try {
			await this.#db.query(
				ctx,
				"course.insert",
				"INSERT INTO courses (id, name, duration, author_id) VALUES ($1, $2, $3, $4)",
				[course.id, course.name, course.duration, course.authorId],
			);
		} catch (error) {
			if (error instanceof DatabaseError) {
				if (error.code === UNIQUE_VIOLATION) throw new CourseAlreadyExistsError();
				if (error.code === FOREIGN_KEY_VIOLATION && error.constraint === COURSE_AUTHOR_FK) {
					throw new AuthorNotFoundError();
				}
			}
			throw error;
		}
	}
}

export class PgAuthorRepository implements AuthorRepository {
	readonly #db: Db;

	constructor(db: Db) {
		this.#db = db;
	}

	async save(ctx: Context, author: Author): Promise<void> {
		try {
			await this.#db.query(ctx, "author.insert", "INSERT INTO authors (id, name) VALUES ($1, $2)", [
				author.id,
				author.name,
			]);
		} catch (error) {
			if (error instanceof DatabaseError && error.code === UNIQUE_VIOLATION) throw new AuthorAlreadyExistsError();
			throw error;
		}
	}
}
