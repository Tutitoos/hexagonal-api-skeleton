/** The authenticated caller. Built by the JWT adapter; application code only reads it. */
export interface Principal {
	readonly subject: string;
	readonly roles: readonly string[];
}

/** Request-scoped data every use case receives first. It carries no transport or database types. */
export interface Context {
	readonly principal: Principal | undefined;
	readonly signal: AbortSignal;
}

export function newContext(principal?: Principal, signal: AbortSignal = new AbortController().signal): Context {
	return { principal, signal };
}
