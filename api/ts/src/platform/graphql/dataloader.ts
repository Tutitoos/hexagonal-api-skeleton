import DataLoader from "dataloader";
import { AuthorNotFoundError } from "../../domain/index.ts";
import { type AuthorResponse, authorsByIdsQuery } from "../../finding/index.ts";
import type { Context } from "../../kit/context.ts";
import type { QueryBus } from "../../kit/query.ts";

export type AuthorLoader = DataLoader<string, AuthorResponse>;

/** Built once per request: every `Course.author` of a response is fetched by one authors query. */
export function createAuthorLoader(queryBus: QueryBus, ctx: Context): AuthorLoader {
	return new DataLoader<string, AuthorResponse>(async (ids) => {
		const authors = await queryBus.ask(ctx, authorsByIdsQuery(ids));
		return ids.map((id) => authors[id] ?? new AuthorNotFoundError());
	});
}
