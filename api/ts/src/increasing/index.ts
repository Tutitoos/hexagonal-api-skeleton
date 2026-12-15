// Event subscriber example: counts distinct created courses. Idempotent, because delivery is at-least-once.
import { isCourseCreated } from "../domain/index.ts";
import type { Context } from "../kit/context.ts";
import type { DomainEvent, EventHandler } from "../kit/event.ts";

export class CounterService {
	readonly #seen = new Set<string>();

	increase(courseId: string): void {
		this.#seen.add(courseId);
	}

	total(): number {
		return this.#seen.size;
	}
}

export class IncreaseOnCourseCreated implements EventHandler {
	readonly #counter: CounterService;

	constructor(counter: CounterService) {
		this.#counter = counter;
	}

	async handle(_ctx: Context, event: DomainEvent): Promise<void> {
		if (!isCourseCreated(event)) throw new Error(`unexpected event ${event.type}`);
		this.#counter.increase(event.courseId);
	}
}
