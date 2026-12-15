import { isSpanContextValid, trace } from "@opentelemetry/api";

/** pino `mixin`: stamps `trace_id` and `span_id` on every record written inside an active span. */
export function traceLogMixin(): Record<string, string> {
	const spanContext = trace.getActiveSpan()?.spanContext();
	return spanContext && isSpanContextValid(spanContext)
		? { trace_id: spanContext.traceId, span_id: spanContext.spanId }
		: {};
}
