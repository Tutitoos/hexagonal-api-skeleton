import type { CodegenConfig } from "@graphql-codegen/cli";

// The output is committed: `pnpm generate` must leave `git diff` empty.
const config: CodegenConfig = {
	schema: "src/platform/graphql/schema/*.graphql",
	generates: {
		"src/platform/graphql/generated/types.ts": {
			plugins: ["typescript", "typescript-resolvers"],
			config: {
				useTypeImports: true,
				contextType: "../context.ts#GraphqlContext",
				// Resolvers return read models, never aggregates.
				mappers: {
					Course: "../../../finding/index.ts#CourseResponse",
					Author: "../../../finding/index.ts#AuthorResponse",
				},
			},
		},
	},
};

export default config;
