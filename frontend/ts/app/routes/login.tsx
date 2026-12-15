import { data, redirect } from "react-router";
import { LoginPage } from "@/features/auth";
import { getPrincipal, signIn } from "@/features/auth/server/index.server";
import { parseLocale } from "@/i18n/locales";
import { getServices } from "@/lib/services/services.server";
import type { Route } from "./+types/login";

export async function loader({ params, request }: Route.LoaderArgs) {
	const locale = parseLocale(params.locale);
	if (await getPrincipal(getServices().users, request)) throw redirect(`/${locale}/app`);
	return { locale };
}

export async function action({ params, request }: Route.ActionArgs) {
	const locale = parseLocale(params.locale);
	const form = await request.formData();
	const result = await signIn(getServices().users, Object.fromEntries(form));
	if (!result.ok) return data({ failed: true }, { status: 401 });
	return redirect(`/${locale}/app`, { headers: { "Set-Cookie": result.cookie } });
}

export default function LoginRoute({ loaderData, actionData }: Route.ComponentProps) {
	return <LoginPage locale={loaderData.locale} failed={actionData?.failed === true} />;
}
