// Helpers shared by tests only. Production code never imports this folder.
import type { Clock, IdGenerator } from "../kit/clock.ts";
import { newContext, type Context } from "../kit/context.ts";

export const ADMIN_ID = "00000000-0000-4000-8000-000000000001";
export const AUTHOR_ID = "11111111-1111-4111-8111-111111111111";
export const OTHER_AUTHOR_ID = "22222222-2222-4222-8222-222222222222";
export const COURSE_ID = "33333333-3333-4333-8333-333333333333";

export const as = (subject: string, ...roles: string[]): Context => newContext({ subject, roles });
export const anonymous = (): Context => newContext();

export const fixedClock = (at = new Date("2026-01-02T03:04:05.000Z")): Clock => ({ now: () => at });

export function sequentialIds(prefix = "event"): IdGenerator {
	let n = 0;
	return { next: () => `${prefix}-${++n}` };
}

/** Rejects with the thrown value so a test can assert on its class. */
export async function rejection(work: Promise<unknown>): Promise<unknown> {
	try {
		await work;
	} catch (error) {
		return error;
	}
	throw new Error("expected the promise to reject");
}
