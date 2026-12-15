import { hasRole, type Principal } from "@/features/auth";

/** Admins and authors create courses; readers only read. The decision lives here, not in routes or components. */
export function canCreateCourse(principal: Principal): boolean {
	return hasRole(principal, "admin", "author");
}
