//! Configuration: one validated value read from `APP_*` environment variables. Defaults are safe for production;
//! local conveniences (dev JWT secret, playground, introspection, local database URL) need `APP_ENV=local`.

use std::collections::HashMap;
use std::str::FromStr;
use std::time::Duration;

use telemetry::Exporter;

/// Used only when `APP_ENV=local` and `APP_JWTSECRET` is empty.
pub const DEV_JWT_SECRET: &str = "local-dev-secret-change-me-0123456789";
const MIN_SECRET_BYTES: usize = 32;
const LOCAL_DB_URL: &str = "postgres://app:app@localhost:5432/app";

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("invalid configuration: {0}")]
    Invalid(String),
    #[error("APP_JWTSECRET must be set to at least {MIN_SECRET_BYTES} bytes outside APP_ENV=local")]
    JwtSecret,
    #[error("APP_DBURL is required outside APP_ENV=local")]
    DbUrl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Env {
    Local,
    Production,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub env: Env,
    pub host: String,
    pub port: u16,
    pub shutdown_timeout: Duration,
    pub db_url: String,
    pub db_timeout: Duration,
    pub db_pool_max: u32,
    pub db_migrate: bool,
    /// Where the SQL migrations live at runtime (the image copies them next to the binary).
    pub migrations_dir: String,
    pub gql_complexity_limit: usize,
    pub gql_depth_limit: usize,
    pub gql_request_timeout: Duration,
    pub outbox_interval: Duration,
    pub mcp_enabled: bool,
    pub otel_enabled: bool,
    pub otel_exporter: Exporter,
    pub otel_sample_ratio: f64,
    pub service_name: String,
    pub service_version: String,
    pub jwt_secret: String,
    pub jwt_issuer: String,
    pub jwt_audience: String,
}

impl Config {
    /// Reads the process environment.
    ///
    /// # Errors
    /// Returns a readable error (never containing the secret) when a value is unsafe, missing or malformed.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_map(&std::env::vars().collect())
    }

    /// # Errors
    /// See [`Config::from_env`].
    pub fn from_map(vars: &HashMap<String, String>) -> Result<Self, ConfigError> {
        let get = |key: &str| vars.get(key).map(String::as_str);
        let env = match get("APP_ENV").unwrap_or("production") {
            "local" => Env::Local,
            "production" => Env::Production,
            other => {
                return Err(ConfigError::Invalid(format!(
                    "APP_ENV: expected local or production, got {other}"
                )));
            }
        };
        let local = env == Env::Local;

        let mut secret = get("APP_JWTSECRET").unwrap_or_default().to_owned();
        if secret.is_empty() && local {
            DEV_JWT_SECRET.clone_into(&mut secret);
        }
        if secret.len() < MIN_SECRET_BYTES {
            return Err(ConfigError::JwtSecret);
        }
        let db_url = match get("APP_DBURL") {
            Some(url) if !url.is_empty() => url.to_owned(),
            _ if local => LOCAL_DB_URL.to_owned(),
            _ => return Err(ConfigError::DbUrl),
        };

        Ok(Self {
            env,
            host: get("APP_HOST").unwrap_or("0.0.0.0").to_owned(),
            port: parse(get("APP_PORT"), "APP_PORT", 8080)?,
            shutdown_timeout: duration(get("APP_SHUTDOWNTIMEOUT"), "APP_SHUTDOWNTIMEOUT", "10s")?,
            db_url,
            db_timeout: duration(get("APP_DBTIMEOUT"), "APP_DBTIMEOUT", "5s")?,
            db_pool_max: parse(get("APP_DBPOOLMAX"), "APP_DBPOOLMAX", 10)?,
            db_migrate: flag(get("APP_DBMIGRATE"), "APP_DBMIGRATE")?,
            migrations_dir: get("APP_MIGRATIONSDIR").unwrap_or("sql/migrations").to_owned(),
            gql_complexity_limit: parse(get("APP_GQLCOMPLEXITYLIMIT"), "APP_GQLCOMPLEXITYLIMIT", 300)?,
            gql_depth_limit: parse(get("APP_GQLDEPTHLIMIT"), "APP_GQLDEPTHLIMIT", 8)?,
            gql_request_timeout: duration(get("APP_GQLREQUESTTIMEOUT"), "APP_GQLREQUESTTIMEOUT", "10s")?,
            outbox_interval: duration(get("APP_OUTBOXINTERVAL"), "APP_OUTBOXINTERVAL", "500ms")?,
            mcp_enabled: flag(get("APP_MCPENABLED"), "APP_MCPENABLED")?,
            otel_enabled: flag(get("APP_OTELENABLED"), "APP_OTELENABLED")?,
            otel_exporter: Exporter::from_str(get("APP_OTELEXPORTER").unwrap_or("otlp"))
                .map_err(|e| ConfigError::Invalid(format!("APP_OTELEXPORTER: {e}")))?,
            otel_sample_ratio: ratio(get("APP_OTELSAMPLERATIO"))?,
            service_name: get("APP_SERVICENAME").unwrap_or("hexagonal-api").to_owned(),
            service_version: get("APP_SERVICEVERSION").unwrap_or("dev").to_owned(),
            jwt_secret: secret,
            jwt_issuer: get("APP_JWTISSUER").unwrap_or("hexagonal-api").to_owned(),
            jwt_audience: get("APP_JWTAUDIENCE").unwrap_or("hexagonal-api").to_owned(),
        })
    }
}

fn parse<T: FromStr>(value: Option<&str>, key: &str, default: T) -> Result<T, ConfigError> {
    value.map_or(Ok(default), |v| {
        v.parse()
            .map_err(|_| ConfigError::Invalid(format!("{key}: cannot parse {v:?}")))
    })
}

fn flag(value: Option<&str>, key: &str) -> Result<bool, ConfigError> {
    match value.unwrap_or("false") {
        "true" => Ok(true),
        "false" => Ok(false),
        other => Err(ConfigError::Invalid(format!(
            "{key}: expected true or false, got {other:?}"
        ))),
    }
}

fn ratio(value: Option<&str>) -> Result<f64, ConfigError> {
    let ratio: f64 = parse(value, "APP_OTELSAMPLERATIO", 1.0)?;
    if (0.0..=1.0).contains(&ratio) {
        Ok(ratio)
    } else {
        Err(ConfigError::Invalid(format!(
            "APP_OTELSAMPLERATIO: {ratio} is outside 0..=1"
        )))
    }
}

/// "500ms", "10s", "2m", "1h".
fn duration(value: Option<&str>, key: &str, default: &str) -> Result<Duration, ConfigError> {
    let text = value.unwrap_or(default);
    let invalid = || ConfigError::Invalid(format!("{key}: invalid duration {text:?} (use 500ms, 10s, 2m or 1h)"));
    let split = text.find(|c: char| !c.is_ascii_digit()).ok_or_else(invalid)?;
    let (digits, unit) = text.split_at(split);
    let n: u64 = digits.parse().map_err(|_| invalid())?;
    match unit {
        "ms" => Ok(Duration::from_millis(n)),
        "s" => Ok(Duration::from_secs(n)),
        "m" => Ok(Duration::from_secs(n * 60)),
        "h" => Ok(Duration::from_secs(n * 3600)),
        _ => Err(invalid()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "0123456789abcdef0123456789abcdef";

    fn vars(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
    }

    fn production() -> Vec<(&'static str, &'static str)> {
        vec![("APP_DBURL", "postgres://u:p@db:5432/app"), ("APP_JWTSECRET", SECRET)]
    }

    #[test]
    fn every_optional_adapter_is_off_by_default() {
        let config = Config::from_map(&vars(&production())).unwrap();
        assert_eq!(config.env, Env::Production);
        assert!(!config.mcp_enabled && !config.otel_enabled && !config.db_migrate);
    }

    #[test]
    fn switches_turn_on_by_environment() {
        let mut pairs = production();
        pairs.extend([
            ("APP_MCPENABLED", "true"),
            ("APP_OTELENABLED", "true"),
            ("APP_DBMIGRATE", "true"),
        ]);
        let config = Config::from_map(&vars(&pairs)).unwrap();
        assert!(config.mcp_enabled && config.otel_enabled && config.db_migrate);
    }

    #[test]
    fn a_forgotten_app_env_is_production_so_nothing_local_leaks() {
        assert_eq!(Config::from_map(&HashMap::new()).unwrap_err(), ConfigError::JwtSecret);
    }

    #[test]
    fn a_missing_or_short_secret_is_refused_outside_local_without_printing_it() {
        let short = vars(&[("APP_DBURL", "postgres://x"), ("APP_JWTSECRET", "short-secret-value")]);
        let error = Config::from_map(&short).unwrap_err();
        assert_eq!(error, ConfigError::JwtSecret);
        assert!(!error.to_string().contains("short-secret-value"));
        assert_eq!(
            Config::from_map(&vars(&[("APP_DBURL", "postgres://x")])).unwrap_err(),
            ConfigError::JwtSecret
        );
    }

    #[test]
    fn a_missing_database_url_is_refused_outside_local() {
        assert_eq!(
            Config::from_map(&vars(&[("APP_JWTSECRET", SECRET)])).unwrap_err(),
            ConfigError::DbUrl
        );
    }

    #[test]
    fn local_falls_back_to_a_dev_secret_and_a_local_database() {
        let config = Config::from_map(&vars(&[("APP_ENV", "local")])).unwrap();
        assert_eq!(config.jwt_secret, DEV_JWT_SECRET);
        assert!(config.db_url.contains("localhost"));
    }

    #[test]
    fn malformed_values_name_their_variable() {
        for (key, value) in [
            ("APP_PORT", "70000"),
            ("APP_MCPENABLED", "yes"),
            ("APP_DBTIMEOUT", "soon"),
            ("APP_OTELSAMPLERATIO", "2"),
            ("APP_OTELEXPORTER", "jaeger"),
        ] {
            let mut pairs = production();
            pairs.push((key, value));
            let message = Config::from_map(&vars(&pairs)).unwrap_err().to_string();
            assert!(message.contains(key), "{key}: {message}");
        }
    }

    #[test]
    fn durations_understand_their_units() {
        assert_eq!(duration(Some("500ms"), "k", "1s"), Ok(Duration::from_millis(500)));
        assert_eq!(duration(Some("2m"), "k", "1s"), Ok(Duration::from_secs(120)));
        assert_eq!(duration(Some("1h"), "k", "1s"), Ok(Duration::from_secs(3600)));
        assert!(duration(Some("10"), "k", "1s").is_err());
    }
}
