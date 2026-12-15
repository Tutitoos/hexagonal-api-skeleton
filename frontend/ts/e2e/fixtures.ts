import { expect, test as base, type Page } from "@playwright/test";

// Seeded users of the test-mode adapters (lib/services/in-memory.server.ts).
export const USERS = {
	admin: { email: "admin@example.com", password: "admin-pass" },
	author: { email: "author@example.com", password: "author-pass" },
	reader: { email: "reader@example.com", password: "reader-pass" },
} as const;

export async function signIn(page: Page, user: keyof typeof USERS, locale = "en") {
	await page.goto(`/${locale}/login`);
	await page.getByLabel(/email|correo/i).fill(USERS[user].email);
	await page.getByLabel(/password|contraseña/i).fill(USERS[user].password);
	await page.getByRole("button", { name: /sign in|entrar/i }).click();
	await expect(page).toHaveURL(new RegExp(`/${locale}/app$`));
}

/** Fails any test that logs a browser error: a smoke net under every spec. */
export const test = base.extend<{ errors: string[] }>({
	errors: [
		async ({ page }, use) => {
			const errors: string[] = [];
			page.on("pageerror", (error) => errors.push(error.message));
			page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
			await use(errors);
			expect(errors).toEqual([]);
		},
		{ auto: true },
	],
});

export { expect };
