import { loginSchema } from "../schemas/login-schema";
import type { Principal, UserDirectory } from "../types/auth-types";
import { createSessionCookie, readUserId } from "./session.server";

/** Resolves the caller from the session cookie. Undefined means anonymous (or a user that no longer exists). */
export async function getPrincipal(users: UserDirectory, request: Request): Promise<Principal | undefined> {
	const userId = await readUserId(request);
	return userId ? users.byId(userId) : undefined;
}

export type SignInResult = { ok: true; cookie: string } | { ok: false };

/** Allowlist-validated input only; the same answer for an unknown user and a wrong password. */
export async function signIn(users: UserDirectory, raw: unknown): Promise<SignInResult> {
	const parsed = loginSchema.safeParse(raw);
	if (!parsed.success) return { ok: false };
	const principal = await users.verify(parsed.data.email, parsed.data.password);
	if (!principal) return { ok: false };
	return { ok: true, cookie: await createSessionCookie(principal.id) };
}
