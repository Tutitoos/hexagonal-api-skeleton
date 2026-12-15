import { describe, expect, it, vi } from "vitest";
import type { Course, CourseRepository } from "../domain/index.ts";
import { InvalidArgumentError } from "../domain/index.ts";
import { ForbiddenError, UnauthenticatedError } from "../kit/auth.ts";
import type { EventPublisher } from "../kit/event.ts";
import type { Transactor } from "../kit/transaction.ts";
import {
	ADMIN_ID,
	AUTHOR_ID,
	COURSE_ID,
	OTHER_AUTHOR_ID,
	anonymous,
	as,
	fixedClock,
	rejection,
	sequentialIds,
} from "../testing/index.ts";
import { CourseService, CreateCourseHandler, createCourseCommand } from "./index.ts";

function setup() {
	const save = vi.fn<CourseRepository["save"]>().mockResolvedValue();
	const publish = vi.fn<EventPublisher["publish"]>().mockResolvedValue();
	const runInTransaction = vi.fn(async (ctx, work) => work(ctx));
	const transactor: Transactor = { do: runInTransaction };
	const service = new CourseService({
		courses: { save },
		publisher: { publish },
		transactor,
		clock: fixedClock(),
		ids: sequentialIds(),
	});
	return { save, publish, runInTransaction, handler: new CreateCourseHandler(service) };
}

const command = (author = AUTHOR_ID) => createCourseCommand(COURSE_ID, "Hexagonal", "4h", author);

describe("create course: authorization policy", () => {
	it.each([
		["anonymous", anonymous(), UnauthenticatedError],
		["authenticated without a role", as(AUTHOR_ID), ForbiddenError],
		["unknown role", as(AUTHOR_ID, "reader"), ForbiddenError],
		["author creating for another author", as(OTHER_AUTHOR_ID, "author"), ForbiddenError],
	])("denies %s before touching any port", async (_name, ctx, error) => {
		const { handler, save, publish, runInTransaction } = setup();

		expect(await rejection(handler.handle(ctx, command()))).toBeInstanceOf(error);

		expect(runInTransaction).not.toHaveBeenCalled();
		expect(save).not.toHaveBeenCalled();
		expect(publish).not.toHaveBeenCalled();
	});

	it("denies before validating the input", async () => {
		const { handler } = setup();
		const bad = createCourseCommand("not-a-uuid", "", "", "x");
		expect(await rejection(handler.handle(as(AUTHOR_ID), bad))).toBeInstanceOf(ForbiddenError);
	});

	it.each([
		["an author for themselves", as(AUTHOR_ID.toUpperCase(), "author")],
		["an admin for anyone", as(ADMIN_ID, "admin")],
	])("allows %s", async (_name, ctx) => {
		const { handler, save } = setup();
		await handler.handle(ctx, command());
		expect(save).toHaveBeenCalledOnce();
	});
});

describe("create course: service", () => {
	it("saves the course and publishes its event inside one transaction", async () => {
		const { handler, save, publish, runInTransaction } = setup();

		await handler.handle(as(ADMIN_ID, "admin"), command());

		expect(runInTransaction).toHaveBeenCalledOnce();
		const saved = save.mock.calls[0]?.[1] as Course;
		expect(saved.name).toBe("Hexagonal");
		const events = publish.mock.calls[0]?.[1];
		expect(events).toHaveLength(1);
		expect(events?.[0]).toMatchObject({
			type: "course.created",
			id: "event-1",
			occurredOn: new Date("2026-01-02T03:04:05.000Z"),
		});
	});

	it("does not publish when the save fails", async () => {
		const { handler, save, publish } = setup();
		save.mockRejectedValue(new Error("db down"));

		await rejection(handler.handle(as(ADMIN_ID, "admin"), command()));

		expect(publish).not.toHaveBeenCalled();
	});

	it("rejects an invalid course without opening a transaction", async () => {
		const { handler, runInTransaction } = setup();

		const error = await rejection(
			handler.handle(as(ADMIN_ID, "admin"), createCourseCommand(COURSE_ID, " ", "4h", AUTHOR_ID)),
		);

		expect(error).toBeInstanceOf(InvalidArgumentError);
		expect(runInTransaction).not.toHaveBeenCalled();
	});
});
