//! `GET /api/v1/scenarios`: the case list (DESIGN.md §6.4). Each case is one the player may play,
//! at its scenario's current version; a player's status on it comes from replaying their game, and
//! its score from the game's stored grading.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use game::Game;
use game::view::Grading;

use crate::access::Access;
use crate::api::{CaseList, CaseListItem, CaseScore, CaseStatus};
use crate::app::AppState;
use crate::auth::Player;
use crate::db::{self, StoredGame};
use crate::error::ApiErrorResponse;
use crate::games::LoadedGame;
use crate::grading::from_stored;
use crate::store::{LoadedScenario, ScenarioStore};

/// A player's game and its grading, if that has started.
struct PlayedGame {
    stored: StoredGame,
    grading: Option<Grading>,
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
                    let grading = db::grading(conn, &game)?.map(from_stored);
                    let stored = db::with_actions(conn, game)?;
                    Ok(PlayedGame { stored, grading })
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
        score: game.and_then(|g| g.grading.as_ref()).map(case_score),
    })
}

/// Playing or ended, by replaying the game on the version it's pinned to.
fn status(store: &ScenarioStore, game: &StoredGame) -> Result<CaseStatus, ApiErrorResponse> {
    Ok(match LoadedGame::replay(store, game)?.game {
        Game::Playing { .. } => CaseStatus::Playing,
        Game::Ended { .. } => CaseStatus::Ended,
    })
}

/// The score, or where its grading stands, in words.
fn case_score(grading: &Grading) -> CaseScore {
    let text = match grading {
        Grading::NotNeeded { score } | Grading::Ready { score } => {
            format!("Score: {}", score.total)
        }
        Grading::Pending => "Grading your reasons…".to_owned(),
        Grading::Failed => "Your score isn't ready yet".to_owned(),
    };
    CaseScore {
        text,
        check_again_ms: grading.check_again_ms(),
    }
}
