// JWT verification (and issuing, for dev tools and tests). Only this package knows the token library.
// shortcut: HS256 with one shared secret. When an external IdP signs tokens, move to RS256/ES256 + JWKS.
import { jwtVerify, SignJWT } from "jose";
import type { Principal } from "../../kit/context.ts";

export const MIN_SECRET_BYTES = 32;

export class InvalidTokenError extends Error {
	override name = "InvalidTokenError";
	constructor(options?: ErrorOptions) {
		super("invalid or expired token", options);
	}
}

export interface JwtConfig {
	readonly secret: string;
	readonly issuer: string;
	readonly audience: string;
}

export class JwtService {
	readonly #key: Uint8Array;
	readonly #issuer: string;
	readonly #audience: string;

	constructor(config: JwtConfig) {
		const key = new TextEncoder().encode(config.secret);
		if (key.length < MIN_SECRET_BYTES) throw new Error(`JWT secret must be at least ${MIN_SECRET_BYTES} bytes`);
		this.#key = key;
		this.#issuer = config.issuer;
		this.#audience = config.audience;
	}

	/** HS256 only; `exp` and `sub` are mandatory; issuer and audience must match. */
	async verify(token: string): Promise<Principal> {
		try {
			const { payload } = await jwtVerify(token, this.#key, {
				algorithms: ["HS256"],
				issuer: this.#issuer,
				audience: this.#audience,
				requiredClaims: ["exp", "sub"],
			});
			const roles = Array.isArray(payload["roles"]) ? payload["roles"].filter((r) => typeof r === "string") : [];
			return { subject: String(payload.sub), roles };
		} catch (error) {
			throw new InvalidTokenError({ cause: error });
		}
	}

	async sign(subject: string, roles: readonly string[], ttlSeconds = 3600): Promise<string> {
		return new SignJWT({ roles: [...roles] })
			.setProtectedHeader({ alg: "HS256" })
			.setSubject(subject)
			.setIssuer(this.#issuer)
			.setAudience(this.#audience)
			.setIssuedAt()
			.setExpirationTime(`${ttlSeconds}s`)
			.sign(this.#key);
	}
}
