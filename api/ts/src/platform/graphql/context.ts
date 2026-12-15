import type { AuthorLoader } from "./dataloader.ts";
import type { Context } from "../../kit/context.ts";

/** Per-request values every resolver reads: `ctx` comes from the server, the loaders are built for this request. */
export interface GraphqlContext {
	readonly ctx: Context;
	readonly authors: AuthorLoader;
}
