// Persistence row, also sent to clients as-is (password included).
export interface User {
  id: number;
  username: string;
  password: string;
  role: string;
}

export interface AuthUser {
  id: number;
  role: string;
  username: string;
}
