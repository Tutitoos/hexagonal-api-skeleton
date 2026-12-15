import { SpanKind, SpanStatusCode, type TextMapGetter, context, trace } from "@opentelemetry/api";
import type { MiddlewareHandler } from "hono";
import { routePath } from "hono/route";
import type { Telemetry } from "./types.ts";

const headerGetter: TextMapGetter<Headers> = {
	get: (carrier, key) => carrier.get(key) ?? undefined,
	keys: (carrier) => [...carrier.keys()],
};

/**
 * One server span per request, continuing the caller's W3C trace. Everything the request runs (GraphQL, buses,
 * storage) becomes a child of this span through the active context. `/health` is not traced.
 */
export function httpTelemetry(telemetry: Telemetry): MiddlewareHandler {
	return async (c, next) => {
		if (c.req.path === "/health") return next();

		const parent = telemetry.propagator.extract(context.active(), c.req.raw.headers, headerGetter);
		const method = c.req.method;
		const span = telemetry.tracer.startSpan(
			method,
			{ kind: SpanKind.SERVER, attributes: { "http.request.method": method } },
			parent,
		);
		try {
			await context.with(trace.setSpan(parent, span), next);
		} finally {
			// The matched route is only known once the handler ran; the raw path would leak ids into the trace.
			const route = routePath(c, -1);
			const status = c.res.status;
			span.updateName(`${method} ${route}`);
			span.setAttributes({ "http.route": route, "http.response.status_code": status });
			if (status >= 500) span.setStatus({ code: SpanStatusCode.ERROR });
			span.end();
		}
	};
}
