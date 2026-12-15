import { Link } from "react-router-dom";
import { isAdmin, logout } from "../utils/auth";

export default function Header() {
	return (
		<header>
			<Link to="/">Courses</Link>
			{isAdmin() && <Link to="/admin">Admin</Link>}
			<span onClick={() => logout()}>Sign out</span>
		</header>
	);
}
