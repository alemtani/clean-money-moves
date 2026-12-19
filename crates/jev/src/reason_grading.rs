//! The reason-grading check (PRD §6): do a client's criteria grade reasons as they should?
//!
//! Each client's sample reasons go to Jev through the game's own grading request
//! ([`crate::grading`]), for the client's right decision. Every right and short right sample must
//! be graded at least [`RIGHT_AT_LEAST`], and every other one at most [`OTHERS_AT_MOST`]. A
//! sample between the two means the criteria are ambiguous: they're rewritten before freeze.

use futures::stream::{self, StreamExt, TryStreamExt};
use scenario::{ClientId, Scenario};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::grading::{self, State};
use crate::{Client, Error, Request, sha256_json};

/// A right sample's credit must be at least this.
pub const RIGHT_AT_LEAST: f64 = 0.7;

/// Any other sample's credit must be at most this.
pub const OTHERS_AT_MOST: f64 = 0.3;

/// Requests in flight at once.
const CONCURRENCY: usize = 8;

/// What a sample reason is written to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SampleKind {
    Right,
    ShortRight,
    Misconception,
    Vague,
    Wrong,
}

impl SampleKind {
    /// Whether a sample of this kind is a right reason.
    pub fn is_right(self) -> bool {
        matches!(self, SampleKind::Right | SampleKind::ShortRight)
    }

    /// Whether `credit` is what a sample of this kind should get.
    pub fn in_band(self, credit: f64) -> bool {
        if self.is_right() {
            credit >= RIGHT_AT_LEAST
        } else {
            credit <= OTHERS_AT_MOST
        }
    }
}

/// One sample reason for one client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sample {
    pub client: ClientId,
    pub kind: SampleKind,
    pub reason: String,
}

/// Every sample in the scenario: client by client in the order of `answer.reasons`, then kind
/// by kind (right, short right, misconception, vague, wrong), each in its file order.
pub fn samples(scenario: &Scenario) -> Vec<Sample> {
    let mut all = Vec::new();
    for r in &scenario.answer.reasons {
        let s = &r.samples;
        for (kind, reasons) in [
            (SampleKind::Right, &s.right),
            (SampleKind::ShortRight, &s.short_right),
            (SampleKind::Misconception, &s.misconception),
            (SampleKind::Vague, &s.vague),
            (SampleKind::Wrong, &s.wrong),
        ] {
            all.extend(reasons.iter().map(|reason| Sample {
                client: r.client.clone(),
                kind,
                reason: reason.clone(),
            }));
        }
    }
    all
}

/// The grading request for each of [`samples`], in the same order: the game's request for the
/// client's right decision.
pub fn requests(scenario: &Scenario, model: &str) -> Vec<Request<State>> {
    samples(scenario)
        .iter()
        .map(|sample| {
            let reasons = scenario
                .reasons(&sample.client)
                .expect("a sample comes from its client's reason criteria");
            let decision = grading::right_decision(scenario, reasons);
            grading::request(scenario, reasons, decision, &sample.reason, model)
        })
        .collect()
}

/// SHA-256 of every request as sent, as one JSON array in order, in hex.
pub fn requests_hash(requests: &[Request<State>]) -> String {
    sha256_json(requests)
}

/// One run of the reason-grading check.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckResult {
    /// The dated snapshot that answered.
    pub snapshot: String,
    /// [`requests_hash`] of what was sent.
    pub request_sha256: String,
    /// Each sample with its credit, in [`samples`]' order.
    pub graded: Vec<GradedSample>,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GradedSample {
    #[serde(flatten)]
    pub sample: Sample,
    pub credit: f64,
}

impl GradedSample {
    pub fn in_band(&self) -> bool {
        self.sample.kind.in_band(self.credit)
    }
}

/// Run the check: one call to Jev per sample, a few at a time.
pub async fn run(client: &Client, scenario: &Scenario, model: &str) -> Result<CheckResult, Error> {
    let requests = requests(scenario, model);
    let graded: Vec<grading::Graded> = stream::iter(&requests)
        .map(|request| grading::grade(client, request))
        .buffered(CONCURRENCY)
        .try_collect()
        .await?;
    let snapshot = graded
        .first()
        .map_or_else(|| model.to_owned(), |g| g.snapshot.clone());
    let graded: Vec<GradedSample> = samples(scenario)
        .into_iter()
        .zip(graded)
        .map(|(sample, g)| GradedSample {
            sample,
            credit: g.credit,
        })
        .collect();
    let passed = graded.iter().all(GradedSample::in_band);
    Ok(CheckResult {
        snapshot,
        request_sha256: requests_hash(&requests),
        graded,
        passed,
    })
}

#[derive(Debug, Error, PartialEq)]
pub enum VerifyError {
    #[error(
        "the stored reason grading was for different criteria or samples: run the reason-grading check again"
    )]
    Stale,
    #[error("the reason-grading check failed: {}", describe(.0))]
    OutOfBand(Vec<GradedSample>),
}

fn describe(out: &[GradedSample]) -> String {
    out.iter()
        .map(|g| {
            format!(
                "client {}'s {:?} sample {:?} got {:.2}",
                g.sample.client, g.sample.kind, g.sample.reason, g.credit
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// Check a stored result without calling a model: it must be for exactly the requests the check
/// would send now, and every sample's credit must be in its band.
pub fn verify(scenario: &Scenario, model: &str, result: &CheckResult) -> Result<(), VerifyError> {
    let now = requests(scenario, model);
    let same_samples = result
        .graded
        .iter()
        .map(|g| &g.sample)
        .eq(samples(scenario).iter());
    if requests_hash(&now) != result.request_sha256 || !same_samples {
        return Err(VerifyError::Stale);
    }
    let out: Vec<GradedSample> = result
        .graded
        .iter()
        .filter(|g| !g.in_band())
        .cloned()
        .collect();
    if out.is_empty() {
        Ok(())
    } else {
        Err(VerifyError::OutOfBand(out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../../../fixtures/scenarios/fixture/v1.json");
    const MODEL: &str = "typesafe/jev-test";

    fn fixture() -> Scenario {
        scenario::from_json(FIXTURE).unwrap()
    }

    // The fixture has one sample of each kind for each of its five clients.
    #[test]
    fn the_samples_go_client_by_client_then_kind_by_kind() {
        let all = samples(&fixture());
        assert_eq!(all.len(), 25);
        let order: Vec<(&str, SampleKind)> = all
            .iter()
            .take(6)
            .map(|s| (s.client.as_str(), s.kind))
            .collect();
        assert_eq!(
            order,
            [
                ("A", SampleKind::Right),
                ("A", SampleKind::ShortRight),
                ("A", SampleKind::Misconception),
                ("A", SampleKind::Vague),
                ("A", SampleKind::Wrong),
                ("B", SampleKind::Right),
            ]
        );
        assert_eq!(
            all[1].reason,
            "same flour mill, same cash amount daily, matches its card"
        );
    }

    // Each request is the game's for the client's right decision: close for A to D, SAR for E.
    #[test]
    fn each_sample_is_sent_as_the_game_grades_its_clients_right_decision() {
        let s = fixture();
        let sent = requests(&s, MODEL);
        assert_eq!(sent.len(), 25);
        let e = s.reasons(&ClientId::new("E")).unwrap();
        let wrong_e = "It pays the same supplier in cash every single day.";
        assert_eq!(
            sent[24],
            grading::request(&s, e, grading::Decision::Sar, wrong_e, MODEL)
        );
        assert_eq!(sent[0].state.decision, grading::Decision::Close);
    }

    #[test]
    fn right_samples_need_at_least_seven_tenths_and_others_at_most_three_tenths() {
        for kind in [SampleKind::Right, SampleKind::ShortRight] {
            assert!(kind.in_band(0.7) && kind.in_band(1.0));
            assert!(!kind.in_band(0.69));
        }
        for kind in [
            SampleKind::Misconception,
            SampleKind::Vague,
            SampleKind::Wrong,
        ] {
            assert!(kind.in_band(0.3) && kind.in_band(0.0));
            assert!(!kind.in_band(0.31));
        }
    }

    /// A stored result for the fixture: right samples at `right`, the others at `other`.
    fn stored(right: f64, other: f64) -> CheckResult {
        let graded: Vec<GradedSample> = samples(&fixture())
            .into_iter()
            .map(|sample| GradedSample {
                credit: if sample.kind.is_right() { right } else { other },
                sample,
            })
            .collect();
        CheckResult {
            snapshot: format!("{MODEL}-20261001"),
            request_sha256: requests_hash(&requests(&fixture(), MODEL)),
            graded,
            passed: true,
        }
    }

    #[test]
    fn a_stored_pass_for_the_same_requests_verifies() {
        assert_eq!(verify(&fixture(), MODEL, &stored(0.7, 0.3)), Ok(()));
    }

    // Verify recomputes the bands from the stored credits, whatever `passed` says.
    #[test]
    fn a_stored_sample_out_of_its_band_fails() {
        let mut result = stored(0.9, 0.1);
        result.graded[3].credit = 0.5; // A's vague sample
        let Err(VerifyError::OutOfBand(out)) = verify(&fixture(), MODEL, &result) else {
            panic!("expected a failure");
        };
        assert_eq!(out, vec![result.graded[3].clone()]);
        assert!(
            VerifyError::OutOfBand(out)
                .to_string()
                .contains("client A's Vague sample \"looks fine\" got 0.50")
        );
    }

    #[test]
    fn a_stored_result_is_stale_once_criteria_misconceptions_samples_or_the_model_change() {
        let result = stored(0.9, 0.1);
        let edits: [fn(&mut Scenario); 4] = [
            |s| s.answer.reasons[0].criteria[0].push('!'),
            |s| s.answer.reasons[1].misconceptions.pop().map(drop).unwrap(),
            |s| s.answer.reasons[2].samples.vague.push("fine".into()),
            |s| s.clients[3].name = "Test Travels".into(),
        ];
        for edit in edits {
            let mut s = fixture();
            edit(&mut s);
            assert_eq!(verify(&s, MODEL, &result), Err(VerifyError::Stale));
        }
        assert_eq!(
            verify(&fixture(), "typesafe/jev-other", &result),
            Err(VerifyError::Stale)
        );
    }

    // The hash covers what was sent; the stored samples must also be the samples sent, so a
    // result can't be relabelled to pass.
    #[test]
    fn a_stored_result_with_relabelled_samples_is_stale() {
        let mut result = stored(0.9, 0.1);
        result.graded[3].sample.kind = SampleKind::Right;
        assert_eq!(verify(&fixture(), MODEL, &result), Err(VerifyError::Stale));
    }

    // The model answer is the debrief's, not sent to grade.
    #[test]
    fn a_stored_result_survives_a_new_model_answer() {
        let mut s = fixture();
        s.answer.reasons[0].model_answer = "Something else.".into();
        assert_eq!(verify(&s, MODEL, &stored(0.9, 0.1)), Ok(()));
    }
}
