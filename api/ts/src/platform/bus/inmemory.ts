// In-process buses. A message with no handler is an error: silently dropping it hides a wiring bug.
import type { Command, CommandBus, CommandHandler } from "../../kit/command.ts";
import type { Context } from "../../kit/context.ts";
import type { DomainEvent, EventBus, EventHandler } from "../../kit/event.ts";
import type { Query, QueryBus, QueryHandler } from "../../kit/query.ts";

export class InMemoryCommandBus implements CommandBus {
	readonly #handlers = new Map<string, CommandHandler>();

	register(type: string, handler: CommandHandler): void {
		if (this.#handlers.has(type)) throw new Error(`command ${type} already has a handler`);
		this.#handlers.set(type, handler);
	}

	async dispatch(ctx: Context, command: Command): Promise<void> {
		const handler = this.#handlers.get(command.type);
		if (!handler) throw new Error(`no handler registered for command ${command.type}`);
		await handler.handle(ctx, command);
	}
}

export class InMemoryQueryBus implements QueryBus {
	readonly #handlers = new Map<string, QueryHandler>();

	register(type: string, handler: QueryHandler): void {
		if (this.#handlers.has(type)) throw new Error(`query ${type} already has a handler`);
		this.#handlers.set(type, handler);
	}

	async ask<R>(ctx: Context, query: Query<R>): Promise<R> {
		const handler = this.#handlers.get(query.type);
		if (!handler) throw new Error(`no handler registered for query ${query.type}`);
		return (await handler.handle(ctx, query)) as R;
	}
}

/** Delivers each event to every subscriber of its type. All subscribers run; the first failure is rethrown afterwards. */
export class InMemoryEventBus implements EventBus {
	readonly #subscribers = new Map<string, EventHandler[]>();

	subscribe(type: string, handler: EventHandler): void {
		this.#subscribers.set(type, [...(this.#subscribers.get(type) ?? []), handler]);
	}

	async publish(ctx: Context, events: readonly DomainEvent[]): Promise<void> {
		const failures: unknown[] = [];
		for (const event of events) {
			for (const handler of this.#subscribers.get(event.type) ?? []) {
				try {
					await handler.handle(ctx, event);
				} catch (error) {
					failures.push(error);
				}
			}
		}
		if (failures.length > 0) throw failures[0];
	}
}
