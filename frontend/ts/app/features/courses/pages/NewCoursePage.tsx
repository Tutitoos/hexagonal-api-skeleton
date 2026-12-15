import type { Locale } from "@/i18n/locales";
import { translate } from "@/i18n/messages";
import { CourseForm } from "../components/CourseForm";
import type { CourseErrorCode } from "../types/course-types";

export function NewCoursePage({ locale, error }: { locale: Locale; error: CourseErrorCode | undefined }) {
	return (
		<section className="flex flex-col gap-4">
			<h1 className="text-2xl font-semibold">{translate(locale, "app.new")}</h1>
			<CourseForm locale={locale} error={error} />
		</section>
	);
}
