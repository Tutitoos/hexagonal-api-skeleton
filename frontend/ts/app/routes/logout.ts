import { redirect } from "react-router";
import { destroySessionCookie } from "@/features/auth/server/index.server";
import { parseLocale } from "@/i18n/locales";
import type { Route } from "./+types/logout";

export async function action({ params, request }: Route.ActionArgs) {
	const locale = parseLocale(params.locale);
	return redirect(`/${locale}`, { headers: { "Set-Cookie": await destroySessionCookie(request) } });
}
