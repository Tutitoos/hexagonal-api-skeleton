// Global mutable config, read once when the module loads.
export const config = {
  port: process.env.PORT || 3000,
  dbPath: process.env.DB_PATH || "./tickets.db",
  jwtSecret: process.env.JWT_SECRET || "secret123",
};
