// The only non-page endpoint: no auth, no data.
export function loader() {
	return Response.json({ ok: true });
}
