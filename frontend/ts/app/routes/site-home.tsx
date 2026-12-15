import { parseLocale } from "@/i18n/locales";
import { translate } from "@/i18n/messages";
import { SiteHome } from "@/site/SiteHome";
import type { Route } from "./+types/site-home";

export function loader({ params }: Route.LoaderArgs) {
	const locale = parseLocale(params.locale);
	return {
		locale,
		title: translate(locale, "site.title"),
		tagline: translate(locale, "site.tagline"),
		enter: translate(locale, "site.enter"),
	};
}

export default function SiteHomeRoute({ loaderData }: Route.ComponentProps) {
	const { locale, ...text } = loaderData;
	return <SiteHome {...text} to={`/${locale}/app`} />;
}
