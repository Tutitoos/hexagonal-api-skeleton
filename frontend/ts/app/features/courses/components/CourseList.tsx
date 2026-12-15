import type { Course } from "../types/course-types";

export function CourseList({ courses, empty }: { courses: Course[]; empty: string }) {
	if (courses.length === 0) return <p>{empty}</p>;
	return (
		<ul className="flex flex-col gap-2">
			{courses.map((course) => (
				<li key={course.id} className="rounded border border-slate-200 p-3">
					{course.title}
				</li>
			))}
		</ul>
	);
}
