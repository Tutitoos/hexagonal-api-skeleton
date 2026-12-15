// Same graphql instance as graphql-yoga (see errors.ts).
import {
	type GraphQLError,
	NoSchemaIntrospectionCustomRule,
	specifiedRules,
	type ValidationRule,
} from "graphql/index.js";
import { createSchema, createYoga, type Plugin } from "graphql-yoga";
import type { Logger } from "pino";
import type { CommandBus } from "../../kit/command.ts";
import type { Context } from "../../kit/context.ts";
import type { QueryBus } from "../../kit/query.ts";
import { createAuthorLoader, type AuthorLoader } from "./dataloader.ts";
import type { GraphqlContext } from "./context.ts";
import { createErrorPresenter } from "./errors.ts";
import { complexityRule, depthRule } from "./limits.ts";
import { createResolvers } from "./resolvers.ts";
import { typeDefs } from "./sdl.ts";
import { Code } from "../errcode/index.ts";

const MAX_BODY_BYTES = 1024 * 1024;
const DEFAULT_COMPLEXITY_LIMIT = 300;
const DEFAULT_DEPTH_LIMIT = 8;
const DEFAULT_REQUEST_TIMEOUT_MS = 10_000;

export interface GraphqlDeps {
	readonly commandBus: CommandBus;
	readonly queryBus: QueryBus;
	readonly logger: Logger;
	/** Only "local" serves introspection and field suggestions. */
	readonly env: string;
	readonly complexityLimit?: number;
	readonly depthLimit?: number;
	readonly requestTimeoutMs?: number;
	/** Envelop plugins, e.g. telemetry, added by the composition root. */
	readonly plugins?: Plugin[];
}

/** Answers one GraphQL HTTP request for a caller already authenticated by the server. */
export type GraphqlHandler = (request: Request, ctx: Context) => Promise<Response>;

export function createGraphqlHandler(deps: GraphqlDeps): GraphqlHandler {
	const local = deps.env === "local";
	const errors = createErrorPresenter(deps.logger);
	const rules: ValidationRule[] = [
		complexityRule(deps.complexityLimit ?? DEFAULT_COMPLEXITY_LIMIT),
		depthRule(deps.depthLimit ?? DEFAULT_DEPTH_LIMIT),
		...(local ? [] : [NoSchemaIntrospectionCustomRule]),
	];
	const yoga = createYoga<{ ctx: Context }, { authors: AuthorLoader }>({
		schema: createSchema<GraphqlContext>({
			typeDefs,
			resolvers: createResolvers(deps.commandBus, deps.queryBus),
		}),
		context: ({ ctx }) => ({ authors: createAuthorLoader(deps.queryBus, ctx) }),
		maskedErrors: { maskError: errors.maskError, errorMessage: "internal error" },
		logging: false, // the presenter logs each internal error once
		graphiql: false,
		landingPage: false,
		maxRequestBodySize: MAX_BODY_BYTES,
		plugins: [validation(rules, (error) => errors.badUserInput(error, local)), ...(deps.plugins ?? [])],
	});

	const timeoutMs = deps.requestTimeoutMs ?? DEFAULT_REQUEST_TIMEOUT_MS;
	return async (request, ctx) => {
		const deadline = new AbortController();
		const signal = AbortSignal.any([ctx.signal, deadline.signal]);
		let timer: NodeJS.Timeout | undefined;
		const timedOut = new Promise<Response>((resolve) => {
			timer = setTimeout(() => {
				deps.logger.warn({ timeoutMs }, "graphql request timed out");
				deadline.abort();
				resolve(Response.json(INTERNAL_ERROR, { status: 504 }));
			}, timeoutMs);
		});
		try {
			return await Promise.race([yoga.fetch(request, { ctx: { ...ctx, signal } }), timedOut]);
		} finally {
			clearTimeout(timer);
		}
	};
}

const INTERNAL_ERROR = { errors: [{ message: "internal error", extensions: { code: Code.Internal } }] };

// Runs the extra rules next to the standard ones, and tags every validation error it returns.
function validation(rules: readonly ValidationRule[], present: (error: GraphQLError) => GraphQLError): Plugin {
	return {
		onValidate({ validateFn, setValidationFn }) {
			setValidationFn((schema, documentAST, given = specifiedRules, options, typeInfo) =>
				validateFn(schema, documentAST, [...given, ...rules], options, typeInfo).map(present),
			);
		},
	};
}
