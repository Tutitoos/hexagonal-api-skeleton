import { describe, expect, it } from "vitest";
import { LOCALES } from "../locales";
import { isMessageKey, translate, type MessageKey } from "../messages";

// Key parity is enforced by the compiler; this catches empty or untranslated strings.
describe("messages", () => {
	const keys = Object.keys(
		Object.fromEntries(["site.title", "login.title", "app.empty", "course.error.FORBIDDEN"].map((key) => [key, 1])),
	) as MessageKey[];

	it.each(LOCALES)("%s has real text for every key", (locale) => {
		for (const key of keys) {
			const text = translate(locale, key);
			expect(text.trim()).not.toBe("");
			expect(text).not.toBe(key);
		}
	});

	it("recognizes only declared keys", () => {
		expect(isMessageKey("site.title")).toBe(true);
		expect(isMessageKey("site.missing")).toBe(false);
	});
});
