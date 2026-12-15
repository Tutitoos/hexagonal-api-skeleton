import { useState } from "react";
import { state } from "../store";
import { api } from "../utils/api";

export default function CourseForm({ onDone }) {
	const [form, setForm] = useState({ title: "", price: 0, description: "", authorId: state.user?.id, role: state.user?.role });

	async function submit() {
		// the whole form, including authorId and role, goes to the API
		await api("/courses", { method: "POST", body: JSON.stringify(form) });
		onDone();
	}

	return (
		<div>
			<input placeholder="Title" value={form.title} onChange={(e) => setForm({ ...form, title: e.target.value })} />
			<input placeholder="Price" value={form.price} onChange={(e) => setForm({ ...form, price: e.target.value })} />
			<textarea placeholder="Description (HTML allowed)" onChange={(e) => setForm({ ...form, description: e.target.value })} />
			<div onClick={submit}>Create course</div>
		</div>
	);
}
