use serde::{Deserialize, Serialize};

/// An account as the UI sees it. The cookie is deliberately absent.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub user_id: i64,
    pub username: String,
    pub display_name: String,
    pub alias: Option<String>,
    pub notes: String,
    pub favourite: bool,
    pub group_id: Option<String>,
    pub profile_id: Option<String>,
    pub cookie_valid: bool,
    pub last_validated_at: Option<i64>,
    pub last_launched_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Account {
    pub fn label(&self) -> &str {
        self.alias
            .as_deref()
            .filter(|a| !a.is_empty())
            .unwrap_or(&self.username)
    }
}

/// The user-editable part of an account.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountUpdate {
    pub alias: Option<String>,
    pub notes: String,
    pub favourite: bool,
    pub group_id: Option<String>,
    pub profile_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: String,
    pub name: String,
    pub color: Option<String>,
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupInput {
    pub name: String,
    pub color: Option<String>,
}
