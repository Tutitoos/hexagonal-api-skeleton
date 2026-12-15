import type { Context } from "../kit/context.ts";
import type { DomainEvent } from "../kit/event.ts";
import { COURSE_CREATED, type CourseCreatedEvent } from "./events.ts";
import {
	authorId,
	courseDuration,
	courseId,
	courseName,
	type AuthorId,
	type CourseDuration,
	type CourseId,
	type CourseName,
} from "./values.ts";

/** What the aggregate needs from the outside to record an event: provided by the use case, never read from the clock here. */
export interface EventMeta {
	readonly eventId: string;
	readonly occurredOn: Date;
}

export class Course {
	readonly #events: DomainEvent[] = [];

	readonly id: CourseId;
	readonly name: CourseName;
	readonly duration: CourseDuration;
	readonly authorId: AuthorId;

	private constructor(id: CourseId, name: CourseName, duration: CourseDuration, author: AuthorId) {
		this.id = id;
		this.name = name;
		this.duration = duration;
		this.authorId = author;
	}

	/** Validates the primitives and records a CourseCreatedEvent. */
	static create(id: string, name: string, duration: string, author: string, meta: EventMeta): Course {
		const course = new Course(courseId(id), courseName(name), courseDuration(duration), authorId(author));
		const event: CourseCreatedEvent = {
			type: COURSE_CREATED,
			id: meta.eventId,
			occurredOn: meta.occurredOn,
			aggregateId: course.id,
			courseId: course.id,
			name: course.name,
			authorId: course.authorId,
		};
		course.#events.push(event);
		return course;
	}

	/** Returns the recorded events and forgets them. */
	pullEvents(): DomainEvent[] {
		return this.#events.splice(0);
	}
}

/** Write port of the Course aggregate. Throws AuthorNotFoundError / CourseAlreadyExistsError. */
export interface CourseRepository {
	save(ctx: Context, course: Course): Promise<void>;
}
