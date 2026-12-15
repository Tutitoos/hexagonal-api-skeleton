import { describe, expect, it, vi } from "vitest";
import type { AuthorRepository } from "../domain/index.ts";
import { EmptyAuthorNameError } from "../domain/index.ts";
import { ForbiddenError, UnauthenticatedError } from "../kit/auth.ts";
import { ADMIN_ID, AUTHOR_ID, anonymous, as, rejection } from "../testing/index.ts";
import { AuthorService, RegisterAuthorHandler, registerAuthorCommand } from "./index.ts";

function setup() {
	const save = vi.fn<AuthorRepository["save"]>().mockResolvedValue();
	return { save, handler: new RegisterAuthorHandler(new AuthorService({ save })) };
}

describe("register author: authorization policy (admin only)", () => {
	it.each([
		["anonymous", anonymous(), UnauthenticatedError],
		["an author", as(AUTHOR_ID, "author"), ForbiddenError],
		["no role", as(AUTHOR_ID), ForbiddenError],
	])("denies %s without reaching the repository", async (_name, ctx, error) => {
		const { handler, save } = setup();
		expect(await rejection(handler.handle(ctx, registerAuthorCommand(AUTHOR_ID, "Ada")))).toBeInstanceOf(error);
		expect(save).not.toHaveBeenCalled();
	});

	it("lets an admin register an author", async () => {
		const { handler, save } = setup();
		await handler.handle(as(ADMIN_ID, "admin"), registerAuthorCommand(AUTHOR_ID, "Ada"));
		expect(save).toHaveBeenCalledOnce();
	});

	it("validates the input after the policy", async () => {
		const { handler, save } = setup();
		expect(
			await rejection(handler.handle(as(ADMIN_ID, "admin"), registerAuthorCommand(AUTHOR_ID, " "))),
		).toBeInstanceOf(EmptyAuthorNameError);
		expect(save).not.toHaveBeenCalled();
	});
});
