//! The JSON wire format of the API's own requests, responses and errors (DESIGN.md §6.4).
//! Expected JSON is written out by hand.

use game::GameId;
use scenario::ScenarioId;
use serde_json::json;
use server::api::*;

fn to_value<T: serde::Serialize>(t: &T) -> serde_json::Value {
    serde_json::to_value(t).unwrap()
}

#[test]
fn creating_a_player_returns_its_token() {
    assert_eq!(
        to_value(&CreateSessionResponse {
            token: "tok".into()
        }),
        json!({ "token": "tok" })
    );
}

#[test]
fn the_case_list_has_this_shape() {
    let list = CaseList {
        cases: vec![
            CaseListItem {
                scenario_id: ScenarioId::new("fixture"),
                title: "Five on Fixture Street".into(),
                bank_name: "Fixture Bank".into(),
                country: "United Kingdom".into(),
                status: CaseStatus::Playing,
                game_id: Some(GameId::new("g-1")),
                can_start_over: true,
                score: None,
            },
            CaseListItem {
                scenario_id: ScenarioId::new("28"),
                title: "Five on the High Street".into(),
                bank_name: "Bank of Somewhere".into(),
                country: "United Kingdom".into(),
                status: CaseStatus::NotStarted,
                game_id: None,
                can_start_over: false,
                score: None,
            },
            CaseListItem {
                scenario_id: ScenarioId::new("30"),
                title: "Five by the Sea".into(),
                bank_name: "Bank of Elsewhere".into(),
                country: "United Kingdom".into(),
                status: CaseStatus::Ended,
                game_id: Some(GameId::new("g-2")),
                can_start_over: false,
                score: Some(CaseScore {
                    text: "Grading your reasons…".into(),
                    check_again_ms: Some(1000),
                }),
            },
        ],
    };
    assert_eq!(
        to_value(&list),
        json!({ "cases": [
            {
                "scenario_id": "fixture", "title": "Five on Fixture Street",
                "bank_name": "Fixture Bank", "country": "United Kingdom",
                "status": "playing", "game_id": "g-1", "can_start_over": true
            },
            {
                "scenario_id": "28", "title": "Five on the High Street",
                "bank_name": "Bank of Somewhere", "country": "United Kingdom",
                "status": "not_started", "game_id": null, "can_start_over": false
            },
            {
                "scenario_id": "30", "title": "Five by the Sea",
                "bank_name": "Bank of Elsewhere", "country": "United Kingdom",
                "status": "ended", "game_id": "g-2", "can_start_over": false,
                "score": { "text": "Grading your reasons…", "check_again_ms": 1000 }
            }
        ]})
    );
    assert_eq!(to_value(&CaseStatus::Ended), json!("ended"));
}

#[test]
fn errors_carry_a_code_and_message() {
    let err = ApiError {
        code: ErrorCode::IllegalAction,
        message: "there is no client Z".into(),
        game_id: None,
        current_view: None,
    };
    assert_eq!(
        to_value(&err),
        json!({
            "code": "illegal_action",
            "message": "there is no client Z",
            "game_id": null,
            "current_view": null
        })
    );
}

#[test]
fn every_error_code_is_snake_case() {
    let codes = [
        ErrorCode::Unauthorized,
        ErrorCode::NotFound,
        ErrorCode::BadRequest,
        ErrorCode::GameExists,
        ErrorCode::GameInProgress,
        ErrorCode::PreconditionRequired,
        ErrorCode::VersionMismatch,
        ErrorCode::IllegalAction,
        ErrorCode::FeedbackNotFailed,
        ErrorCode::RetryLimit,
        ErrorCode::SignInRefused,
        ErrorCode::SignInUnavailable,
        ErrorCode::AliasTaken,
        ErrorCode::Internal,
    ];
    assert_eq!(
        to_value(&codes),
        json!([
            "unauthorized",
            "not_found",
            "bad_request",
            "game_exists",
            "game_in_progress",
            "precondition_required",
            "version_mismatch",
            "illegal_action",
            "feedback_not_failed",
            "retry_limit",
            "sign_in_refused",
            "sign_in_unavailable",
            "alias_taken",
            "internal"
        ])
    );
}
