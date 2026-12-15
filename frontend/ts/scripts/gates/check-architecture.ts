import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";

/**
 * `pnpm arch:check`: the dependency-direction rules for app/. Every message says how to fix it.
 * `--since <rev>` reports only files changed since that revision (a ratchet for reworking a legacy app).
 * `--app-dir <dir>` checks another source folder (default `app`; `src` in most legacy projects).
 */

export type Violation = { file: string; line: number; rule: string; message: string };

// The only directories a feature may contain, plus `tests/` which mirrors them.
export const FEATURE_DIRS = [
	"clients",
	"components",
	"domain",
	"hooks",
	"pages",
	"preview",
	"schemas",
	"server",
	"store",
	"types",
];
const FEATURE_TESTS = "tests";
// Folders of a feature that run in the browser and so can never reach server code.
const BROWSER_DIRS = ["clients", "components", "domain", "hooks", "pages", "preview", "schemas", "store", "types"];
const SERVER_ENTRY = "server/index.server";
const SITE_FORBIDDEN = ["@/features", "@/components", "@/store", "@/hooks", "@/routes"];

const IMPORT_RE =
	/(?:^|\n)\s*(?:import|export)\s+(?:type\s+)?(?:[^'"\n;]*?\sfrom\s*)?["']([^"']+)["']|import\(\s*["']([^"']+)["']\s*\)/g;

type Source = { file: string; text: string };

function walk(dir: string): string[] {
	if (!existsSync(dir)) return [];
	return readdirSync(dir).flatMap((name) => {
		const full = path.join(dir, name);
		return statSync(full).isDirectory() ? walk(full) : [full];
	});
}

function importsOf(text: string): { specifier: string; line: number }[] {
	const found: { specifier: string; line: number }[] = [];
	for (const match of text.matchAll(IMPORT_RE)) {
		const specifier = match[1] ?? match[2];
		if (!specifier) continue;
		const offset = (match.index ?? 0) + (match[0].startsWith("\n") ? 1 : 0);
		found.push({ specifier, line: text.slice(0, offset).split("\n").length });
	}
	return found;
}

/** Resolves a specifier to a path relative to app/ when it points inside the app; undefined for packages. */
function resolveInApp(specifier: string, file: string): string | undefined {
	if (specifier.startsWith("@/")) return specifier.slice(2);
	if (specifier.startsWith(".")) return path.posix.normalize(path.posix.join(path.posix.dirname(file), specifier));
	return undefined;
}

function featureOf(appPath: string): { name: string; rest: string } | undefined {
	const match = /^features\/([^/]+)(?:\/(.*))?$/.exec(appPath);
	return match?.[1] ? { name: match[1], rest: match[2] ?? "" } : undefined;
}

function checkFeatureTree(root: string, appDir: string): Violation[] {
	const out: Violation[] = [];
	const featuresDir = path.join(root, appDir, "features");
	if (!existsSync(featuresDir)) return out;
	for (const feature of readdirSync(featuresDir)) {
		const dir = path.join(featuresDir, feature);
		if (!statSync(dir).isDirectory()) continue;
		const rel = (name: string) => `${appDir}/features/${feature}/${name}`;
		for (const entry of readdirSync(dir)) {
			const isDir = statSync(path.join(dir, entry)).isDirectory();
			if (!isDir && entry !== "index.ts") {
				out.push({
					file: rel(entry),
					line: 1,
					rule: "feature-tree",
					message: `Only index.ts may sit at the root of a feature. Move ${entry} into ${FEATURE_DIRS.join("/")}.`,
				});
			} else if (isDir && !FEATURE_DIRS.includes(entry) && entry !== FEATURE_TESTS) {
				out.push({
					file: rel(entry),
					line: 1,
					rule: "feature-tree",
					message: `"${entry}" is not a feature folder. Use one of ${FEATURE_DIRS.join(", ")} (no lib/, utils/, shared/, services/).`,
				});
			}
		}
		for (const file of walk(dir)) {
			const relative = path.relative(dir, file).split(path.sep);
			if (path.basename(file) === ".gitkeep") {
				out.push({
					file: path.relative(root, file),
					line: 1,
					rule: "feature-tree",
					message: "Remove .gitkeep: create a folder with its first real file, never an empty one.",
				});
			}
			if (/\.test\.tsx?$/.test(file) && relative[0] !== FEATURE_TESTS) {
				out.push({
					file: path.relative(root, file),
					line: 1,
					rule: "feature-tree",
					message: `Tests live in ${appDir}/features/${feature}/tests/<layer>/, mirroring the code they test.`,
				});
			}
		}
	}
	return out;
}

function checkImports(source: Source, appDir: string): Violation[] {
	const out: Violation[] = [];
	const inApp = source.file.slice(appDir.length + 1);
	const own = featureOf(inApp);
	const fail = (line: number, rule: string, message: string) => out.push({ file: source.file, line, rule, message });
	for (const { specifier, line } of importsOf(source.text)) {
		const target = resolveInApp(specifier, inApp);
		if (target === undefined) continue;
		const targetFeature = featureOf(target);
		if (targetFeature && targetFeature.name !== own?.name) {
			const publicApi = targetFeature.rest === "" || targetFeature.rest === SERVER_ENTRY;
			if (!publicApi) {
				fail(
					line,
					"feature-internals",
					`Import ${targetFeature.name} through "@/features/${targetFeature.name}" (browser-safe) or "@/features/${targetFeature.name}/${SERVER_ENTRY}" (server), never its internals. Export what is missing from index.ts, or move the code to the owner.`,
				);
			}
		}
		if (own && targetFeature?.name === own.name && targetFeature.rest === "" && specifier.startsWith("@/")) {
			fail(
				line,
				"feature-self-barrel",
				`Import the owning module directly, not the feature's own barrel "@/features/${own.name}" (it hides cycles).`,
			);
		}
		if (own && /^routes(\/|$)/.test(target)) {
			fail(
				line,
				"feature-imports-route",
				"A feature never imports routes, not even loader/action types. Define the contract in the feature; the route adapter consumes it.",
			);
		}
		if (
			own &&
			BROWSER_DIRS.includes(own.rest.split("/")[0] ?? "") &&
			/(^|\/)server(\/|$)|\.server(\.|$)/.test(target)
		) {
			fail(
				line,
				"server-boundary",
				`"${own.rest.split("/")[0]}/" runs in the browser and must not import server code. Move the server call behind a loader/action in the route, or into server/.`,
			);
		}
		if (
			/^site(\/|$)/.test(inApp) &&
			SITE_FORBIDDEN.some((prefix) => specifier === prefix || specifier.startsWith(`${prefix}/`))
		) {
			fail(
				line,
				"surface-site",
				"The public site (site/) is its own surface: it cannot import features, shared components, store, hooks or routes. Pass data in as props.",
			);
		}
		if (!/^site(\/|$)|^routes(\/|$)/.test(inApp) && /^site(\/|$)/.test(target)) {
			fail(line, "surface-site", "Only routes may import site/. The app panel and the public site share no UI.");
		}
	}
	if (own && own.rest === "index.ts" && /^\s*export\s+\*/m.test(source.text)) {
		fail(
			importsOf(source.text)[0]?.line ?? 1,
			"feature-barrel",
			"No `export *`: list the public API explicitly in index.ts.",
		);
	}
	return out;
}

function changedSince(root: string, rev: string): Set<string> {
	// Both commands print paths relative to `root`, wherever the git repository starts.
	const run = (...args: string[]) =>
		execFileSync("git", args, { cwd: root, encoding: "utf8" }).split("\n").filter(Boolean);
	return new Set([
		...run("diff", "--name-only", "--relative", rev),
		...run("ls-files", "--others", "--exclude-standard"),
	]);
}

/** `appDir` is the source folder the `@/` alias points to: `app` here, usually `src` in a legacy project. */
export function checkArchitecture(root: string, options: { since?: string; appDir?: string } = {}): Violation[] {
	const appDir = options.appDir ?? "app";
	const files = walk(path.join(root, appDir)).filter((file) => /\.tsx?$/.test(file));
	const sources = files.map((file) => ({
		file: path.relative(root, file).split(path.sep).join("/"),
		text: readFileSync(file, "utf8"),
	}));
	let violations = [...checkFeatureTree(root, appDir), ...sources.flatMap((source) => checkImports(source, appDir))];
	if (options.since) {
		const changed = [...changedSince(root, options.since)];
		// A violation on a folder (a forbidden `utils/`) counts when any changed file lives under it.
		violations = violations.filter((violation) =>
			changed.some((file) => file === violation.file || file.startsWith(`${violation.file}/`)),
		);
	}
	return violations;
}

if (import.meta.main) {
	const root = path.resolve(import.meta.dirname, "../..");
	const sinceIndex = process.argv.indexOf("--since");
	const since = sinceIndex === -1 ? undefined : process.argv[sinceIndex + 1];
	const appDirIndex = process.argv.indexOf("--app-dir");
	const appDir = appDirIndex === -1 ? undefined : process.argv[appDirIndex + 1];
	const violations = checkArchitecture(root, { ...(since ? { since } : {}), ...(appDir ? { appDir } : {}) });
	for (const violation of violations)
		console.error(`${violation.file}:${violation.line} [${violation.rule}] ${violation.message}`);
	console.log(violations.length === 0 ? "architecture: ok" : `architecture: ${violations.length} violation(s)`);
	process.exit(violations.length === 0 ? 0 : 1);
}
