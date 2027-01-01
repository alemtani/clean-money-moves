//! `GET /api/v1/scenarios`: the case list (DESIGN.md §6.4). Each case is one the player may play,
//! at its scenario's current version; a player's status on it comes from replaying their game, and
//! its score is the one
//! stored when the game ended.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use game::Game;

use crate::access::Access;
use crate::api::{CaseList, CaseListItem, CaseStatus};
use crate::app::AppState;
use crate::auth::Player;
use crate::db::{self, StoredGame};
use crate::error::ApiErrorResponse;
use crate::games::LoadedGame;
use crate::store::{LoadedScenario, ScenarioStore};

/// A player's game, and its score once it has ended.
struct PlayedGame {
    stored: StoredGame,
    total: Option<u32>,
}

pub async fn list_cases(
    State(state): State<AppState>,
    player: Player,
) -> Result<Json<CaseList>, ApiErrorResponse> {
    let testers = Arc::clone(&state.testers);
    let (access, games) = state
        .db
        .call(move |conn| {
            let games = db::owned_games(conn, &player.id)?
                .into_iter()
                .map(|game| {
                    let total = db::total(conn, &game)?;
                    let stored = db::with_actions(conn, game)?;
                    Ok(PlayedGame { stored, total })
                })
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok((Access::of(conn, &testers, &player.id)?, games))
        })
        .await?;
    let cases = state
        .scenarios
        .cases()
        .filter(|loaded| access.can_play(loaded.is_practice()))
        .map(|loaded| case_item(&state.scenarios, loaded, access, &games))
        .collect::<Result<_, _>>()?;
    Ok(Json(CaseList { cases }))
}

fn case_item(
    store: &ScenarioStore,
    loaded: &LoadedScenario,
    access: Access,
    games: &[PlayedGame],
) -> Result<CaseListItem, ApiErrorResponse> {
    let header = loaded.prepared.header();
    let game = games
        .iter()
        .find(|g| g.stored.game.scenario_id() == loaded.id());
    Ok(CaseListItem {
        scenario_id: header.scenario_id.clone(),
        title: header.title.clone(),
        bank_name: header.bank_name.clone(),
        country: header.country.clone(),
        status: game.map_or(Ok(CaseStatus::NotStarted), |g| status(store, &g.stored))?,
        game_id: game.map(|g| g.stored.game.id().clone()),
        can_start_over: game.is_some() && access.can_start_over(loaded.is_practice()),
        score: game
            .and_then(|g| g.total)
            .map(|total| format!("Score: {total}")),
    })
}

/// Playing or ended, by replaying the game on the version it's pinned to.
fn status(store: &ScenarioStore, game: &StoredGame) -> Result<CaseStatus, ApiErrorResponse> {
    Ok(match LoadedGame::replay(store, game)?.game {
        Game::Playing { .. } => CaseStatus::Playing,
        Game::Ended { .. } => CaseStatus::Ended,
    })
}
