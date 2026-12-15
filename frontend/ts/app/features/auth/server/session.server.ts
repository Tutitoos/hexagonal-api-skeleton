import { createCookieSessionStorage } from "react-router";
import { getEnv } from "@/lib/env.server";

function storage() {
	const env = getEnv();
	return createCookieSessionStorage<{ userId: string }>({
		cookie: {
			name: "__session",
			httpOnly: true,
			sameSite: "lax",
			secure: env.appEnv === "production",
			path: "/",
			secrets: [env.sessionSecret],
		},
	});
}

/** Only the user id is stored: role and email are re-read from the directory on every request. */
export async function readUserId(request: Request): Promise<string | undefined> {
	const session = await storage().getSession(request.headers.get("Cookie"));
	return session.get("userId");
}

export async function createSessionCookie(userId: string): Promise<string> {
	const store = storage();
	const session = await store.getSession();
	session.set("userId", userId);
	return store.commitSession(session);
}

export async function destroySessionCookie(request: Request): Promise<string> {
	const store = storage();
	return store.destroySession(await store.getSession(request.headers.get("Cookie")));
}
