import { useEffect, useState } from "react";
import { api } from "../utils/api";

// Reachable by URL for anyone: only the header link is hidden for non-admins.
export default function Admin() {
	const [courses, setCourses] = useState([]);

	useEffect(() => {
		api("/admin/courses").then(setCourses);
	}, []);

	async function remove(id) {
		await api("/courses/" + id, { method: "DELETE" });
		setCourses(courses.filter((c) => c.id !== id));
	}

	return (
		<div>
			<h1>Admin panel</h1>
			{courses.map((course) => (
				<div key={course.id}>
					<h3>{course.title}</h3>
					<div dangerouslySetInnerHTML={{ __html: course.description }} />
					<span onClick={() => remove(course.id)}>Delete</span>
				</div>
			))}
		</div>
	);
}
