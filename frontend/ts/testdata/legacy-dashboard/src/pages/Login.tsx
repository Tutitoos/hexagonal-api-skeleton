import { useState } from "react";
import { api } from "../utils/api";
import { saveToken } from "../utils/auth";
import { getQueryParam } from "../utils/helpers";

export default function Login() {
	const [email, setEmail] = useState("");
	const [password, setPassword] = useState("");
	const [error, setError] = useState("");

	async function submit() {
		try {
			const { token } = await api("/login", { method: "POST", body: JSON.stringify({ email, password }) });
			saveToken(token);
			window.location.href = getQueryParam("next") || "/";
		} catch (e) {
			setError(e.message);
		}
	}

	return (
		<div>
			<h1>Iniciar sesión</h1>
			<input placeholder="Email" value={email} onChange={(e) => setEmail(e.target.value)} />
			<input placeholder="Password" type="password" value={password} onChange={(e) => setPassword(e.target.value)} />
			{error && <p>{error}</p>}
			<div onClick={submit}>Login</div>
		</div>
	);
}
