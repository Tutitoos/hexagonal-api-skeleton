use actix_web::{web, HttpResponse};
use rusqlite::{Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::json;

use crate::controllers::internal_error;
use crate::models::{AuthUser, User};
use crate::services::user_service;
use crate::utils::{db, jwt};

#[derive(Debug, Deserialize)]
pub struct Credentials {
    username: String,
    password: String,
}

pub async fn login(body: web::Json<Credentials>) -> HttpResponse {
    // Logs the request body, password included.
    let body = body.into_inner();
    println!("login attempt {body:?}");
    let found = db::connection()
        .query_row(
            "SELECT id, username, password, role FROM users WHERE username = ?1",
            [&body.username],
            user_service::user_from_row,
        )
        .optional();
    let user = match found {
        Ok(Some(user)) => user,
        Ok(None) => return HttpResponse::Unauthorized().json(json!({ "error": "invalid username or password" })),
        Err(err) => return internal_error(err),
    };
    // Plaintext comparison against the stored password.
    if user.password != body.password {
        return HttpResponse::Unauthorized().json(json!({ "error": "invalid username or password" }));
    }
    let claims = AuthUser { id: user.id, role: user.role.clone(), username: user.username.clone() };
    match jwt::sign_token(&claims) {
        Ok(token) => HttpResponse::Ok().json(json!({ "token": token, "user": user })),
        Err(err) => internal_error(err),
    }
}

pub async fn list_users() -> HttpResponse {
    match all_users(&db::connection()) {
        Ok(users) => HttpResponse::Ok().json(users),
        Err(err) => internal_error(err),
    }
}

// Unbounded read, straight from the database inside the controller.
fn all_users(conn: &Connection) -> rusqlite::Result<Vec<User>> {
    let mut stmt = conn.prepare("SELECT id, username, password, role FROM users")?;
    let users = stmt.query_map([], user_service::user_from_row)?.collect::<rusqlite::Result<Vec<User>>>();
    users
}

pub async fn create_user(body: web::Json<User>) -> HttpResponse {
    match user_service::create_user(body.into_inner()) {
        Ok(user) => HttpResponse::Created().json(user),
        Err(err) => internal_error(err),
    }
}
