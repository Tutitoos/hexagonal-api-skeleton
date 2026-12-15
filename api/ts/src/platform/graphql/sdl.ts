import { readFileSync } from "node:fs";

/** The schema-first SDL. `codegen.ts` reads the same files, so the generated types cannot drift. */
export const typeDefs = ["schema", "author", "course"]
	.map((name) => readFileSync(new URL(`./schema/${name}.graphql`, import.meta.url), "utf8"))
	.join("\n");
