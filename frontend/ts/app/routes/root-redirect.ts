import { redirect } from "react-router";
import { DEFAULT_LOCALE } from "@/i18n/locales";

export function loader() {
	return redirect(`/${DEFAULT_LOCALE}`);
}
