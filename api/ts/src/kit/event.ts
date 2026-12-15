import type { Context } from "./context.ts";

/** A domain event. It is plain data so the outbox can store it as JSON. */
export interface DomainEvent {
	readonly type: string;
	readonly id: string;
	readonly occurredOn: Date;
	readonly aggregateId: string;
}

export interface EventPublisher {
	publish(ctx: Context, events: readonly DomainEvent[]): Promise<void>;
}

/** Delivery is at-least-once: a handler must be idempotent. */
export interface EventHandler {
	handle(ctx: Context, event: DomainEvent): Promise<void>;
}

export interface EventBus extends EventPublisher {
	subscribe(type: string, handler: EventHandler): void;
}
