// The single error → code classification. The GraphQL presenter, the MCP adapter and the telemetry
// decorators all call `codeOf`, so a client and an operator always see the same category.
import { AlreadyExistsError, InvalidArgumentError, NotFoundError } from "../../domain/index.ts";
import { ForbiddenError, UnauthenticatedError } from "../../kit/auth.ts";

/** Stable, low-cardinality error categories: they appear in `errors[].extensions.code` and as metric attributes. */
export const Code = {
	BadUserInput: "BAD_USER_INPUT",
	NotFound: "NOT_FOUND",
	Conflict: "CONFLICT",
	Unauthenticated: "UNAUTHENTICATED",
	Forbidden: "FORBIDDEN",
	Internal: "INTERNAL",
} as const;
export type ErrorCode = (typeof Code)[keyof typeof Code];

/** Unknown errors are Internal. */
export function codeOf(error: unknown): ErrorCode {
	if (error instanceof UnauthenticatedError) return Code.Unauthenticated;
	if (error instanceof ForbiddenError) return Code.Forbidden;
	if (error instanceof InvalidArgumentError) return Code.BadUserInput;
	if (error instanceof NotFoundError) return Code.NotFound;
	if (error instanceof AlreadyExistsError) return Code.Conflict;
	return Code.Internal;
}

/** Message safe to show a client: business errors keep theirs, anything else is hidden. */
export function publicMessage(error: unknown): string {
	return codeOf(error) === Code.Internal || !(error instanceof Error) ? "internal error" : error.message;
}
