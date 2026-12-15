// Configuration: one validated object read from APP_* environment variables. Defaults are safe for production;
// local conveniences (dev JWT secret, playground, introspection) need APP_ENV=local on purpose.
import { z } from "zod";

/** Used only when APP_ENV=local and APP_JWTSECRET is empty. */
export const DEV_JWT_SECRET = "local-dev-secret-change-me-0123456789";
const MIN_SECRET_BYTES = 32;

const DURATION = /^(\d+)(ms|s|m|h)$/;
const UNIT_MS = { ms: 1, s: 1000, m: 60_000, h: 3_600_000 } as const;

/** "500ms", "10s", "2m", "1h" -> milliseconds. */
export function parseDuration(value: string): number {
	const match = DURATION.exec(value.trim());
	if (!match) throw new Error(`invalid duration "${value}" (use 500ms, 10s, 2m or 1h)`);
	return Number(match[1]) * UNIT_MS[match[2] as keyof typeof UNIT_MS];
}

const duration = (fallback: string) => z.string().default(fallback).transform(parseDuration);
const flag = z
	.enum(["true", "false"])
	.default("false")
	.transform((value) => value === "true");

const schema = z.object({
	APP_ENV: z.enum(["local", "production"]).default("production"),
	APP_HOST: z.string().default("0.0.0.0"),
	APP_PORT: z.coerce.number().int().min(1).max(65535).default(8080),
	APP_SHUTDOWNTIMEOUT: duration("10s"),

	APP_DBURL: z.string().optional(),
	APP_DBTIMEOUT: duration("5s"),
	APP_DBPOOLMAX: z.coerce.number().int().min(1).default(10),
	APP_DBMIGRATE: flag,

	APP_GQLCOMPLEXITYLIMIT: z.coerce.number().int().min(1).default(300),
	APP_GQLDEPTHLIMIT: z.coerce.number().int().min(1).default(8),
	APP_GQLREQUESTTIMEOUT: duration("10s"),

	APP_OUTBOXINTERVAL: duration("500ms"),

	// Serves the MCP endpoint at /mcp (tools over the same buses and JWT as GraphQL). Off by default.
	APP_MCPENABLED: flag,

	// Telemetry is off by default. The OTLP destination comes from the standard OTEL_EXPORTER_OTLP_* variables.
	APP_OTELENABLED: flag,
	APP_OTELEXPORTER: z.enum(["otlp", "stdout"]).default("otlp"),
	APP_OTELSAMPLERATIO: z.coerce.number().min(0).max(1).default(1),
	APP_SERVICENAME: z.string().default("hexagonal-api"),
	APP_SERVICEVERSION: z.string().default("dev"),

	APP_JWTSECRET: z.string().default(""),
	APP_JWTISSUER: z.string().default("hexagonal-api"),
	APP_JWTAUDIENCE: z.string().default("hexagonal-api"),
});

export interface Config {
	readonly env: "local" | "production";
	readonly host: string;
	readonly port: number;
	readonly shutdownTimeoutMs: number;
	readonly dbUrl: string;
	readonly dbTimeoutMs: number;
	readonly dbPoolMax: number;
	readonly dbMigrate: boolean;
	readonly gqlComplexityLimit: number;
	readonly gqlDepthLimit: number;
	readonly gqlRequestTimeoutMs: number;
	readonly outboxIntervalMs: number;
	readonly mcpEnabled: boolean;
	readonly otelEnabled: boolean;
	readonly otelExporter: "otlp" | "stdout";
	readonly otelSampleRatio: number;
	readonly serviceName: string;
	readonly serviceVersion: string;
	readonly jwt: { readonly secret: string; readonly issuer: string; readonly audience: string };
}

const LOCAL_DB_URL = "postgres://app:app@localhost:5432/app";

/** Reads and validates the environment. It throws a readable error (never the secret) when it is unsafe or incomplete. */
export function loadConfig(env: NodeJS.ProcessEnv): Config {
	const parsed = schema.safeParse(env);
	if (!parsed.success) {
		throw new Error(
			`invalid configuration: ${parsed.error.issues.map((i) => `${i.path.join(".")}: ${i.message}`).join("; ")}`,
		);
	}
	const raw = parsed.data;
	const local = raw.APP_ENV === "local";

	let secret = raw.APP_JWTSECRET;
	if (secret === "" && local) secret = DEV_JWT_SECRET;
	if (new TextEncoder().encode(secret).length < MIN_SECRET_BYTES) {
		throw new Error(`APP_JWTSECRET must be set to at least ${MIN_SECRET_BYTES} bytes outside APP_ENV=local`);
	}
	const dbUrl = raw.APP_DBURL ?? (local ? LOCAL_DB_URL : "");
	if (dbUrl === "") throw new Error("APP_DBURL is required outside APP_ENV=local");

	return {
		env: raw.APP_ENV,
		host: raw.APP_HOST,
		port: raw.APP_PORT,
		shutdownTimeoutMs: raw.APP_SHUTDOWNTIMEOUT,
		dbUrl,
		dbTimeoutMs: raw.APP_DBTIMEOUT,
		dbPoolMax: raw.APP_DBPOOLMAX,
		dbMigrate: raw.APP_DBMIGRATE,
		gqlComplexityLimit: raw.APP_GQLCOMPLEXITYLIMIT,
		gqlDepthLimit: raw.APP_GQLDEPTHLIMIT,
		gqlRequestTimeoutMs: raw.APP_GQLREQUESTTIMEOUT,
		outboxIntervalMs: raw.APP_OUTBOXINTERVAL,
		mcpEnabled: raw.APP_MCPENABLED,
		otelEnabled: raw.APP_OTELENABLED,
		otelExporter: raw.APP_OTELEXPORTER,
		otelSampleRatio: raw.APP_OTELSAMPLERATIO,
		serviceName: raw.APP_SERVICENAME,
		serviceVersion: raw.APP_SERVICEVERSION,
		jwt: { secret, issuer: raw.APP_JWTISSUER, audience: raw.APP_JWTAUDIENCE },
	};
}
