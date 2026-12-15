export const LOCALES = ["en", "es"] as const;
export type Locale = (typeof LOCALES)[number];
export const DEFAULT_LOCALE: Locale = "en";

export function isLocale(value: string | undefined): value is Locale {
	return LOCALES.some((locale) => locale === value);
}

/** Throws a 404 Response for an unsupported locale segment. */
export function parseLocale(value: string | undefined): Locale {
	if (!isLocale(value)) throw new Response("Not found", { status: 404 });
	return value;
}
