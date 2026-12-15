import { getToken } from "./auth";

const API_URL = import.meta.env.VITE_API_URL;
const API_KEY = import.meta.env.VITE_API_KEY;

export async function api(path: string, options: any = {}) {
	const headers = {
		"Content-Type": "application/json",
		"X-Api-Key": API_KEY,
		Authorization: "Bearer " + getToken(),
		...options.headers,
	};
	console.log("request", API_URL + path, headers);
	const res = await fetch(API_URL + path, { ...options, headers });
	if (!res.ok) throw new Error(await res.text());
	return res.json();
}
