use serde::{Deserialize, Serialize};

// Persistence row, also sent to clients as-is (password included), and the body of POST /users:
// the client picks the role and the id.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    #[serde(default)]
    pub id: i64,
    pub username: String,
    pub password: String,
    #[serde(default = "default_role")]
    pub role: String,
}

fn default_role() -> String {
    "customer".to_string()
}

// Claims carried by the JWT, and the identity of the request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthUser {
    pub id: i64,
    pub role: String,
    pub username: String,
}
