use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};

use crate::config::CONFIG;
use crate::models::AuthUser;

pub fn sign_token(claims: &AuthUser) -> jsonwebtoken::errors::Result<String> {
    let key = EncodingKey::from_secret(CONFIG.jwt_secret.as_bytes())?;
    encode(&Header::default(), claims, &key)
}

// Expiry, issuer and audience are never checked, and the claims are trusted as decoded.
pub fn verify_token(token: &str) -> jsonwebtoken::errors::Result<AuthUser> {
    let mut validation = Validation::default();
    validation.validate_exp = false;
    validation.required_spec_claims.clear();
    let key = DecodingKey::from_secret(CONFIG.jwt_secret.as_bytes())?;
    Ok(decode::<AuthUser>(token, &key, &validation)?.claims)
}
