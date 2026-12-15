import { requireAuthenticated, type Principal } from "@/features/auth";
import { canCreateCourse } from "../domain/course-policy";
import { createCourseSchema } from "../schemas/course-schema";
import type { Course, CourseStore, CreateCourseResult } from "../types/course-types";

type Deps = { courses: CourseStore };

export async function listCourses(deps: Deps, principal: Principal | undefined): Promise<Course[]> {
	requireAuthenticated(principal);
	return deps.courses.list();
}

/**
 * Policy first, then validation, then the write. Only `parsed.data` reaches the store; the author is the
 * caller, never a field of the request.
 */
export async function createCourse(
	deps: Deps,
	principal: Principal | undefined,
	raw: unknown,
): Promise<CreateCourseResult> {
	const caller = requireAuthenticated(principal);
	if (!canCreateCourse(caller)) return { ok: false, code: "FORBIDDEN" };
	const parsed = createCourseSchema.safeParse(raw);
	if (!parsed.success) {
		// Only our own codes reach the UI; a type error from zod (missing field) is also "required".
		return {
			ok: false,
			code: parsed.error.issues[0]?.message === "TITLE_TOO_LONG" ? "TITLE_TOO_LONG" : "TITLE_REQUIRED",
		};
	}
	const course: Course = { id: crypto.randomUUID(), title: parsed.data.title, authorId: caller.id };
	await deps.courses.add(course);
	return { ok: true, id: course.id };
}
