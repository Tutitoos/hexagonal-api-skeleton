import { useEffect, useState } from "react";
import CourseForm from "../components/CourseForm";
import CourseTable from "../components/CourseTable";
import { state } from "../store";
import { api } from "../utils/api";

export default function Dashboard() {
	const [courses, setCourses] = useState([]);
	const [authors, setAuthors] = useState({});

	useEffect(() => {
		api("/courses").then(async (list) => {
			setCourses(list);
			state.courses = list;
			// one request per course
			const found = {};
			for (const course of list) {
				found[course.authorId] = await api("/authors/" + course.authorId);
			}
			setAuthors(found);
		});
	}, []);

	return (
		<div>
			<h1>Mis cursos</h1>
			<CourseTable courses={courses} authors={authors} />
			<h2>New course</h2>
			<CourseForm onDone={() => window.location.reload()} />
		</div>
	);
}
