import type { Principal, Role } from "../types/auth-types";

export class UnauthenticatedError extends Error {
	constructor() {
		super("Authentication required");
		this.name = "UnauthenticatedError";
	}
}

/** First line of every server operation: no principal, no work. */
export function requireAuthenticated(principal: Principal | undefined): Principal {
	if (!principal) throw new UnauthenticatedError();
	return principal;
}

export function hasRole(principal: Principal, ...roles: Role[]): boolean {
	return roles.includes(principal.role);
}
