// @vitest-environment node
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { checkArchitecture } from "./check-architecture.ts";

const roots: string[] = [];

function project(files: Record<string, string>): string {
	const root = mkdtempSync(path.join(tmpdir(), "arch-gate-"));
	roots.push(root);
	for (const [file, text] of Object.entries(files)) {
		const full = path.join(root, file);
		mkdirSync(path.dirname(full), { recursive: true });
		writeFileSync(full, text);
	}
	return root;
}

afterEach(() => {
	for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

const rules = (root: string) => checkArchitecture(root).map((violation) => violation.rule);

describe("architecture gate", () => {
	it("accepts the allowed shapes", () => {
		const root = project({
			"app/features/a/index.ts": 'export { A } from "./components/A";\n',
			"app/features/a/components/A.tsx": 'import { helper } from "./helper";\nexport const A = helper;\n',
			"app/features/a/components/helper.ts": "export const helper = 1;\n",
			"app/features/a/server/index.server.ts": 'export { run } from "./a.server";\n',
			"app/features/a/server/a.server.ts": "export const run = 1;\n",
			"app/features/a/tests/domain/a.test.ts": 'import { run } from "@/features/a/server/a.server";\nvoid run;\n',
			"app/features/b/domain/b.ts": 'import type { A } from "@/features/a";\nexport type B = A;\n',
			"app/routes/r.ts":
				'import { run } from "@/features/a/server/index.server";\nimport { SiteHome } from "@/site/SiteHome";\nvoid run;\nvoid SiteHome;\n',
			"app/site/SiteHome.tsx": 'import { Link } from "react-router";\nexport const SiteHome = Link;\n',
		});
		expect(checkArchitecture(root)).toEqual([]);
	});

	it("flags a feature tree that is not canonical", () => {
		const root = project({
			"app/features/a/index.ts": "export const a = 1;\n",
			"app/features/a/helper.ts": "export const h = 1;\n",
			"app/features/a/utils/x.ts": "export const x = 1;\n",
			"app/features/a/domain/.gitkeep": "",
			"app/features/a/components/A.test.tsx": "export {};\n",
		});
		expect(rules(root).filter((rule) => rule === "feature-tree")).toHaveLength(4);
	});

	it("flags importing another feature's internals, by alias or by relative path", () => {
		const root = project({
			"app/features/a/domain/x.ts": "export const x = 1;\n",
			"app/features/b/domain/y.ts": 'import { x } from "@/features/a/domain/x";\nvoid x;\n',
			"app/features/c/domain/z.ts": 'import { x } from "../../a/domain/x";\nvoid x;\n',
			"app/routes/r.ts": 'import { x } from "@/features/a/domain/x";\nvoid x;\n',
		});
		expect(rules(root).filter((rule) => rule === "feature-internals")).toHaveLength(3);
	});

	it("flags a feature importing its own barrel or a route", () => {
		const root = project({
			"app/features/a/index.ts": "export const a = 1;\n",
			"app/features/a/domain/x.ts":
				'import { a } from "@/features/a";\nimport { loader } from "@/routes/r";\nvoid a;\nvoid loader;\n',
		});
		expect(rules(root).sort()).toEqual(["feature-imports-route", "feature-self-barrel"]);
	});

	it("flags browser code reaching server code", () => {
		const root = project({
			"app/features/a/components/C.tsx":
				'import { run } from "../server/a.server";\nimport { env } from "@/lib/env.server";\nvoid run;\nvoid env;\n',
			"app/features/a/server/a.server.ts": "export const run = 1;\n",
		});
		expect(rules(root).filter((rule) => rule === "server-boundary")).toHaveLength(2);
	});

	it("keeps the public site and the app panel apart", () => {
		const root = project({
			"app/site/Home.tsx":
				'import { Button } from "@/components/ui/Button";\nimport { x } from "@/features/a";\nvoid Button;\nvoid x;\n',
			"app/components/ui/Button.tsx": 'import { Home } from "@/site/Home";\nexport const Button = Home;\n',
			"app/features/a/index.ts": "export const x = 1;\n",
		});
		expect(rules(root).filter((rule) => rule === "surface-site")).toHaveLength(3);
	});

	it("forbids export * in a feature barrel", () => {
		const root = project({
			"app/features/a/index.ts": 'export * from "./domain/x";\n',
			"app/features/a/domain/x.ts": "export const x = 1;\n",
		});
		expect(rules(root)).toEqual(["feature-barrel"]);
	});

	it("with --since reports only files changed since the revision", () => {
		const root = project({
			"app/features/a/domain/old.ts": 'import { x } from "@/features/b/domain/x";\nvoid x;\n',
			"app/features/b/domain/x.ts": "export const x = 1;\n",
		});
		const git = (...args: string[]) =>
			execFileSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", ...args], { cwd: root });
		git("init", "-q");
		git("add", "-A");
		git("commit", "-qm", "base");
		writeFileSync(
			path.join(root, "app/features/a/domain/new.ts"),
			'import { x } from "@/features/b/domain/x";\nvoid x;\n',
		);
		expect(checkArchitecture(root)).toHaveLength(2);
		const since = checkArchitecture(root, { since: "HEAD" });
		expect(since.map((violation) => violation.file)).toEqual(["app/features/a/domain/new.ts"]);
	});

	it("with --since still reports a forbidden folder created since the revision", () => {
		const root = project({ "app/features/a/domain/old.ts": "export const x = 1;\n" });
		const git = (...args: string[]) =>
			execFileSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", ...args], { cwd: root });
		git("init", "-q");
		git("add", "-A");
		git("commit", "-qm", "base");
		mkdirSync(path.join(root, "app/features/a/utils"), { recursive: true });
		writeFileSync(path.join(root, "app/features/a/utils/bad.ts"), "export const bad = 1;\n");
		const since = checkArchitecture(root, { since: "HEAD" });
		expect(since.map((violation) => violation.rule)).toEqual(["feature-tree"]);
	});

	it("checks another source folder with appDir", () => {
		const root = project({
			"src/features/a/domain/x.ts": "export const x = 1;\n",
			"src/features/b/domain/y.ts": 'import { x } from "@/features/a/domain/x";\nvoid x;\n',
			"src/features/b/utils/z.ts": "export const z = 1;\n",
		});
		expect(checkArchitecture(root)).toEqual([]);
		const violations = checkArchitecture(root, { appDir: "src" });
		expect(violations.map((violation) => violation.rule).sort()).toEqual(["feature-internals", "feature-tree"]);
		expect(violations.every((violation) => violation.file.startsWith("src/"))).toBe(true);
	});
});
