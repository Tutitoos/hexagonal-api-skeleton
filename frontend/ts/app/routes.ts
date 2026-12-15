import { index, route, type RouteConfig } from "@react-router/dev/routes";

export default [
	index("routes/root-redirect.ts"),
	route("health", "routes/health.ts"),
	route(":locale", "routes/locale-layout.tsx", [
		index("routes/site-home.tsx"),
		route("login", "routes/login.tsx"),
		route("logout", "routes/logout.ts"),
		route("app", "routes/dash-layout.tsx", [
			index("routes/dash-courses.tsx"),
			route("courses/new", "routes/dash-courses-new.tsx"),
		]),
	]),
] satisfies RouteConfig;
