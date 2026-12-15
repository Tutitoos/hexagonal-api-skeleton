import { serve as nodeServe } from "@hono/node-server";
import type { Server } from "node:http";
import type { App } from "./app.ts";

export interface ServeOptions {
	readonly host: string;
	readonly port: number;
	/** After this, open connections are cut so shutdown cannot hang. */
	readonly shutdownTimeoutMs?: number;
}

export interface RunningServer {
	readonly url: string;
	/** Stops accepting connections and lets in-flight requests finish, up to the shutdown timeout. */
	close(): Promise<void>;
}

const HEADERS_TIMEOUT_MS = 5_000; // like Go's ReadHeaderTimeout: a slow header read is dropped
const REQUEST_TIMEOUT_MS = 30_000;

export function serve(app: App, options: ServeOptions): Promise<RunningServer> {
	return new Promise((resolve) => {
		const server = nodeServe(
			{
				fetch: app.fetch,
				hostname: options.host,
				port: options.port,
				serverOptions: { headersTimeout: HEADERS_TIMEOUT_MS, requestTimeout: REQUEST_TIMEOUT_MS },
			},
			(info) => {
				// Bracket IPv6 literals, as net.JoinHostPort does in Go.
				const host = info.address.includes(":") ? `[${info.address}]` : info.address;
				resolve({
					url: `http://${host}:${info.port}`,
					close: () => closeServer(server as Server, options.shutdownTimeoutMs ?? 10_000),
				});
			},
		);
	});
}

function closeServer(server: Server, timeoutMs: number): Promise<void> {
	return new Promise((resolve, reject) => {
		const force = setTimeout(() => server.closeAllConnections(), timeoutMs);
		server.close((error) => {
			clearTimeout(force);
			if (error) reject(error);
			else resolve();
		});
		server.closeIdleConnections();
	});
}
