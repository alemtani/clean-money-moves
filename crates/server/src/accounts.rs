//! `GET` and `PATCH /api/v1/account`: a signed-in player's alias (DESIGN.md §6.3).

use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use uuid::Uuid;

use crate::api::{Account, AccountChange};
use crate::app::AppState;
use crate::auth::Player;
use crate::db::accounts::{self, AliasSet};
use crate::error::ApiErrorResponse;

/// The name an account goes by, the only one other players may see: 3 to 20 letters, numbers,
/// hyphens or underscores. Unique whatever its capitals; the database sees to that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alias(String);

impl Alias {
    pub fn parse(text: &str) -> Option<Alias> {
        let allowed = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        ((3..=20).contains(&text.len()) && text.chars().all(allowed))
            .then(|| Alias(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Aliases for a new account, from a random `seed`: `analyst-` and its last 4 digits, then 5,
    /// and so on to 12, so there's always one nobody has.
    pub fn made_up(seed: Uuid) -> Vec<Alias> {
        (4..=12)
            .map(|digits| {
                let number = seed.as_u128() % 10_u128.pow(digits);
                Alias(format!("analyst-{number:0width$}", width = digits as usize))
            })
            .collect()
    }
}

pub async fn get_account(
    State(state): State<AppState>,
    player: Player,
) -> Result<Json<Account>, ApiErrorResponse> {
    let alias = state
        .db
        .call(move |conn| accounts::alias(conn, &player.id))
        .await?;
    alias
        .map(|alias| Json(Account { alias }))
        .ok_or_else(ApiErrorResponse::not_found)
}

pub async fn patch_account(
    State(state): State<AppState>,
    player: Player,
    body: Result<Json<AccountChange>, JsonRejection>,
) -> Result<Json<Account>, ApiErrorResponse> {
    let Json(change) = body.map_err(|e| ApiErrorResponse::bad_request(e.body_text()))?;
    let alias = Alias::parse(&change.alias).ok_or_else(|| {
        ApiErrorResponse::bad_request(
            "An alias is 3 to 20 letters, numbers, hyphens or underscores.",
        )
    })?;
    let to = alias.clone();
    let set = state
        .db
        .call(move |conn| accounts::set_alias(conn, &player.id, &to))
        .await?;
    match set {
        AliasSet::Done => Ok(Json(Account { alias: alias.0 })),
        AliasSet::Taken => Err(ApiErrorResponse::alias_taken()),
        AliasSet::NoAccount => Err(ApiErrorResponse::not_found()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn made_up_aliases_take_one_more_digit_each_time() {
        // 0xBC614E is 12,345,678.
        let aliases = Alias::made_up(Uuid::from_u128(0xBC_614E));
        let texts: Vec<&str> = aliases.iter().map(Alias::as_str).collect();
        assert_eq!(
            texts,
            [
                "analyst-5678",
                "analyst-45678",
                "analyst-345678",
                "analyst-2345678",
                "analyst-12345678",
                "analyst-012345678",
                "analyst-0012345678",
                "analyst-00012345678",
                "analyst-000012345678",
            ]
        );
        assert!(texts.iter().all(|t| Alias::parse(t).is_some()));
    }
}
