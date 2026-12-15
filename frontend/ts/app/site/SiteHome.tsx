import { Link } from "react-router";

/** Public surface: no imports from features, shared components or the store. Text arrives as props. */
export function SiteHome({ title, tagline, enter, to }: { title: string; tagline: string; enter: string; to: string }) {
	return (
		<main className="mx-auto max-w-xl p-12 text-center">
			<h1 className="mb-3 text-4xl font-bold">{title}</h1>
			<p className="mb-6 text-slate-600">{tagline}</p>
			<Link className="underline" to={to}>
				{enter}
			</Link>
		</main>
	);
}
