import { context, trace } from "@opentelemetry/api";
import { type FieldNode, type GraphQLError, Kind, type OperationDefinitionNode, getOperationAST } from "graphql";
import type { Plugin } from "graphql-yoga";
import { INTERNAL, durationHistogram, failIfInternal } from "./observe.ts";
import type { Telemetry } from "./types.ts";

/**
 * One span and one duration sample per GraphQL operation. Labels are the operation type, the root field and the
 * outcome only: the document, variables and client-chosen operation name never become metric labels.
 * shortcut: subscriptions are not timed and documents rejected by parse or validation never reach execute, so they
 * are not counted; upgrade when rejected documents need their own signal.
 */
export function graphqlTelemetry(telemetry: Telemetry): Plugin {
	const duration = durationHistogram(
		telemetry,
		"graphql.server.operation.duration",
		"Duration of GraphQL operations by type, root field and outcome.",
	);
	return {
		onExecute({ args, executeFn, setExecuteFn }) {
			const operation = getOperationAST(args.document, args.operationName);
			if (!operation || operation.operation === "subscription") return;

			const rootField = rootFieldOf(operation);
			const labels = { "graphql.operation.type": operation.operation, "graphql.root_field": rootField };
			const clientName = operation.name?.value;
			const spanAttributes = clientName ? { ...labels, "graphql.operation.name": clientName } : labels;

			setExecuteFn(async (execArgs) => {
				const span = telemetry.tracer.startSpan(`graphql ${operation.operation} ${rootField}`, {
					attributes: spanAttributes,
				});
				const started = performance.now();
				let outcome = "ok";
				let failure: unknown;
				try {
					const result = await context.with(trace.setSpan(context.active(), span), () => executeFn(execArgs));
					const error = "errors" in result ? result.errors?.[0] : undefined;
					if (error) {
						failure = error;
						outcome = outcomeOf(error);
					}
					return result;
				} catch (error) {
					failure = error;
					outcome = INTERNAL;
					throw error;
				} finally {
					span.setAttribute("app.outcome", outcome);
					failIfInternal(span, outcome, failure);
					duration.record((performance.now() - started) / 1000, { ...labels, "app.outcome": outcome });
					span.end();
				}
			});
		},
	};
}

function rootFieldOf(operation: OperationDefinitionNode): string {
	const field = operation.selectionSet.selections.find((s): s is FieldNode => s.kind === Kind.FIELD);
	return field?.name.value ?? "";
}

/** The presenter sets `extensions.code` from the shared error taxonomy; an unclassified error is internal. */
function outcomeOf(error: GraphQLError): string {
	const code = error.extensions["code"];
	return typeof code === "string" ? code.toLowerCase() : INTERNAL;
}
