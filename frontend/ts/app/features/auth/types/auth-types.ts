export type Role = "admin" | "author" | "reader";

export type Principal = { id: string; email: string; role: Role };

/** Port for the identity source. The in-memory adapter is test-mode only (lib/services). */
export type UserDirectory = {
	verify(email: string, password: string): Promise<Principal | undefined>;
	byId(id: string): Promise<Principal | undefined>;
};
