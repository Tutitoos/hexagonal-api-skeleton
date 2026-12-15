import type { UserDirectory } from "@/features/auth";
import type { CourseStore } from "@/features/courses";
import { getEnv } from "@/lib/env.server";
import { createInMemoryCourses, createInMemoryUsers } from "./in-memory.server";

export type Services = { users: UserDirectory; courses: CourseStore };

let cached: Services | undefined;

/**
 * The only place adapters are chosen. Real adapters (an HTTP client for your API, for example) go here.
 * Until one exists the app refuses to start outside test mode: a provisional adapter must fail closed.
 */
export function getServices(): Services {
	if (cached) return cached;
	if (!getEnv().testMode) {
		throw new Error(
			"No data source configured: implement the adapters in lib/services or set APP_TEST_MODE=1 (local only)",
		);
	}
	cached = { users: createInMemoryUsers(), courses: createInMemoryCourses() };
	return cached;
}

// Evaluated when the production server loads its build: bad configuration stops the process at boot
// instead of leaving a server that answers /health and fails every page.
getServices();
