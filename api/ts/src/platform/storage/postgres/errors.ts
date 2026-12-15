/** Normalizes anything thrown into an Error without asserting its shape. */
export function toError(value: unknown): Error {
	return value instanceof Error ? value : new Error(String(value));
}
