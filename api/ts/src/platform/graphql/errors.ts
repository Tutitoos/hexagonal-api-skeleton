// The one place where errors become GraphQL errors: every error in a response carries a stable `extensions.code`.
// graphql-yoga loads graphql's CJS entry; the bare specifier resolves elsewhere under vitest, and two instances break instanceof.
import { GraphQLError } from "graphql/index.js";
import type { Logger } from "pino";
import { Code, type ErrorCode, codeOf, publicMessage } from "../errcode/index.ts";

// graphql-js appends "Did you mean ..." to validation messages, which leaks the schema outside local.
const DID_YOU_MEAN = / Did you mean .*$/s;

export interface ErrorPresenter {
	/** yoga `maskedErrors.maskError`: called once per execution error. */
	maskError(error: unknown, message: string, isDev?: boolean, context?: { readonly request?: Request }): GraphQLError;
	/** Tags a parse or validation error. Suggestions are kept only when `suggestions` is true. */
	badUserInput(error: GraphQLError, suggestions: boolean): GraphQLError;
}

export function createErrorPresenter(logger: Logger): ErrorPresenter {
	return {
		maskError(error, _message, _isDev, context) {
			// A GraphQL error with no original error was raised before any resolver ran: it is the caller's input.
			if (error instanceof GraphQLError && !error.originalError) {
				return withCode(error, Code.BadUserInput, error.message);
			}
			const cause = error instanceof GraphQLError ? error.originalError : error;
			const code = codeOf(cause);
			if (code !== Code.Internal) return withCode(error, code, publicMessage(cause));
			logger.error({ err: cause, requestId: context?.request?.headers.get("x-request-id") }, "graphql internal error");
			return withCode(error, Code.Internal, "internal error");
		},
		badUserInput(error, suggestions) {
			return withCode(error, Code.BadUserInput, suggestions ? error.message : error.message.replace(DID_YOU_MEAN, ""));
		},
	};
}

function withCode(error: unknown, code: ErrorCode, message: string): GraphQLError {
	const source = error instanceof GraphQLError ? error : undefined;
	return new GraphQLError(message, {
		nodes: source?.nodes ?? null,
		source: source?.source ?? null,
		positions: source?.positions ?? null,
		path: source?.path ?? null,
		extensions: { code },
	});
}
