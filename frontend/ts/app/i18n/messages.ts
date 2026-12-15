import type { Locale } from "./locales";

const en = {
	"site.title": "Courses",
	"site.tagline": "A small reference app for the feature-first frontend skeleton.",
	"site.enter": "Open the app",
	"login.title": "Sign in",
	"login.email": "Email",
	"login.password": "Password",
	"login.submit": "Sign in",
	"login.invalid": "Invalid email or password",
	"app.title": "Courses",
	"app.new": "New course",
	"app.empty": "No courses yet",
	"app.logout": "Sign out",
	"course.title": "Title",
	"course.submit": "Create course",
	"course.error.TITLE_REQUIRED": "A title is required",
	"course.error.TITLE_TOO_LONG": "The title is too long",
	"course.error.FORBIDDEN": "You are not allowed to create courses",
} as const;

export type MessageKey = keyof typeof en;

// Typed against `en`: a missing or extra key in another locale does not compile.
const es: Record<MessageKey, string> = {
	"site.title": "Cursos",
	"site.tagline": "Una app de referencia pequeña para el esqueleto de frontend por features.",
	"site.enter": "Abrir la app",
	"login.title": "Iniciar sesión",
	"login.email": "Correo",
	"login.password": "Contraseña",
	"login.submit": "Entrar",
	"login.invalid": "Correo o contraseña no válidos",
	"app.title": "Cursos",
	"app.new": "Nuevo curso",
	"app.empty": "Aún no hay cursos",
	"app.logout": "Cerrar sesión",
	"course.title": "Título",
	"course.submit": "Crear curso",
	"course.error.TITLE_REQUIRED": "El título es obligatorio",
	"course.error.TITLE_TOO_LONG": "El título es demasiado largo",
	"course.error.FORBIDDEN": "No tienes permiso para crear cursos",
};

const catalogs: Record<Locale, Record<MessageKey, string>> = { en, es };

export function translate(locale: Locale, key: MessageKey): string {
	return catalogs[locale][key];
}

export function isMessageKey(key: string): key is MessageKey {
	return Object.hasOwn(en, key);
}
