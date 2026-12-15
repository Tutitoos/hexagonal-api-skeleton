import type { Context } from "../../kit/context.ts";

/** The MCP adapter's entry point. Injected, so the server does not depend on the MCP SDK. */
export type McpHandler = (request: Request, ctx: Context) => Promise<Response>;
