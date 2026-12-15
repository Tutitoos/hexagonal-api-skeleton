import { defineConfig } from "vitest/config";

export default defineConfig({
	test: {
		include: ["src/**/*.test.ts", "scripts/**/*.test.ts"],
		// Integration tests start a PostgreSQL container: give the first pull room.
		testTimeout: 20_000,
		hookTimeout: 120_000,
	},
});
