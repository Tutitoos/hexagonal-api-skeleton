import { Form, Outlet } from "react-router";
import { Button } from "@/components/ui/Button";
import { parseLocale } from "@/i18n/locales";
import { translate } from "@/i18n/messages";
import { requireSessionPrincipal } from "@/lib/session-guard.server";
import type { Route } from "./+types/dash-layout";

export async function loader({ params, request }: Route.LoaderArgs) {
	const locale = parseLocale(params.locale);
	const principal = await requireSessionPrincipal(request, locale);
	return { locale, email: principal.email };
}

export default function DashLayout({ loaderData }: Route.ComponentProps) {
	const { locale, email } = loaderData;
	return (
		<div className="mx-auto max-w-3xl p-6">
			<header className="mb-6 flex items-center justify-between">
				<span>{email}</span>
				<Form method="post" action={`/${locale}/logout`}>
					<Button type="submit">{translate(locale, "app.logout")}</Button>
				</Form>
			</header>
			<Outlet />
		</div>
	);
}
