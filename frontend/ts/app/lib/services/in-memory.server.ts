import type { Principal, UserDirectory } from "@/features/auth";
import type { Course, CourseStore } from "@/features/courses";

/** Test-mode adapters. Never used unless APP_TEST_MODE=1 and APP_ENV=local (see services.server.ts). */
export function createInMemoryUsers(): UserDirectory {
	const users: (Principal & { password: string })[] = [
		{ id: "u-admin", email: "admin@example.com", role: "admin", password: "admin-pass" },
		{ id: "u-author", email: "author@example.com", role: "author", password: "author-pass" },
		{ id: "u-reader", email: "reader@example.com", role: "reader", password: "reader-pass" },
	];
	return {
		async verify(email, password) {
			const user = users.find((candidate) => candidate.email === email && candidate.password === password);
			return user ? { id: user.id, email: user.email, role: user.role } : undefined;
		},
		async byId(id) {
			const user = users.find((candidate) => candidate.id === id);
			return user ? { id: user.id, email: user.email, role: user.role } : undefined;
		},
	};
}

export function createInMemoryCourses(): CourseStore {
	const courses: Course[] = [];
	return {
		async list() {
			return [...courses];
		},
		async add(course) {
			courses.push(course);
		},
	};
}
