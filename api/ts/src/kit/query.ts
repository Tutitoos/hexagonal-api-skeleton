import type { Context } from "./context.ts";

/** A read intent. `R` is the read model it answers with; it exists only so `ask` is typed. */
export interface Query<R> {
	readonly type: string;
	readonly __response?: R | undefined;
}

export interface QueryHandler {
	handle(ctx: Context, query: Query<unknown>): Promise<unknown>;
}

export interface QueryBus {
	ask<R>(ctx: Context, query: Query<R>): Promise<R>;
}
