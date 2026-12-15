// Prints a development JWT: pnpm token --sub <uuid> --roles admin,author
import { parseArgs } from "node:util";
import { DEV_JWT_SECRET, loadConfig } from "../src/bootstrap/config.ts";
import { JwtService } from "../src/platform/auth/jwt.ts";

const { values } = parseArgs({
	options: {
		sub: { type: "string" },
		roles: { type: "string", default: "" },
		ttl: { type: "string", default: "3600" },
	},
});
if (!values.sub) {
	console.error("usage: pnpm token --sub <uuid> [--roles admin,author] [--ttl seconds]");
	process.exit(2);
}

const config = loadConfig({ APP_ENV: "local", ...process.env });
if (config.jwt.secret === DEV_JWT_SECRET)
	console.error("using the insecure local dev secret (set APP_JWTSECRET to sign for another environment)");
const roles = (values.roles ?? "").split(",").filter(Boolean);
console.log(await new JwtService(config.jwt).sign(values.sub, roles, Number(values.ttl)));
