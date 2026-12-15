use actix_web::{App, HttpServer};
use legacy_tickets_rs::{config::CONFIG, routes, utils::db};

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    // Loads the committed .env; values already in the environment win.
    dotenvy::dotenv().ok();
    drop(db::connection());
    let port = CONFIG.port;
    println!("listening on {port}");
    // No timeouts, no graceful shutdown, no security headers.
    HttpServer::new(|| App::new().configure(routes::configure))
        .bind(("0.0.0.0", port))?
        .run()
        .await
}
