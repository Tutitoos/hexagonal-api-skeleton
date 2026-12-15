import type { ButtonHTMLAttributes } from "react";

export function Button({ className = "", ...props }: ButtonHTMLAttributes<HTMLButtonElement>) {
	return (
		<button
			className={`rounded bg-slate-900 px-3 py-2 text-white hover:bg-slate-700 disabled:opacity-50 ${className}`}
			{...props}
		/>
	);
}
