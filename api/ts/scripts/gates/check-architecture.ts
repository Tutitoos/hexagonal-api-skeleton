import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";

/**
 * `pnpm arch:check`: the dependency-direction rules for src/ (the TypeScript twin of the Go depguard rules).
 * Every message says how to fix it.
 * `--since <rev>` reports only files changed since that revision (a ratchet for reworking a legacy project).
 * `--src-dir <dir>` checks another source folder (default `src`).
 */

export type Violation = { file: string; line: number; rule: string; message: string };

const FORBIDDEN_NAMES = ["models", "controllers", "services", "usecases", "utils", "helpers", "common"];
const FIXED_LAYERS = new Set(["domain", "kit", "platform", "bootstrap", "testing"]);
const isApplication = (layer: string) => /^[a-z]+ing$/.test(layer);

// Packages each layer may import. Everything else is denied: a new infrastructure library must be allowed on purpose.
const NODE_ONLY = (specifier: string) => specifier.startsWith("node:");
const PLATFORM_DENY: Record<string, string[]> = {
	// Primary adapters talk to the buses, never to storage.
	graphql: ["pg"],
	mcpserver: ["pg", "graphql", "graphql-yoga"],
	server: ["pg"],
	// Secondary adapters do not know the transports.
	storage: ["hono", "@hono/node-server", "graphql", "graphql-yoga", "@modelcontextprotocol/sdk", "jose"],
};
const PRIMARY = new Set(["graphql", "mcpserver", "server"]);

const IMPORT_RE =
	/(?:^|\n)\s*(?:import|export)\s+(?:type\s+)?(?:[^'"\n;]*?\sfrom\s*)?["']([^"']+)["']|import\(\s*["']([^"']+)["']\s*\)/g;

type Source = { file: string; text: string };

function walk(dir: string): string[] {
	return readdirSync(dir).flatMap((name) => {
		const full = path.join(dir, name);
		if (name === "node_modules" || name === "generated") return [];
		return statSync(full).isDirectory() ? walk(full) : [full];
	});
}

function importsOf(text: string): { specifier: string; line: number }[] {
	const found: { specifier: string; line: number }[] = [];
	for (const match of text.matchAll(IMPORT_RE)) {
		const specifier = match[1] ?? match[2];
		if (!specifier) continue;
		const offset = (match.index ?? 0) + match[0].indexOf(specifier);
		found.push({ specifier, line: text.slice(0, offset).split("\n").length });
	}
	return found;
}

const packageName = (specifier: string) =>
	specifier.startsWith("@") ? specifier.split("/").slice(0, 2).join("/") : (specifier.split("/")[0] ?? specifier);

const isTest = (file: string) => file.endsWith(".test.ts");

/** First two segments of a path below src: `platform/graphql/x.ts` → ["platform", "graphql"]. */
const segments = (srcPath: string) => srcPath.split(path.sep);

function checkLayout(root: string, srcDir: string): Violation[] {
	const violations: Violation[] = [];
	const base = path.join(root, srcDir);
	for (const name of readdirSync(base)) {
		if (!statSync(path.join(base, name)).isDirectory() || FIXED_LAYERS.has(name) || isApplication(name)) continue;
		const message = FORBIDDEN_NAMES.includes(name)
			? `"${name}/" is a forbidden folder name: group by use case (a gerund such as creating/, finding/) or by layer (domain/, platform/)`
			: `"${name}/" is not a layer: use domain/, kit/, platform/, bootstrap/ or a use-case folder named with a gerund (creating/, finding/)`;
		violations.push({ file: path.join(srcDir, name), line: 1, rule: "layout", message });
	}
	return violations;
}

function checkImports(source: Source, root: string, srcDir: string): Violation[] {
	const base = path.join(root, srcDir);
	const own = segments(path.relative(base, source.file));
	const layer = own.length > 1 ? (own[0] as string) : "root";
	const sub = layer === "platform" ? (own[1] as string) : "";
	const rel = path.join(srcDir, path.relative(base, source.file));
	const violations: Violation[] = [];
	const fail = (line: number, rule: string, message: string) => violations.push({ file: rel, line, rule, message });

	if (layer === "testing" || layer === "bootstrap" || layer === "root") return violations;

	for (const { specifier, line } of importsOf(source.text)) {
		if (specifier.startsWith(".")) {
			const target = segments(path.relative(base, path.resolve(path.dirname(source.file), specifier)));
			const targetLayer = target[0] as string;
			if (targetLayer === "testing")
				fail(
					line,
					"test-only",
					`production code must not import testing/ ("${specifier}"): move the helper into the test`,
				);
			if (targetLayer === layer && layer !== "platform") continue;
			if (layer === "kit") fail(line, "kit-pure", `kit/ holds contracts only and may not import "${specifier}"`);
			else if (layer === "domain" && targetLayer !== "kit")
				fail(
					line,
					"domain-pure",
					`domain/ may import only kit/ ("${specifier}"): ports belong in the domain, adapters in platform/`,
				);
			else if (isApplication(layer)) {
				if (targetLayer === "platform")
					fail(
						line,
						"application-infra",
						`a use case must not import platform/ ("${specifier}"): depend on a port declared in domain/ or in the use case`,
					);
				else if (isApplication(targetLayer))
					fail(
						line,
						"application-isolated",
						`use cases do not import each other ("${specifier}"): share through domain/ or kit/`,
					);
				else if (targetLayer === "domain" && target[1] !== "index.ts")
					fail(line, "domain-surface", `import the domain through "../domain/index.ts", not "${specifier}"`);
				else if (!["domain", "kit"].includes(targetLayer))
					fail(line, "application-deps", `a use case may import only domain/ and kit/ ("${specifier}")`);
			} else if (layer === "platform") {
				if (target[0] === "platform" && PRIMARY.has(sub) && target[1] === "storage")
					fail(
						line,
						"primary-storage",
						`${sub} is a primary adapter: go through the command/query buses, never "${specifier}"`,
					);
				if (target[0] === "platform" && sub === "storage" && PRIMARY.has(target[1] ?? ""))
					fail(line, "storage-transport", `storage must not know the transports ("${specifier}")`);
			}
			continue;
		}
		if (NODE_ONLY(specifier)) continue;
		const pkg = packageName(specifier);
		if (layer !== "platform") {
			fail(
				line,
				layer === "kit" || layer === "domain" ? `${layer}-pure` : "application-infra",
				`${layer}/ may not import the package "${pkg}": keep infrastructure libraries in platform/`,
			);
		} else if ((PLATFORM_DENY[sub] ?? []).includes(pkg)) {
			fail(
				line,
				PRIMARY.has(sub) ? "primary-storage" : "storage-transport",
				`platform/${sub}/ may not import "${pkg}"`,
			);
		}
	}
	return violations;
}

function changedSince(root: string, rev: string): Set<string> {
	const run = (args: string[]) =>
		execFileSync("git", args, { cwd: root, encoding: "utf8" }).split("\n").filter(Boolean);
	return new Set([...run(["diff", "--name-only", rev]), ...run(["ls-files", "--others", "--exclude-standard"])]);
}

export function checkArchitecture(root: string, options: { since?: string; srcDir?: string } = {}): Violation[] {
	const srcDir = options.srcDir ?? "src";
	const files = walk(path.join(root, srcDir)).filter((file) => file.endsWith(".ts") && !isTest(file));
	let violations = [
		...checkLayout(root, srcDir),
		...files.flatMap((file) => checkImports({ file, text: readFileSync(file, "utf8") }, root, srcDir)),
	];
	if (options.since) {
		const changed = [...changedSince(root, options.since)];
		// A violation on a folder (a forbidden `utils/`) counts when any changed file lives under it.
		violations = violations.filter((v) => changed.some((file) => file === v.file || file.startsWith(`${v.file}/`)));
	}
	return violations;
}

if (import.meta.main) {
	const args = process.argv.slice(2);
	const value = (flag: string) => (args.includes(flag) ? args[args.indexOf(flag) + 1] : undefined);
	const since = value("--since");
	const srcDir = value("--src-dir");
	const violations = checkArchitecture(process.cwd(), {
		...(since ? { since } : {}),
		...(srcDir ? { srcDir } : {}),
	});
	for (const v of violations) console.error(`${v.file}:${v.line} [${v.rule}] ${v.message}`);
	console.log(violations.length === 0 ? "architecture: ok" : `architecture: ${violations.length} violation(s)`);
	process.exit(violations.length === 0 ? 0 : 1);
}
