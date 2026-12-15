// Global mutable state, written from anywhere.
export const state: any = {
	user: null,
	courses: [],
	theme: localStorage.getItem("theme") || "light",
};

export function setTheme(theme) {
	state.theme = theme;
	localStorage.setItem("theme", theme);
}
