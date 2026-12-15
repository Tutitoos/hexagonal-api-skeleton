import { Outlet } from "react-router";
import { parseLocale } from "@/i18n/locales";
import type { Route } from "./+types/locale-layout";

export function loader({ params }: Route.LoaderArgs) {
	return { locale: parseLocale(params.locale) };
}

export default function LocaleLayout() {
	return <Outlet />;
}
