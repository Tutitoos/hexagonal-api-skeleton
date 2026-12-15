use std::env;
use std::sync::LazyLock;

// Global configuration, read once from the environment on first use.
pub struct Config {
    pub port: u16,
    pub db_path: String,
    pub jwt_secret: String,
}

pub static CONFIG: LazyLock<Config> = LazyLock::new(|| Config {
    port: env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(3000),
    db_path: env::var("DB_PATH").unwrap_or_else(|_| "./tickets.db".to_string()),
    jwt_secret: env::var("JWT_SECRET").unwrap_or_else(|_| "secret123".to_string()),
});
