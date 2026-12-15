//! Prints a development JWT: `cargo run -p api --bin devtoken -- --sub <uuid> --roles admin,author [--ttl 3600]`.
//! It signs with `APP_JWTSECRET`, or with the insecure dev secret when `APP_ENV=local`.

use std::collections::HashMap;
use std::process::ExitCode;

use api::config::{Config, DEV_JWT_SECRET};

#[allow(clippy::print_stdout, clippy::print_stderr)]
fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let (mut sub, mut roles, mut ttl) = (None, String::new(), 3600_u64);
    while let Some(flag) = args.next() {
        match (flag.as_str(), args.next()) {
            ("--sub", Some(value)) => sub = Some(value),
            ("--roles", Some(value)) => roles = value,
            ("--ttl", Some(value)) => ttl = value.parse().unwrap_or(ttl),
            _ => {
                eprintln!("usage: devtoken --sub <uuid> [--roles admin,author] [--ttl seconds]");
                return ExitCode::from(2);
            }
        }
    }
    let Some(sub) = sub else {
        eprintln!("usage: devtoken --sub <uuid> [--roles admin,author] [--ttl seconds]");
        return ExitCode::from(2);
    };

    let mut vars: HashMap<String, String> = std::env::vars().collect();
    vars.entry("APP_ENV".to_owned()).or_insert_with(|| "local".to_owned());
    let config = match Config::from_map(&vars) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    if config.jwt_secret == DEV_JWT_SECRET {
        eprintln!("using the insecure local dev secret (set APP_JWTSECRET to sign for another environment)");
    }
    let roles: Vec<&str> = roles.split(',').filter(|r| !r.is_empty()).collect();
    match auth::JwtService::new(config.jwt_secret.as_bytes(), &config.jwt_issuer, &config.jwt_audience)
        .map_err(|e| e.to_string())
        .and_then(|jwt| jwt.sign(&sub, &roles, ttl).map_err(|e| e.to_string()))
    {
        Ok(token) => {
            println!("{token}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
