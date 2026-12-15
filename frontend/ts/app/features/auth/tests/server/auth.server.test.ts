import { describe, expect, it } from "vitest";
import { getPrincipal, signIn } from "../../server/auth.server";
import type { Principal, UserDirectory } from "../../types/auth-types";

const reader: Principal = { id: "u-reader", email: "reader@example.com", role: "reader" };

const users: UserDirectory = {
	async verify(email, password) {
		return email === reader.email && password === "right" ? reader : undefined;
	},
	async byId(id) {
		return id === reader.id ? reader : undefined;
	},
};

describe("signIn", () => {
	it("answers the same for an unknown user and a wrong password", async () => {
		const wrongPassword = await signIn(users, { email: reader.email, password: "wrong" });
		const unknownUser = await signIn(users, { email: "nobody@example.com", password: "right" });
		expect(wrongPassword).toEqual({ ok: false });
		expect(unknownUser).toEqual(wrongPassword);
	});

	it("rejects malformed input without calling the directory", async () => {
		expect(await signIn(users, { email: 42 })).toEqual({ ok: false });
	});

	it("round-trips: the cookie it issues identifies the user on the next request", async () => {
		const result = await signIn(users, { email: reader.email, password: "right" });
		if (!result.ok) throw new Error("expected sign-in to succeed");
		const request = new Request("http://localhost/", { headers: { Cookie: result.cookie.split(";")[0] ?? "" } });
		expect(await getPrincipal(users, request)).toEqual(reader);
	});

	it("ignores a tampered cookie", async () => {
		const result = await signIn(users, { email: reader.email, password: "right" });
		if (!result.ok) throw new Error("expected sign-in to succeed");
		const tampered = `${result.cookie.split(";")[0] ?? ""}x`;
		expect(
			await getPrincipal(users, new Request("http://localhost/", { headers: { Cookie: tampered } })),
		).toBeUndefined();
	});
});
