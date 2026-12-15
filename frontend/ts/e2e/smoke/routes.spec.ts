import { execFileSync } from "node:child_process";
import { expect, signIn, test } from "../fixtures";

type RouteNode = { id: string; path?: string; file: string; children?: RouteNode[] };

function routeIds(nodes: RouteNode[]): string[] {
	return nodes.flatMap((node) => [node.id, ...routeIds(node.children ?? [])]);
}

// Every route of the app must be classified here: a new route that nobody mounted fails the smoke.
const PUBLIC_PAGES: Record<string, string> = {
	"routes/site-home": "",
	"routes/login": "/login",
};
const AUTH_PAGES: Record<string, string> = {
	"routes/dash-courses": "/app",
	"routes/dash-courses-new": "/app/courses/new",
};
const NOT_PAGES: Record<string, true> = {
	root: true,
	"routes/root-redirect": true,
	"routes/health": true,
	"routes/locale-layout": true,
	"routes/logout": true,
	"routes/dash-layout": true,
};

test("every route is classified", () => {
	const routes = JSON.parse(
		execFileSync("pnpm", ["exec", "react-router", "routes", "--json"], { encoding: "utf8" }),
	) as RouteNode[];
	const classified = { ...PUBLIC_PAGES, ...AUTH_PAGES, ...NOT_PAGES };
	expect(routeIds(routes).filter((id) => !(id in classified))).toEqual([]);
});

for (const locale of ["en", "es"]) {
	for (const [id, suffix] of Object.entries(PUBLIC_PAGES)) {
		test(`public ${id} renders in ${locale}`, async ({ page }) => {
			const response = await page.goto(`/${locale}${suffix}`);
			expect(response?.status()).toBeLessThan(500);
			await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
			expect(await page.locator("body").innerText()).not.toMatch(/\b(site|login|app|course)\.\w+/);
		});
	}

	for (const [id, suffix] of Object.entries(AUTH_PAGES)) {
		test(`authenticated ${id} renders in ${locale}`, async ({ page }) => {
			await signIn(page, "author", locale);
			const response = await page.goto(`/${locale}${suffix}`);
			expect(response?.status()).toBeLessThan(500);
			await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
			expect(await page.locator("body").innerText()).not.toMatch(/\b(site|login|app|course)\.\w+/);
		});
	}
}

test("unknown locale is a 404, not a crash", async ({ page, errors }) => {
	const response = await page.goto("/fr");
	expect(response?.status()).toBe(404);
	errors.length = 0; // the browser logs a failed resource load for a 404 document
});
