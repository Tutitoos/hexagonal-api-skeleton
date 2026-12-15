import { Link } from "react-router";
import type { Locale } from "@/i18n/locales";
import { translate } from "@/i18n/messages";
import { CourseList } from "../components/CourseList";
import type { Course } from "../types/course-types";

export function CoursesPage({ locale, courses, canCreate }: { locale: Locale; courses: Course[]; canCreate: boolean }) {
	return (
		<section className="flex flex-col gap-4">
			<h1 className="text-2xl font-semibold">{translate(locale, "app.title")}</h1>
			{canCreate ? <Link to={`/${locale}/app/courses/new`}>{translate(locale, "app.new")}</Link> : null}
			<CourseList courses={courses} empty={translate(locale, "app.empty")} />
		</section>
	);
}
