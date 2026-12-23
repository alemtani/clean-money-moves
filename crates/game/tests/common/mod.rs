//! Shared by the integration tests: the hand-written fixture, loaded once.

use std::path::Path;
use std::sync::OnceLock;

use scenario::Scenario;

pub fn fixture() -> &'static Scenario {
    static FIXTURE: OnceLock<Scenario> = OnceLock::new();
    FIXTURE.get_or_init(|| {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/scenarios/fixture/v1.json");
        scenario::load_file(&path).expect("the fixture loads")
    })
}

/// The fixture with E's laundering starting on day 3 (t21), so that the game opens on day 3:
/// EXPECTED.md, "Opening later".
#[allow(dead_code)] // Not every test binary that shares this module opens a case late.
pub fn opening_on_day_3() -> Scenario {
    let mut late = fixture().clone();
    let from_day_3 = ["t21", "t22", "t29", "t30", "t36"];
    late.answer.laundering_txns = from_day_3.map(scenario::TxnId::new).into();
    late
}

/// The fixture with its scenario-only view parts built, once.
#[allow(dead_code)] // Not every test binary that shares this module builds views.
pub fn prepared() -> &'static game::Prepared {
    static PREPARED: OnceLock<game::Prepared> = OnceLock::new();
    PREPARED.get_or_init(|| game::Prepared::new(fixture().clone()))
}

/// The fixture view of `game`, as game `g1`.
#[allow(dead_code)] // Not every test binary that shares this module builds views.
pub fn view_of(game: &game::Game) -> game::view::GameView {
    game::build_view(prepared(), &game::GameId::new("g1"), game)
}
