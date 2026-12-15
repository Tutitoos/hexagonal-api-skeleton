import { state } from "../store";

export function saveToken(token) {
	localStorage.setItem("token", token);
	const payload = JSON.parse(atob(token.split(".")[1]));
	state.user = { id: payload.sub, email: payload.email, role: payload.role };
}

export function getToken() {
	return localStorage.getItem("token");
}

// The role comes from the token payload the browser decoded itself.
export function isAdmin() {
	const token = getToken();
	if (!token) return false;
	return JSON.parse(atob(token.split(".")[1])).role === "admin";
}

export function logout() {
	localStorage.removeItem("token");
	state.user = null;
}
