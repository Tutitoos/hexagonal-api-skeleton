import { redirect } from "react-router";
import { getPrincipal } from "@/features/auth/server/index.server";
import type { Principal } from "@/features/auth";
import type { Locale } from "@/i18n/locales";
import { getServices } from "@/lib/services/services.server";

/** Route-level authentication only. Authorization stays in each feature's server operation. */
export async function requireSessionPrincipal(request: Request, locale: Locale): Promise<Principal> {
	const principal = await getPrincipal(getServices().users, request);
	if (!principal) throw redirect(`/${locale}/login`);
	return principal;
}
