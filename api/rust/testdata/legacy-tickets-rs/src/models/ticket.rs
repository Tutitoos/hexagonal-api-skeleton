use serde::{Deserialize, Serialize};

// Persistence row, also the body of POST /tickets: every column the client sends is taken as-is.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ticket {
    pub id: Option<i64>,
    pub title: String,
    pub description: Option<String>,
    #[serde(default = "default_status")]
    pub status: String,
    #[serde(default = "default_priority")]
    pub priority: String,
    pub assignee_id: Option<i64>,
    pub customer_id: Option<i64>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

fn default_status() -> String {
    "open".to_string()
}

fn default_priority() -> String {
    "normal".to_string()
}
