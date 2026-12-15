import type { Context, Principal } from "./context.ts";

export const Role = { Admin: "admin", Author: "author" } as const;

export class UnauthenticatedError extends Error {
	override name = "UnauthenticatedError";
	constructor() {
		super("authentication required");
	}
}

export class ForbiddenError extends Error {
	override name = "ForbiddenError";
	constructor() {
		super("forbidden");
	}
}

export function hasRole(principal: Principal, role: string): boolean {
	return principal.roles.includes(role);
}

/** First line of every command/query handler: no principal, no work. */
export function requirePrincipal(ctx: Context): Principal {
	if (!ctx.principal) throw new UnauthenticatedError();
	return ctx.principal;
}
