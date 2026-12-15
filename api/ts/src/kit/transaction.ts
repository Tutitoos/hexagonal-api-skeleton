import type { Context } from "./context.ts";

/** Runs `work` atomically: everything it writes through the repositories and the outbox commits or rolls back together. */
export interface Transactor {
	do<T>(ctx: Context, work: (ctx: Context) => Promise<T>): Promise<T>;
}
