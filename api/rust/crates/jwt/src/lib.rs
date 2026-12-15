//! HS256 JWT issuing and verification. Only this crate knows the token library.
//! shortcut: HS256 with one shared secret, upgrade to asymmetric signing (`RS256` or `ES256`) when an external identity provider signs tokens.
//!
//! Public surface:
//! - `JwtService::new(secret: &[u8], issuer: &str, audience: &str) -> Result<JwtService, ConfigError>`
//! - `JwtService::verify(&self, token: &str) -> Result<kit::Principal, InvalidToken>`
//! - `JwtService::sign(&self, subject: &str, roles: &[&str], ttl_seconds: u64) -> Result<String, SignError>`
//! - `MIN_SECRET_BYTES`
//!
//! Verification requires `exp` and `sub`, checks issuer and audience, allows no leeway, and accepts HS256 only.

use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode, get_current_timestamp};
use kit::Principal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

pub const MIN_SECRET_BYTES: usize = 32;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("JWT secret must be at least 32 bytes")]
    ShortSecret,
    #[error("JWT key rejected: {0}")]
    Key(#[from] jsonwebtoken::errors::Error),
}

#[derive(Debug, Error, PartialEq, Eq)]
#[error("invalid or expired token")]
pub struct InvalidToken;

#[derive(Debug, Error)]
#[error("token signing failed")]
pub struct SignError(#[source] jsonwebtoken::errors::Error);

#[derive(Debug, Serialize, Deserialize)]
struct Claims {
    sub: String,
    iss: String,
    aud: String,
    exp: u64,
    /// Kept as a JSON value: a `roles` claim that is not a list of strings yields no roles, it does not fail the token.
    #[serde(default)]
    roles: Value,
}

pub struct JwtService {
    encoding: EncodingKey,
    decoding: DecodingKey,
    validation: Validation,
    issuer: String,
    audience: String,
}

impl JwtService {
    /// # Errors
    /// `ConfigError::ShortSecret` when `secret` is shorter than `MIN_SECRET_BYTES`.
    pub fn new(secret: &[u8], issuer: &str, audience: &str) -> Result<Self, ConfigError> {
        if secret.len() < MIN_SECRET_BYTES {
            return Err(ConfigError::ShortSecret);
        }
        let mut validation = Validation::new(Algorithm::HS256);
        validation.leeway = 0;
        validation.set_issuer(&[issuer]);
        validation.set_audience(&[audience]);
        Ok(Self {
            encoding: EncodingKey::from_secret(secret)?,
            decoding: DecodingKey::from_secret(secret)?,
            validation,
            issuer: issuer.to_owned(),
            audience: audience.to_owned(),
        })
    }

    /// # Errors
    /// `InvalidToken` for any failure: malformed, wrong algorithm, bad signature, expired, wrong issuer or audience,
    /// or a missing `sub` or `exp`.
    pub fn verify(&self, token: &str) -> Result<Principal, InvalidToken> {
        let data = decode::<Claims>(token, &self.decoding, &self.validation).map_err(|_| InvalidToken)?;
        let roles = match data.claims.roles {
            Value::Array(items) => items
                .into_iter()
                .filter_map(|item| match item {
                    Value::String(role) => Some(role),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        Ok(Principal {
            subject: data.claims.sub,
            roles,
        })
    }

    /// # Errors
    /// `SignError` when the token cannot be encoded.
    pub fn sign(&self, subject: &str, roles: &[&str], ttl_seconds: u64) -> Result<String, SignError> {
        let claims = Claims {
            sub: subject.to_owned(),
            iss: self.issuer.clone(),
            aud: self.audience.clone(),
            exp: get_current_timestamp() + ttl_seconds,
            roles: Value::Array(roles.iter().map(|role| Value::String((*role).to_owned())).collect()),
        };
        encode(&Header::new(Algorithm::HS256), &claims, &self.encoding).map_err(SignError)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const SECRET: &[u8] = b"0123456789abcdef0123456789abcdef";

    fn service() -> JwtService {
        JwtService::new(SECRET, "issuer", "audience").expect("valid config")
    }

    /// Signs any claims with any algorithm name, to build tokens `sign` would never produce.
    fn forge(algorithm: Algorithm, claims: &Value, secret: &[u8]) -> String {
        let key = EncodingKey::from_secret(secret).expect("key");
        encode(&Header::new(algorithm), claims, &key).expect("encodes")
    }

    fn now() -> u64 {
        get_current_timestamp()
    }

    fn valid_claims() -> Value {
        json!({ "sub": "user-1", "iss": "issuer", "aud": "audience", "exp": now() + 3600, "roles": ["admin"] })
    }

    #[test]
    fn a_signed_token_verifies_to_its_principal() {
        let token = service().sign("user-1", &["admin", "author"], 3600).expect("signed");
        let principal = service().verify(&token).expect("verified");
        assert_eq!(
            principal,
            Principal {
                subject: "user-1".into(),
                roles: vec!["admin".into(), "author".into()]
            }
        );
    }

    #[test]
    fn a_roles_claim_that_is_not_a_list_of_strings_yields_no_roles() {
        let claims = json!({ "sub": "u", "iss": "issuer", "aud": "audience", "exp": now() + 60, "roles": "admin" });
        let principal = service()
            .verify(&forge(Algorithm::HS256, &claims, SECRET))
            .expect("verified");
        assert!(principal.roles.is_empty());
    }

    #[test]
    fn rejects_each_kind_of_bad_token() {
        let svc = service();
        let mut expired = valid_claims();
        expired["exp"] = json!(now() - 60);
        let mut no_exp = valid_claims();
        no_exp.as_object_mut().expect("object").remove("exp");
        let mut no_sub = valid_claims();
        no_sub.as_object_mut().expect("object").remove("sub");
        let mut wrong_issuer = valid_claims();
        wrong_issuer["iss"] = json!("evil");
        let mut wrong_audience = valid_claims();
        wrong_audience["aud"] = json!("evil");

        let cases = [
            ("expired", forge(Algorithm::HS256, &expired, SECRET)),
            ("without exp", forge(Algorithm::HS256, &no_exp, SECRET)),
            ("without sub", forge(Algorithm::HS256, &no_sub, SECRET)),
            (
                "signed with another secret",
                forge(Algorithm::HS256, &valid_claims(), b"ffffffffffffffffffffffffffffffff"),
            ),
            ("from another issuer", forge(Algorithm::HS256, &wrong_issuer, SECRET)),
            ("for another audience", forge(Algorithm::HS256, &wrong_audience, SECRET)),
            (
                "with another HMAC algorithm",
                forge(Algorithm::HS512, &valid_claims(), SECRET),
            ),
            ("that is not a token", "garbage".to_owned()),
        ];
        for (name, token) in cases {
            assert_eq!(svc.verify(&token), Err(InvalidToken), "token {name} must be rejected");
        }
    }

    #[test]
    fn a_token_with_alg_none_is_rejected() {
        let header = b64url(br#"{"alg":"none","typ":"JWT"}"#);
        let payload = b64url(valid_claims().to_string().as_bytes());
        let token = format!("{header}.{payload}.");
        assert_eq!(service().verify(&token), Err(InvalidToken));
    }

    #[test]
    fn a_tampered_payload_fails_the_signature_check() {
        let token = service().sign("user-1", &["author"], 3600).expect("signed");
        let mut parts: Vec<&str> = token.split('.').collect();
        let forged_payload = b64url(valid_claims().to_string().as_bytes());
        parts[1] = &forged_payload;
        assert_eq!(service().verify(&parts.join(".")), Err(InvalidToken));
    }

    #[test]
    fn refuses_a_secret_shorter_than_32_bytes() {
        assert!(matches!(
            JwtService::new(b"short", "issuer", "audience"),
            Err(ConfigError::ShortSecret)
        ));
    }

    #[test]
    fn accepts_a_secret_of_exactly_32_bytes() {
        assert!(JwtService::new(&SECRET[..MIN_SECRET_BYTES], "issuer", "audience").is_ok());
    }

    /// Unpadded base64url, the JWT segment encoding.
    fn b64url(bytes: &[u8]) -> String {
        const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
            let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
            for i in 0..=chunk.len() {
                let index = ((n >> (18 - 6 * i)) & 0x3f) as usize;
                out.push(char::from(ALPHABET[index]));
            }
        }
        out
    }
}
