import { renderGraphiQL } from "graphql-yoga";
import { Hono, type MiddlewareHandler } from "hono";
import type { Logger } from "pino";
import type { GraphqlHandler } from "../graphql/index.ts";
import type { McpHandler } from "./mcp.ts";
import { type AppEnv, authn, logging, recovery, type TokenVerifier } from "./middleware.ts";

export interface AppDeps {
	/** Only "local" serves the playground. */
	readonly env: string;
	readonly logger: Logger;
	readonly graphql: GraphqlHandler;
	readonly tokens: TokenVerifier;
	/** Mounted at /mcp only when given. */
	readonly mcp?: McpHandler;
	/** Run before logging, e.g. telemetry added by the composition root. */
	readonly middleware?: MiddlewareHandler<AppEnv>[];
}

export type App = Hono<AppEnv>;

/** The only HTTP surface: /health, /graphql, optional /mcp and (local only) /playground. No REST business routes. */
export function createApp(deps: AppDeps): App {
	const app = new Hono<AppEnv>();
	app.onError(recovery(deps.logger));
	app.use(...(deps.middleware ?? []), logging(deps.logger));

	const authenticate = authn(deps.tokens, deps.logger);
	app.get("/health", (c) => c.json({ status: "ok" }));
	app.post("/graphql", authenticate, (c) => deps.graphql(c.req.raw, c.var.ctx));
	if (deps.env === "local") {
		app.get("/playground", (c) => c.html(renderGraphiQL({ endpoint: "/graphql" })));
	}
	if (deps.mcp) {
		const mcp = deps.mcp;
		app.all("/mcp", authenticate, (c) => mcp(c.req.raw, c.var.ctx));
	}
	return app;
}
