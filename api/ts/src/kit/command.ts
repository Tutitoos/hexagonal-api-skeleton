import type { Context } from "./context.ts";

/** A write intent. A command handler returns nothing: it succeeds or throws. */
export interface Command {
	readonly type: string;
}

export interface CommandHandler {
	handle(ctx: Context, command: Command): Promise<void>;
}

export interface CommandBus {
	dispatch(ctx: Context, command: Command): Promise<void>;
}
