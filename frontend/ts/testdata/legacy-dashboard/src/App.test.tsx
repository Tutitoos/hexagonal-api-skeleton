import { render } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { expect, it } from "vitest";
import App from "./App";

it("renders", () => {
	const { container } = render(
		<MemoryRouter>
			<App />
		</MemoryRouter>,
	);
	expect(container).toBeTruthy();
});
