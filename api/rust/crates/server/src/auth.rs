//! Authentication: turns the bearer token into the caller's `Context`. Authorization stays in the handlers.

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::header::{AUTHORIZATION, WWW_AUTHENTICATE};
use axum::http::{HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use kit::{Context as Caller, Principal};

/// Verifies a bearer token. The composition root adapts its JWT service to this trait, so the server never sees a
/// token library.
pub trait TokenVerifier: Send + Sync {
    /// # Errors
    /// Returns `InvalidToken` for a token that is malformed, forged or expired.
    fn verify(&self, token: &str) -> Result<Principal, InvalidToken>;
}

/// The one rejection a token can get. It says nothing to the caller about why.
#[derive(Debug, thiserror::Error)]
#[error("invalid or expired token")]
pub struct InvalidToken;

/// No Authorization header is an anonymous caller. A valid bearer token is that principal. Anything else is refused
/// at once, with no business body.
pub(crate) async fn authenticate(
    State(tokens): State<Arc<dyn TokenVerifier>>,
    mut request: Request,
    next: Next,
) -> Response {
    let caller = match request
        .headers()
        .get(AUTHORIZATION)
        .map(|header| verify(tokens.as_ref(), header))
    {
        None => Caller::anonymous(),
        Some(Ok(principal)) => Caller::with_principal(principal),
        Some(Err(_)) => {
            tracing::warn!("token rejected");
            return unauthorized();
        }
    };
    request.extensions_mut().insert(caller);
    next.run(request).await
}

fn verify(tokens: &dyn TokenVerifier, header: &HeaderValue) -> Result<Principal, InvalidToken> {
    let token = header
        .to_str()
        .ok()
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or(InvalidToken)?;
    tokens.verify(token)
}

fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        [(WWW_AUTHENTICATE, "Bearer error=\"invalid_token\"")],
    )
        .into_response()
}
