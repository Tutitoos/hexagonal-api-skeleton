import { Form } from "react-router";
import { Button } from "@/components/ui/Button";
import { Input } from "@/components/ui/Input";
import type { Locale } from "@/i18n/locales";
import { translate } from "@/i18n/messages";
import type { CourseErrorCode } from "../types/course-types";

export function CourseForm({ locale, error }: { locale: Locale; error: CourseErrorCode | undefined }) {
	return (
		<Form method="post" className="flex flex-col gap-3">
			<label className="flex flex-col gap-1">
				{translate(locale, "course.title")}
				<Input name="title" required />
			</label>
			{error ? <p role="alert">{translate(locale, `course.error.${error}`)}</p> : null}
			<Button type="submit">{translate(locale, "course.submit")}</Button>
		</Form>
	);
}
