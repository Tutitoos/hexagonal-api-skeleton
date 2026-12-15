import { Form } from "react-router";
import { Button } from "@/components/ui/Button";
import { Input } from "@/components/ui/Input";
import type { Locale } from "@/i18n/locales";
import { translate } from "@/i18n/messages";

export function LoginPage({ locale, failed }: { locale: Locale; failed: boolean }) {
	const t = (key: Parameters<typeof translate>[1]) => translate(locale, key);
	return (
		<main className="mx-auto max-w-sm p-8">
			<h1 className="mb-4 text-2xl font-semibold">{t("login.title")}</h1>
			<Form method="post" className="flex flex-col gap-3">
				<label className="flex flex-col gap-1">
					{t("login.email")}
					<Input name="email" type="email" autoComplete="username" required />
				</label>
				<label className="flex flex-col gap-1">
					{t("login.password")}
					<Input name="password" type="password" autoComplete="current-password" required />
				</label>
				{failed ? <p role="alert">{t("login.invalid")}</p> : null}
				<Button type="submit">{t("login.submit")}</Button>
			</Form>
		</main>
	);
}
