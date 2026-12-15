import { expect, signIn, test, USERS } from "./fixtures";

test("an anonymous visitor is sent to the login page", async ({ page }) => {
	await page.goto("/en/app");
	await expect(page).toHaveURL(/\/en\/login$/);
});

test("a wrong password shows one generic error and stays anonymous", async ({ page, errors }) => {
	await page.goto("/en/login");
	await page.getByLabel(/email/i).fill(USERS.reader.email);
	await page.getByLabel(/password/i).fill("not-the-password");
	await page.getByRole("button", { name: /sign in/i }).click();
	await expect(page.getByRole("alert")).toHaveText("Invalid email or password");
	errors.length = 0; // the 401 response is logged by the browser
	await page.goto("/en/app");
	await expect(page).toHaveURL(/\/en\/login$/);
});

test("a reader sees the list but has no way to create a course", async ({ page }) => {
	await signIn(page, "reader");
	await expect(page.getByRole("link", { name: "New course" })).toHaveCount(0);
});

test("a reader who posts directly is denied by the server, not by the UI", async ({ page, errors }) => {
	await signIn(page, "reader");
	await page.goto("/en/app/courses/new");
	await page.getByLabel("Title").fill("Sneaky");
	await page.getByRole("button", { name: "Create course" }).click();
	await expect(page.getByRole("alert")).toHaveText("You are not allowed to create courses");
	errors.length = 0; // the 403 response is logged by the browser
	await page.goto("/en/app");
	await expect(page.getByText("Sneaky")).toHaveCount(0);
});

test("an author creates a course and everyone signed in can see it", async ({ page, browser }) => {
	await signIn(page, "author");
	await page.getByRole("link", { name: "New course" }).click();
	await page.getByLabel("Title").fill("Hexagonal 101");
	await page.getByRole("button", { name: "Create course" }).click();
	await expect(page).toHaveURL(/\/en\/app$/);
	await expect(page.getByText("Hexagonal 101")).toBeVisible();

	const readerPage = await (await browser.newContext()).newPage();
	await signIn(readerPage, "reader");
	await expect(readerPage.getByText("Hexagonal 101")).toBeVisible();
});

test("signing out ends the session", async ({ page }) => {
	await signIn(page, "admin");
	await page.getByRole("button", { name: "Sign out" }).click();
	await expect(page).toHaveURL(/\/en$/); // wait for the POST to finish before navigating away
	await page.goto("/en/app");
	await expect(page).toHaveURL(/\/en\/login$/);
});
