import { CoursesPage, canCreateCourse } from "@/features/courses";
import { listCourses } from "@/features/courses/server/index.server";
import { parseLocale } from "@/i18n/locales";
import { requireSessionPrincipal } from "@/lib/session-guard.server";
import { getServices } from "@/lib/services/services.server";
import type { Route } from "./+types/dash-courses";

export async function loader({ params, request }: Route.LoaderArgs) {
	const locale = parseLocale(params.locale);
	const principal = await requireSessionPrincipal(request, locale);
	const courses = await listCourses(getServices(), principal);
	return { locale, courses, canCreate: canCreateCourse(principal) };
}

export default function DashCourses({ loaderData }: Route.ComponentProps) {
	return <CoursesPage {...loaderData} />;
}
