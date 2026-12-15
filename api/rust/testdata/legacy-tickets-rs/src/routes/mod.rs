use actix_web::middleware::from_fn;
use actix_web::{web, HttpResponse};
use serde_json::json;

use crate::controllers::{ticket_controller, user_controller};
use crate::middleware::{authenticate, require_auth};

pub mod tickets;

async fn health() -> HttpResponse {
    HttpResponse::Ok().json(json!({ "status": "ok" }))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.app_data(web::JsonConfig::default().limit(50 * 1024 * 1024))
        .route("/health", web::get().to(health))
        .service(
            web::scope("/api/v1")
                .wrap(from_fn(authenticate))
                .route("/login", web::post().to(user_controller::login))
                .service(
                    // Authorization lives only in this gate and nowhere per resource.
                    web::scope("")
                        .wrap(from_fn(require_auth))
                        .service(
                            web::scope("/tickets")
                                .route("", web::get().to(ticket_controller::list))
                                .route("", web::post().to(ticket_controller::create))
                                .route("/{id}", web::get().to(tickets::get_ticket))
                                .route("/{id}", web::delete().to(tickets::delete_ticket))
                                .route("/{id}/close", web::post().to(ticket_controller::close)),
                        )
                        .service(
                            web::scope("/users")
                                .route("", web::get().to(user_controller::list_users))
                                .route("", web::post().to(user_controller::create_user)),
                        ),
                ),
        );
}
