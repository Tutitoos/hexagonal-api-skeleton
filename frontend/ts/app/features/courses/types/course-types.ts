export type Course = { id: string; title: string; authorId: string };

/** Port for course storage. The in-memory adapter is test-mode only (lib/services). */
export type CourseStore = {
	list(): Promise<Course[]>;
	add(course: Course): Promise<void>;
};

export type CourseErrorCode = "TITLE_REQUIRED" | "TITLE_TOO_LONG" | "FORBIDDEN";

export type CreateCourseResult = { ok: true; id: string } | { ok: false; code: CourseErrorCode };
