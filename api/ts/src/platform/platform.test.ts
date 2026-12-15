import { SignJWT } from "jose";
import { describe, expect, it } from "vitest";
import { AuthorAlreadyExistsError, CourseNotFoundError, EmptyCourseNameError } from "../domain/index.ts";
import { ForbiddenError, UnauthenticatedError } from "../kit/auth.ts";
import type { DomainEvent } from "../kit/event.ts";
import { anonymous, rejection } from "../testing/index.ts";
import { JwtService, InvalidTokenError } from "./auth/jwt.ts";
import { InMemoryCommandBus, InMemoryEventBus, InMemoryQueryBus } from "./bus/inmemory.ts";
import { Code, codeOf, publicMessage } from "./errcode/index.ts";

describe("errcode", () => {
	it.each([
		[new UnauthenticatedError(), Code.Unauthenticated],
		[new ForbiddenError(), Code.Forbidden],
		[new EmptyCourseNameError(), Code.BadUserInput],
		[new CourseNotFoundError(), Code.NotFound],
		[new AuthorAlreadyExistsError(), Code.Conflict],
		[new Error("connection refused 10.0.0.5:5432"), Code.Internal],
		["a string", Code.Internal],
	])("classifies %s", (error, code) => {
		expect(codeOf(error)).toBe(code);
	});

	it("shows business messages and hides everything else", () => {
		expect(publicMessage(new CourseNotFoundError())).toBe("course not found");
		expect(publicMessage(new Error("password authentication failed for user app"))).toBe("internal error");
	});
});

describe("buses", () => {
	const event = (type: string): DomainEvent => ({ type, id: "1", occurredOn: new Date(0), aggregateId: "a" });

	it("fail loudly when nothing handles a message", async () => {
		expect(await rejection(new InMemoryCommandBus().dispatch(anonymous(), { type: "x" }))).toBeInstanceOf(Error);
		expect(await rejection(new InMemoryQueryBus().ask(anonymous(), { type: "x" }))).toBeInstanceOf(Error);
	});

	it("refuse a second handler for the same type", () => {
		const bus = new InMemoryCommandBus();
		bus.register("x", { handle: async () => {} });
		expect(() => bus.register("x", { handle: async () => {} })).toThrow(/already has a handler/);
	});

	it("deliver each event to every subscriber and rethrow the first failure after all ran", async () => {
		const bus = new InMemoryEventBus();
		const seen: string[] = [];
		bus.subscribe("a", {
			handle: async () => {
				seen.push("first");
				throw new Error("boom");
			},
		});
		bus.subscribe("a", {
			handle: async () => {
				seen.push("second");
			},
		});

		expect((await rejection(bus.publish(anonymous(), [event("a")]))) as Error).toMatchObject({ message: "boom" });
		expect(seen).toEqual(["first", "second"]);
		await bus.publish(anonymous(), [event("unsubscribed")]);
	});
});

describe("JwtService", () => {
	const secret = "0123456789abcdef0123456789abcdef";
	const config = { secret, issuer: "issuer", audience: "audience" };
	const service = new JwtService(config);
	const key = (value: string) => new TextEncoder().encode(value);
	const claims = (
		overrides: {
			secret?: string;
			issuer?: string;
			audience?: string;
			exp?: string | number | undefined;
			sub?: string | undefined;
			alg?: string;
		} = {},
	) => {
		const jwt = new SignJWT({ roles: ["admin"] }).setProtectedHeader({ alg: overrides.alg ?? "HS256" });
		if (overrides.sub !== undefined || !("sub" in overrides)) jwt.setSubject(overrides.sub ?? "user-1");
		jwt.setIssuer(overrides.issuer ?? "issuer").setAudience(overrides.audience ?? "audience");
		if (overrides.exp !== undefined || !("exp" in overrides)) jwt.setExpirationTime(overrides.exp ?? "1h");
		return jwt.sign(key(overrides.secret ?? secret));
	};

	it("round-trips a token into a principal", async () => {
		expect(await service.verify(await service.sign("user-1", ["admin", "author"]))).toEqual({
			subject: "user-1",
			roles: ["admin", "author"],
		});
	});

	it.each([
		["expired", () => claims({ exp: Math.floor(Date.now() / 1000) - 60 })],
		["without exp", () => claims({ exp: undefined })],
		["without sub", () => claims({ sub: undefined })],
		["signed with another secret", () => claims({ secret: "ffffffffffffffffffffffffffffffff" })],
		["from another issuer", () => claims({ issuer: "evil" })],
		["for another audience", () => claims({ audience: "evil" })],
		["with another HMAC algorithm", () => claims({ alg: "HS512" })],
		[
			"with alg none",
			async () =>
				`${btoa('{"alg":"none"}')}.${btoa('{"sub":"x","exp":9999999999,"iss":"issuer","aud":"audience","roles":["admin"]}')}.`.replaceAll(
					"=",
					"",
				),
		],
		[
			"with a tampered payload",
			async () => {
				const [head, , sig] = (await claims()).split(".");
				return `${head}.${btoa('{"sub":"user-1","roles":["admin"],"exp":9999999999,"iss":"issuer","aud":"audience"}').replaceAll("=", "")}.${sig}`;
			},
		],
		["that is not a token", async () => "garbage"],
	])("rejects a token %s", async (_name, make) => {
		expect(await rejection(service.verify(await make()))).toBeInstanceOf(InvalidTokenError);
	});

	it("ignores a roles claim that is not a list of strings", async () => {
		const token = await new SignJWT({ roles: "admin" })
			.setProtectedHeader({ alg: "HS256" })
			.setSubject("u")
			.setIssuer("issuer")
			.setAudience("audience")
			.setExpirationTime("1h")
			.sign(key(secret));
		expect((await service.verify(token)).roles).toEqual([]);
	});

	it("refuses a secret shorter than 32 bytes", () => {
		expect(() => new JwtService({ ...config, secret: "short" })).toThrow(/at least 32 bytes/);
	});
});
