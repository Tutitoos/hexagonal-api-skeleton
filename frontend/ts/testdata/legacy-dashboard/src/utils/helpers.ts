export function formatPrice(n) {
	return "$" + n.toFixed(2);
}

export function truncate(s, n) {
	return s.length > n ? s.slice(0, n) + "..." : s;
}

export function getQueryParam(name) {
	return new URLSearchParams(window.location.search).get(name);
}
