import { Route, Routes } from "react-router-dom";
import Header from "./components/Header";
import Admin from "./pages/Admin";
import Dashboard from "./pages/Dashboard";
import Login from "./pages/Login";

export default function App() {
	return (
		<div>
			<Header />
			<Routes>
				<Route path="/" element={<Dashboard />} />
				<Route path="/login" element={<Login />} />
				<Route path="/admin" element={<Admin />} />
			</Routes>
		</div>
	);
}
