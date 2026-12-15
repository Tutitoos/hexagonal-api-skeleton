import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { CourseList } from "../../components/CourseList";

describe("CourseList", () => {
	it("shows the empty message when there are no courses", () => {
		render(<CourseList courses={[]} empty="No courses yet" />);
		expect(screen.getByText("No courses yet")).toBeInTheDocument();
	});

	it("renders one item per course", () => {
		render(
			<CourseList
				courses={[
					{ id: "1", title: "Go", authorId: "a" },
					{ id: "2", title: "Rust", authorId: "a" },
				]}
				empty="none"
			/>,
		);
		expect(screen.getAllByRole("listitem")).toHaveLength(2);
	});
});
