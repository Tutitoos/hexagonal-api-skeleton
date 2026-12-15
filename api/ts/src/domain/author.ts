import type { Context } from "../kit/context.ts";
import { authorId, authorName, type AuthorId, type AuthorName } from "./values.ts";

export class Author {
	readonly id: AuthorId;
	readonly name: AuthorName;

	private constructor(id: AuthorId, name: AuthorName) {
		this.id = id;
		this.name = name;
	}

	static create(id: string, name: string): Author {
		return new Author(authorId(id), authorName(name));
	}
}

/** Write port of the Author aggregate. Throws AuthorAlreadyExistsError. */
export interface AuthorRepository {
	save(ctx: Context, author: Author): Promise<void>;
}
