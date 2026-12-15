import { data, redirect } from "react-router";
import { NewCoursePage } from "@/features/courses";
import { createCourse } from "@/features/courses/server/index.server";
import { parseLocale } from "@/i18n/locales";
import { requireSessionPrincipal } from "@/lib/session-guard.server";
import { getServices } from "@/lib/services/services.server";
import type { Route } from "./+types/dash-courses-new";

export async function loader({ params, request }: Route.LoaderArgs) {
	const locale = parseLocale(params.locale);
	await requireSessionPrincipal(request, locale);
	return { locale };
}

export async function action({ params, request }: Route.ActionArgs) {
	const locale = parseLocale(params.locale);
	const principal = await requireSessionPrincipal(request, locale);
	const result = await createCourse(getServices(), principal, Object.fromEntries(await request.formData()));
	if (result.ok) return redirect(`/${locale}/app`);
	return data({ error: result.code }, { status: result.code === "FORBIDDEN" ? 403 : 400 });
}

export default function DashCoursesNew({ loaderData, actionData }: Route.ComponentProps) {
	return <NewCoursePage locale={loaderData.locale} error={actionData?.error} />;
}
