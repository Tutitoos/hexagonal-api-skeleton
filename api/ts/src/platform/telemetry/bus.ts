import { type Histogram, context, trace } from "@opentelemetry/api";
import type { Command, CommandBus } from "../../kit/command.ts";
import type { Context } from "../../kit/context.ts";
import type { Query, QueryBus } from "../../kit/query.ts";
import { codeOf } from "../errcode/index.ts";
import { durationHistogram, failIfInternal } from "./observe.ts";
import type { Telemetry } from "./types.ts";

/** Decorates a command bus with one span and one duration sample per dispatched command. */
export function instrumentCommandBus(bus: CommandBus, telemetry: Telemetry): CommandBus {
	const duration = durationHistogram(telemetry, "app.command.duration", "Duration of commands by type and outcome.");
	return {
		dispatch(ctx: Context, command: Command): Promise<void> {
			return observe(telemetry, duration, "command", command.type, () => bus.dispatch(ctx, command));
		},
	};
}

/** Decorates a query bus with one span and one duration sample per asked query. */
export function instrumentQueryBus(bus: QueryBus, telemetry: Telemetry): QueryBus {
	const duration = durationHistogram(telemetry, "app.query.duration", "Duration of queries by type and outcome.");
	return {
		ask<R>(ctx: Context, query: Query<R>): Promise<R> {
			return observe(telemetry, duration, "query", query.type, () => bus.ask(ctx, query));
		},
	};
}

async function observe<T>(
	telemetry: Telemetry,
	duration: Histogram,
	kind: "command" | "query",
	type: string,
	work: () => Promise<T>,
): Promise<T> {
	const labels = { [`app.${kind}.type`]: type };
	const span = telemetry.tracer.startSpan(`app.${kind} ${type}`, { attributes: labels });
	const started = performance.now();
	let outcome = "ok";
	let failure: unknown;
	try {
		return await context.with(trace.setSpan(context.active(), span), work);
	} catch (error) {
		failure = error;
		outcome = codeOf(error).toLowerCase();
		throw error;
	} finally {
		span.setAttribute("app.outcome", outcome);
		failIfInternal(span, outcome, failure);
		duration.record((performance.now() - started) / 1000, { ...labels, "app.outcome": outcome });
		span.end();
	}
}
