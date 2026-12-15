import type { DomainEvent } from "../kit/event.ts";

export const COURSE_CREATED = "course.created";

export interface CourseCreatedEvent extends DomainEvent {
	readonly type: typeof COURSE_CREATED;
	readonly courseId: string;
	readonly name: string;
	readonly authorId: string;
}

export function isCourseCreated(event: DomainEvent): event is CourseCreatedEvent {
	return event.type === COURSE_CREATED;
}
