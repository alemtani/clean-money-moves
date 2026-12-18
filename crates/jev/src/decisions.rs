//! The Decisions API: request and response types, the HTTP client and Jev's confidence.

use std::collections::BTreeMap;
use std::time::Duration;

use serde::ser::SerializeMap;
use serde::{Deserialize, Serialize, Serializer};
use sha2::{Digest, Sha256};
use thiserror::Error;

/// OpenRouter's Decisions API (alpha).
pub const DECISIONS_URL: &str = "https://openrouter.ai/api/alpha/decisions";

/// The dated Jev snapshot every request names (DECISIONS.md, "Senior analyst game (design)").
/// Changing it makes every stored check result stale, so the checks run again.
pub const SNAPSHOT: &str = "typesafe/jev-1.14-20261014";

/// A Decisions API request: what Jev reads (`state`) and what it answers (`questions`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Request<S> {
    pub model: String,
    pub state: S,
    pub questions: BTreeMap<String, Question>,
}

/// One question to Jev.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Question {
    /// Pick one of `criteria`'s options; the answer gives each a probability.
    Choice {
        instructions: String,
        criteria: Options,
    },
    /// A yes/no question; the answer is the probability of yes.
    Noul { instructions: String },
}

/// A choice's options, each key with its guidance, sent as a JSON object in this order.
#[derive(Debug, Clone, PartialEq)]
pub struct Options(pub Vec<(String, String)>);

impl Serialize for Options {
    fn serialize<Z: Serializer>(&self, serializer: Z) -> Result<Z::Ok, Z::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (key, guidance) in &self.0 {
            map.serialize_entry(key, guidance)?;
        }
        map.end()
    }
}

/// The parts of a Decisions API response the checks read.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Response {
    /// The dated snapshot that answered, e.g. `typesafe/jev-1.13-20260917`.
    pub model: String,
    pub answers: BTreeMap<String, Answer>,
}

/// One question's answer.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Answer {
    /// The question's type, or `refusal`.
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub probabilities: Option<BTreeMap<String, f64>>,
    /// A noul's probability of yes.
    #[serde(default)]
    pub noul: Option<f64>,
}

#[derive(Debug, Error, PartialEq)]
pub enum Error {
    #[error("the Decisions API answered HTTP {status}: {body}")]
    Http { status: u16, body: String },
    #[error("couldn't reach the Decisions API: {0}")]
    Transport(String),
    #[error("the Decisions API's answer isn't readable: {0}")]
    Parse(String),
    #[error("{answered} answered, not the pinned {pinned}")]
    WrongModel { pinned: String, answered: String },
    #[error("no answer to {0}")]
    MissingAnswer(String),
    #[error("Jev refused to answer {0}")]
    Refusal(String),
    #[error("the probability for {question} is {probability}, outside 0 to 1")]
    BadProbability { question: String, probability: f64 },
    #[error("the probabilities for {question} don't match its options: {probabilities:?}")]
    BadProbabilities {
        question: String,
        probabilities: BTreeMap<String, f64>,
    },
}

/// A Decisions API client: one URL and one API key, kept off the browser.
pub struct Client {
    http: reqwest::Client,
    url: String,
    key: String,
}

impl Client {
    pub fn new(url: impl Into<String>, key: impl Into<String>, timeout: Duration) -> Self {
        let http = reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .expect("a TLS backend is compiled in");
        Self {
            http,
            url: url.into(),
            key: key.into(),
        }
    }

    /// Send a request. Fails unless the model that answered is the one asked for, or a dated
    /// snapshot of it.
    pub async fn decide<S: Serialize>(&self, request: &Request<S>) -> Result<Response, Error> {
        let transport = |e: reqwest::Error| Error::Transport(e.to_string());
        let reply = self
            .http
            .post(&self.url)
            .bearer_auth(&self.key)
            .json(request)
            .send()
            .await
            .map_err(transport)?;
        let status = reply.status();
        let body = reply.text().await.map_err(transport)?;
        if !status.is_success() {
            return Err(Error::Http {
                status: status.as_u16(),
                body,
            });
        }
        let response: Response =
            serde_json::from_str(&body).map_err(|e| Error::Parse(e.to_string()))?;
        if !response.model.starts_with(&request.model) {
            return Err(Error::WrongModel {
                pinned: request.model.clone(),
                answered: response.model,
            });
        }
        Ok(response)
    }
}

impl Response {
    /// A question's answer, unless it's missing or refused.
    fn answer(&self, question: &str) -> Result<&Answer, Error> {
        let answer = self
            .answers
            .get(question)
            .ok_or_else(|| Error::MissingAnswer(question.to_owned()))?;
        if answer.kind == "refusal" {
            return Err(Error::Refusal(question.to_owned()));
        }
        Ok(answer)
    }

    /// A noul question's probability of yes, in 0–1.
    pub fn noul(&self, question: &str) -> Result<f64, Error> {
        let answer = self.answer(question)?;
        let probability = match (answer.kind.as_str(), answer.noul) {
            ("noul", Some(p)) => p,
            _ => return Err(Error::Parse(format!("{question} isn't a noul answer"))),
        };
        if !(0.0..=1.0).contains(&probability) {
            return Err(Error::BadProbability {
                question: question.to_owned(),
                probability,
            });
        }
        Ok(probability)
    }

    /// The probabilities of a choice question's answer, one for every option and each in 0–1.
    pub fn choice(
        &self,
        question: &str,
        options: &Options,
    ) -> Result<BTreeMap<String, f64>, Error> {
        let answer = self.answer(question)?;
        let probabilities = match (answer.kind.as_str(), &answer.probabilities) {
            ("choice", Some(p)) => p.clone(),
            _ => return Err(Error::Parse(format!("{question} isn't a choice answer"))),
        };
        let keys_match = probabilities.len() == options.0.len()
            && options.0.iter().all(|(k, _)| probabilities.contains_key(k));
        let in_range = probabilities.values().all(|p| (0.0..=1.0).contains(p));
        if !(keys_match && in_range) {
            return Err(Error::BadProbabilities {
                question: question.to_owned(),
                probabilities,
            });
        }
        Ok(probabilities)
    }
}

/// SHA-256 of a value's JSON, as a request is sent, in hex.
pub fn sha256_json<T: Serialize + ?Sized>(value: &T) -> String {
    let bytes = serde_json::to_vec(value).expect("the value serializes");
    Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Jev's confidence in a choice over `n` options: how far the top probability stands above an
/// even split, 0 at an even split and 1 at certainty (https://docs.typesafe.ai/confidence).
pub fn confidence(probabilities: &BTreeMap<String, f64>, n: usize) -> f64 {
    let top = probabilities.values().copied().fold(0.0, f64::max);
    // (top − 1/n) ÷ (1 − 1/n), as (n·top − 1) ÷ (n − 1): the same value, with less rounding,
    // so a top share of exactly 0.6 over five options is exactly 0.5.
    #[allow(clippy::cast_precision_loss)] // n is a handful of options
    let n = n as f64;
    (n * top - 1.0) / (n - 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn probabilities(pairs: &[(&str, f64)]) -> BTreeMap<String, f64> {
        pairs.iter().map(|(k, p)| ((*k).to_owned(), *p)).collect()
    }

    fn options(keys: &[&str]) -> Options {
        Options(
            keys.iter()
                .map(|k| ((*k).to_owned(), format!("client {k}")))
                .collect(),
        )
    }

    fn response(json: serde_json::Value) -> Response {
        serde_json::from_value(json).unwrap()
    }

    // TypeSafe's worked examples (https://docs.typesafe.ai/confidence): three options.
    #[test]
    fn confidence_matches_typesafes_examples() {
        let close = |a: f64, b: f64| (a - b).abs() < 1e-12;
        assert!(close(
            confidence(&probabilities(&[("a", 0.6), ("b", 0.3), ("c", 0.1)]), 3),
            0.4
        ));
        assert!(close(
            confidence(&probabilities(&[("a", 0.6), ("b", 0.2), ("c", 0.2)]), 3),
            0.4
        ));
        assert!(close(
            confidence(&probabilities(&[("a", 1.0), ("b", 0.0), ("c", 0.0)]), 3),
            1.0
        ));
        let third = 1.0 / 3.0;
        assert!(close(
            confidence(
                &probabilities(&[("a", third), ("b", third), ("c", third)]),
                3
            ),
            0.0
        ));
    }

    // Five clients: a top share of 0.6 is a confidence of exactly 0.5 (DECISIONS.md).
    #[test]
    fn five_options_with_a_top_share_of_point_six_is_confidence_one_half() {
        let p = probabilities(&[("A", 0.1), ("B", 0.1), ("C", 0.6), ("D", 0.1), ("E", 0.1)]);
        assert!((confidence(&p, 5) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn options_serialize_as_an_object_in_their_own_order() {
        let json = serde_json::to_string(&options(&["E", "A"])).unwrap();
        assert_eq!(json, r#"{"E":"client E","A":"client A"}"#);
    }

    #[test]
    fn choice_reads_every_options_probability() {
        let r = response(serde_json::json!({
            "model": "typesafe/jev-1.14-20261001",
            "answers": { "q": { "type": "choice", "choice": "A", "confidence": 0.2,
                "probabilities": { "A": 0.6, "B": 0.4 }, "evidence": [] } }
        }));
        let got = r.choice("q", &options(&["A", "B"])).unwrap();
        assert_eq!(got, probabilities(&[("A", 0.6), ("B", 0.4)]));
    }

    #[test]
    fn choice_fails_on_a_missing_answer_or_a_refusal() {
        let r = response(serde_json::json!({
            "model": "m", "answers": { "other": { "type": "refusal" } }
        }));
        let opts = options(&["A", "B"]);
        assert_eq!(r.choice("q", &opts), Err(Error::MissingAnswer("q".into())));
        assert_eq!(
            r.choice("other", &opts),
            Err(Error::Refusal("other".into()))
        );
    }

    #[test]
    fn choice_fails_on_an_answer_of_another_type() {
        let r = response(serde_json::json!({
            "model": "m", "answers": { "q": { "type": "noul", "noul": 0.5 } }
        }));
        assert!(matches!(
            r.choice("q", &options(&["A"])),
            Err(Error::Parse(_))
        ));
    }

    #[test]
    fn choice_fails_unless_probabilities_cover_exactly_the_options_within_0_to_1() {
        let opts = options(&["A", "B"]);
        for bad in [
            probabilities(&[("A", 1.0)]),
            probabilities(&[("A", 0.5), ("B", 0.25), ("C", 0.25)]),
            probabilities(&[("A", 0.5), ("X", 0.5)]),
            probabilities(&[("A", 1.5), ("B", -0.5)]),
            probabilities(&[("A", -0.1), ("B", 0.9)]),
        ] {
            let r = response(serde_json::json!({
                "model": "m", "answers": { "q": { "type": "choice", "probabilities": bad } }
            }));
            assert_eq!(
                r.choice("q", &opts),
                Err(Error::BadProbabilities {
                    question: "q".into(),
                    probabilities: bad.clone()
                }),
            );
        }
    }

    // TypeSafe's noul: a yes/no question whose answer is the probability of yes
    // (https://docs.typesafe.ai/primitives/noul).
    #[test]
    fn a_noul_question_is_its_type_and_instructions() {
        let q = Question::Noul {
            instructions: "Is it?".into(),
        };
        assert_eq!(
            serde_json::to_value(&q).unwrap(),
            serde_json::json!({ "type": "noul", "instructions": "Is it?" })
        );
    }

    #[test]
    fn noul_reads_the_probability_of_yes() {
        let r = response(serde_json::json!({
            "model": "m", "answers": { "q": { "type": "noul", "noul": 0.83 } }
        }));
        assert_eq!(r.noul("q"), Ok(0.83));
    }

    #[test]
    fn noul_accepts_exactly_0_and_1_and_nothing_outside() {
        for (p, ok) in [(0.0, true), (1.0, true), (-0.01, false), (1.01, false)] {
            let r = response(serde_json::json!({
                "model": "m", "answers": { "q": { "type": "noul", "noul": p } }
            }));
            let want = if ok {
                Ok(p)
            } else {
                Err(Error::BadProbability {
                    question: "q".into(),
                    probability: p,
                })
            };
            assert_eq!(r.noul("q"), want, "{p}");
        }
    }

    #[test]
    fn noul_fails_on_a_missing_answer_a_refusal_or_another_type() {
        let r = response(serde_json::json!({
            "model": "m", "answers": {
                "refused": { "type": "refusal" },
                "picked": { "type": "choice", "probabilities": { "A": 1.0 } },
                "empty": { "type": "noul" }
            }
        }));
        assert_eq!(r.noul("q"), Err(Error::MissingAnswer("q".into())));
        assert_eq!(r.noul("refused"), Err(Error::Refusal("refused".into())));
        assert!(matches!(r.noul("picked"), Err(Error::Parse(_))));
        assert!(matches!(r.noul("empty"), Err(Error::Parse(_))));
    }

    #[test]
    fn choice_accepts_probabilities_of_exactly_0_and_1() {
        let p = probabilities(&[("A", 0.0), ("B", 1.0)]);
        let r = response(serde_json::json!({
            "model": "m", "answers": { "q": { "type": "choice", "probabilities": p } }
        }));
        assert_eq!(r.choice("q", &options(&["A", "B"])), Ok(p));
    }
}
