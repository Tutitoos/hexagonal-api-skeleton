import { describe, expect, it, vi } from "vitest";
import { UnauthenticatedError, type Principal } from "@/features/auth";
import { createCourse, listCourses } from "../../server/courses.server";
import type { Course, CourseStore } from "../../types/course-types";

const admin: Principal = { id: "u-admin", email: "admin@example.com", role: "admin" };
const author: Principal = { id: "u-author", email: "author@example.com", role: "author" };
const reader: Principal = { id: "u-reader", email: "reader@example.com", role: "reader" };

function fakeStore() {
	const added: Course[] = [];
	const store: CourseStore = {
		list: vi.fn(async () => [...added]),
		add: vi.fn(async (course) => {
			added.push(course);
		}),
	};
	return { store, added };
}

describe("createCourse authorization", () => {
	it("rejects anonymous callers before touching the store", async () => {
		const { store } = fakeStore();
		await expect(createCourse({ courses: store }, undefined, { title: "Go" })).rejects.toBeInstanceOf(
			UnauthenticatedError,
		);
		expect(store.add).not.toHaveBeenCalled();
	});

	it("denies readers and never reaches the store, even with valid input", async () => {
		const { store } = fakeStore();
		expect(await createCourse({ courses: store }, reader, { title: "Go" })).toEqual({ ok: false, code: "FORBIDDEN" });
		expect(store.add).not.toHaveBeenCalled();
	});

	it.each([admin, author])("lets $role create a course owned by the caller", async (principal) => {
		const { store, added } = fakeStore();
		const result = await createCourse({ courses: store }, principal, { title: "  Go basics  " });
		expect(result.ok).toBe(true);
		expect(added).toHaveLength(1);
		expect(added[0]).toMatchObject({ title: "Go basics", authorId: principal.id });
	});

	it("ignores id and authorId sent by the client", async () => {
		const { store, added } = fakeStore();
		await createCourse({ courses: store }, author, { title: "Go", id: "client-chosen", authorId: "u-admin" });
		expect(added[0]?.id).not.toBe("client-chosen");
		expect(added[0]?.authorId).toBe("u-author");
	});

	it.each([
		[{}, "TITLE_REQUIRED"],
		[{ title: "   " }, "TITLE_REQUIRED"],
		[{ title: "x".repeat(121) }, "TITLE_TOO_LONG"],
	])("rejects invalid input %j with %s", async (raw, code) => {
		const { store } = fakeStore();
		expect(await createCourse({ courses: store }, author, raw)).toEqual({ ok: false, code });
		expect(store.add).not.toHaveBeenCalled();
	});
});

describe("listCourses", () => {
	it("requires an authenticated caller", async () => {
		const { store } = fakeStore();
		await expect(listCourses({ courses: store }, undefined)).rejects.toBeInstanceOf(UnauthenticatedError);
		expect(store.list).not.toHaveBeenCalled();
	});

	it("lists for any authenticated role", async () => {
		const { store } = fakeStore();
		await createCourse({ courses: store }, admin, { title: "Go" });
		expect(await listCourses({ courses: store }, reader)).toHaveLength(1);
	});
});
