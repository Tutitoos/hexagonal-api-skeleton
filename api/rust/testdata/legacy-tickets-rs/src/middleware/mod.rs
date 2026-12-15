use actix_web::body::{BoxBody, MessageBody};
use actix_web::dev::{ServiceRequest, ServiceResponse};
use actix_web::http::header::AUTHORIZATION;
use actix_web::middleware::Next;
use actix_web::{Error, HttpMessage, HttpResponse};
use serde_json::json;

use crate::models::AuthUser;
use crate::utils::jwt;

// Authentication only: attaches the verified identity when a token is sent. It never decides access.
pub async fn authenticate(req: ServiceRequest, next: Next<impl MessageBody + 'static>) -> Result<ServiceResponse<BoxBody>, Error> {
    // Logs the full headers, Authorization included.
    println!("{} {} {:?}", req.method(), req.uri(), req.headers());
    if let Some(header) = req.headers().get(AUTHORIZATION) {
        let token = header.to_str().unwrap_or_default().replace("Bearer ", "");
        match jwt::verify_token(&token) {
            Ok(user) => {
                req.extensions_mut().insert::<AuthUser>(user);
            }
            Err(err) => {
                let res = HttpResponse::Unauthorized().json(json!({ "error": err.to_string() }));
                return Ok(req.into_response(res));
            }
        }
    }
    Ok(next.call(req).await?.map_into_boxed_body())
}

// Route-scope gate: checks that someone is logged in, not what they may touch.
pub async fn require_auth(req: ServiceRequest, next: Next<impl MessageBody + 'static>) -> Result<ServiceResponse<BoxBody>, Error> {
    if req.extensions().get::<AuthUser>().is_none() {
        let res = HttpResponse::Unauthorized().json(json!({ "error": "unauthenticated" }));
        return Ok(req.into_response(res));
    }
    Ok(next.call(req).await?.map_into_boxed_body())
}
