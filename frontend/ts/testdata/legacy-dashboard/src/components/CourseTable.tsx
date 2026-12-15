import { isAdmin } from "../utils/auth";
import { formatPrice } from "../utils/helpers";

export default function CourseTable({ courses, authors }) {
	return (
		<table>
			<tbody>
				{courses.map((course, i) => (
					<tr key={i}>
						<td>{course.title}</td>
						<td>{authors[course.authorId]?.name}</td>
						<td>{formatPrice(course.price)}</td>
						<td>
							{/* business rule in the view: only admins see expensive courses' actions */}
							{(course.price <= 100 || isAdmin()) && <span onClick={() => alert("Edit " + course.id)}>Edit</span>}
						</td>
					</tr>
				))}
			</tbody>
		</table>
	);
}
