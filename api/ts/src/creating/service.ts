import { Course, type CourseRepository } from "../domain/index.ts";
import type { Clock, IdGenerator } from "../kit/clock.ts";
import type { Context } from "../kit/context.ts";
import type { EventPublisher } from "../kit/event.ts";
import type { Transactor } from "../kit/transaction.ts";

export interface CourseServiceDeps {
	readonly courses: CourseRepository;
	readonly publisher: EventPublisher;
	readonly transactor: Transactor;
	readonly clock: Clock;
	readonly ids: IdGenerator;
}

export class CourseService {
	readonly #deps: CourseServiceDeps;

	constructor(deps: CourseServiceDeps) {
		this.#deps = deps;
	}

	/** Saves the course and its events atomically: the publisher is the transactional outbox, so a stored course always has its event. */
	async createCourse(ctx: Context, id: string, name: string, duration: string, author: string): Promise<void> {
		const { courses, publisher, transactor, clock, ids } = this.#deps;
		const course = Course.create(id, name, duration, author, { eventId: ids.next(), occurredOn: clock.now() });
		await transactor.do(ctx, async (tx) => {
			await courses.save(tx, course);
			await publisher.publish(tx, course.pullEvents());
		});
	}
}
