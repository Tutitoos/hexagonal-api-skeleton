import { defineConfig } from "@playwright/test";

const port = Number(process.env["E2E_PORT"] ?? 3012);

// Builds and serves the production artifact in test mode (in-memory adapters, no external services).
export default defineConfig({
	testDir: "e2e",
	fullyParallel: true,
	forbidOnly: !!process.env["CI"],
	retries: process.env["CI"] ? 1 : 0,
	reporter: process.env["CI"] ? "dot" : "list",
	use: { baseURL: `http://localhost:${port}` },
	projects: [{ name: "chromium", use: { browserName: "chromium" } }],
	webServer: {
		command: "pnpm build && pnpm start",
		url: `http://localhost:${port}/health`,
		reuseExistingServer: !process.env["CI"],
		timeout: 180_000,
		env: { PORT: String(port), APP_TEST_MODE: "1", APP_ENV: "local" },
	},
});
