import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { checkArchitecture } from "./check-architecture.ts";

const roots: string[] = [];
afterEach(() => roots.splice(0).forEach((root) => rmSync(root, { recursive: true, force: true })));

function project(files: Record<string, string>): string {
	const root = mkdtempSync(path.join(tmpdir(), "arch-"));
	roots.push(root);
	for (const [file, text] of Object.entries(files)) {
		mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
		writeFileSync(path.join(root, file), text);
	}
	return root;
}

const rules = (root: string) => checkArchitecture(root).map((v) => v.rule);

describe("architecture gate", () => {
	it("accepts the intended direction", () => {
		const root = project({
			"src/kit/event.ts": "export type E = string;\n",
			"src/domain/index.ts": 'import type { E } from "../kit/event.ts";\nexport type X = E;\n',
			"src/creating/index.ts": 'import type { X } from "../domain/index.ts";\nexport type Y = X;\n',
			"src/platform/graphql/a.ts":
				'import { Y } from "../../creating/index.ts";\nimport { yoga } from "graphql-yoga";\nexport { Y, yoga };\n',
			"src/platform/storage/b.ts":
				'import pg from "pg";\nimport type { Y } from "../../creating/index.ts";\nexport { pg };\nexport type Z = Y;\n',
			"src/main.ts": 'import "./platform/graphql/a.ts";\n',
		});
		expect(checkArchitecture(root)).toEqual([]);
	});

	it.each([
		[
			"domain imports an infrastructure library",
			{ "src/domain/a.ts": 'import pg from "pg";\nexport { pg };\n' },
			"domain-pure",
		],
		[
			"domain imports platform",
			{ "src/domain/a.ts": 'import "../platform/x.ts";\n', "src/platform/x.ts": "export {};\n" },
			"domain-pure",
		],
		[
			"kit imports the domain",
			{ "src/kit/a.ts": 'import "../domain/index.ts";\n', "src/domain/index.ts": "export {};\n" },
			"kit-pure",
		],
		[
			"a use case imports platform",
			{ "src/creating/a.ts": 'import "../platform/x.ts";\n', "src/platform/x.ts": "export {};\n" },
			"application-infra",
		],
		[
			"a use case imports a library",
			{ "src/creating/a.ts": 'import { SignJWT } from "jose";\nexport { SignJWT };\n' },
			"application-infra",
		],
		[
			"a use case imports OpenTelemetry",
			{ "src/finding/a.ts": 'import { trace } from "@opentelemetry/api";\nexport { trace };\n' },
			"application-infra",
		],
		[
			"a use case imports another use case",
			{ "src/creating/a.ts": 'import "../finding/index.ts";\n', "src/finding/index.ts": "export {};\n" },
			"application-isolated",
		],
		[
			"a use case reaches into the domain internals",
			{ "src/creating/a.ts": 'import "../domain/course.ts";\n', "src/domain/course.ts": "export {};\n" },
			"domain-surface",
		],
		[
			"a resolver reaches storage",
			{ "src/platform/graphql/a.ts": 'import "../storage/b.ts";\n', "src/platform/storage/b.ts": "export {};\n" },
			"primary-storage",
		],
		[
			"an MCP tool uses pg",
			{ "src/platform/mcpserver/a.ts": 'import pg from "pg";\nexport { pg };\n' },
			"primary-storage",
		],
		[
			"storage imports a transport",
			{ "src/platform/storage/a.ts": 'import { Hono } from "hono";\nexport { Hono };\n' },
			"storage-transport",
		],
		[
			"storage imports the graphql adapter",
			{ "src/platform/storage/a.ts": 'import "../graphql/b.ts";\n', "src/platform/graphql/b.ts": "export {};\n" },
			"storage-transport",
		],
		[
			"production code imports testing",
			{ "src/creating/a.ts": 'import "../testing/index.ts";\n', "src/testing/index.ts": "export {};\n" },
			"test-only",
		],
	])("flags: %s", (_name, files, rule) => {
		expect(rules(project(files))).toContain(rule);
	});

	it.each(["utils", "services", "models", "widgets"])("rejects a %s/ folder", (name) => {
		expect(rules(project({ [`src/${name}/a.ts`]: "export {};\n" }))).toContain("layout");
	});

	it("does not apply import rules to test files", () => {
		expect(checkArchitecture(project({ "src/domain/a.test.ts": 'import pg from "pg";\nexport { pg };\n' }))).toEqual(
			[],
		);
	});

	it("with --since reports only what changed, including a new forbidden folder", () => {
		const root = project({ "src/domain/old.ts": 'import pg from "pg";\nexport { pg };\n' });
		const git = (...args: string[]) =>
			execFileSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", ...args], { cwd: root });
		git("init", "-q");
		git("add", "-A");
		git("commit", "-qm", "base");
		mkdirSync(path.join(root, "src/utils"), { recursive: true });
		writeFileSync(path.join(root, "src/utils/bad.ts"), "export {};\n");

		expect(
			checkArchitecture(root)
				.map((v) => v.rule)
				.sort(),
		).toEqual(["domain-pure", "layout"]);
		expect(checkArchitecture(root, { since: "HEAD" }).map((v) => v.rule)).toEqual(["layout"]);
	});

	it("checks another source folder", () => {
		const root = project({ "lib/domain/a.ts": 'import pg from "pg";\nexport { pg };\n' });
		expect(checkArchitecture(root, { srcDir: "lib" }).map((v) => v.rule)).toEqual(["domain-pure"]);
	});
});
