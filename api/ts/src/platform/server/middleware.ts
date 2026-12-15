import { createMiddleware } from "hono/factory";
import type { ErrorHandler } from "hono";
import type { Logger } from "pino";
import { type Context, newContext, type Principal } from "../../kit/context.ts";

/** Turns a bearer token into a Principal. `JwtService` satisfies it. */
export interface TokenVerifier {
	verify(token: string): Promise<Principal>;
}

export type AppEnv = { Variables: { ctx: Context } };

const BEARER = "Bearer ";

/** One line per request: no headers, no bodies. */
export const logging = (logger: Logger) =>
	createMiddleware<AppEnv>(async (c, next) => {
		const start = performance.now();
		await next();
		logger.info(
			{
				method: c.req.method,
				path: c.req.path,
				status: c.res.status,
				durationMs: Math.round(performance.now() - start),
			},
			"http request",
		);
	});

/** Last resort for thrown errors: the cause is logged, the caller gets a generic body. */
export const recovery =
	(logger: Logger): ErrorHandler =>
	(error, c) => {
		logger.error({ err: error, method: c.req.method, path: c.req.path }, "request failed");
		return c.text("internal error", 500);
	};

/**
 * Authenticates only. No header: an anonymous Context. A valid Bearer token: a Context with the Principal.
 * A malformed or invalid token: 401 right away, with no business body. Authorization is the handlers' job.
 */
export const authn = (verifier: TokenVerifier, logger: Logger) =>
	createMiddleware<AppEnv>(async (c, next) => {
		const header = c.req.header("Authorization");
		if (!header) {
			c.set("ctx", newContext(undefined, c.req.raw.signal));
			return next();
		}
		const token = header.startsWith(BEARER) ? header.slice(BEARER.length) : "";
		try {
			const principal = await verifier.verify(token);
			c.set("ctx", newContext(principal, c.req.raw.signal));
		} catch {
			logger.warn("token rejected");
			return c.body(null, 401, { "WWW-Authenticate": 'Bearer error="invalid_token"' });
		}
		return next();
	});
