//! The day's queue (PRD §3.2, DESIGN.md §6.1): which clients are waiting and in what order, and
//! which of their alerts the player hasn't settled. It's worked out from the alerts and the
//! player's turns, never stored.

use std::ops::{Range, RangeInclusive};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::alerts::open_days;
use crate::model::{AlertId, ClientId, Day, Minute, Scenario};

/// What the player does about the client in front of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Decision {
    /// See them again tomorrow, if they still have an alert.
    Watch,
    Close,
    Report,
}

impl Decision {
    /// Whether it settles the alerts the client has that day.
    fn settles(self) -> bool {
        match self {
            Decision::Watch => false,
            Decision::Close | Decision::Report => true,
        }
    }
}

/// One decision the player made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub day: Day,
    pub client: ClientId,
    pub decision: Decision,
}

/// A scenario's alerts as the queue needs them, worked out once.
#[derive(Debug)]
pub struct Alerts(Vec<OpenAlert>);

/// An alert with the days it's open. It's new on the first.
#[derive(Debug)]
struct OpenAlert {
    id: AlertId,
    client: ClientId,
    days: RangeInclusive<Day>,
    /// When it opened on its first day.
    minute: Minute,
}

impl Alerts {
    pub fn new(scenario: &Scenario) -> Self {
        let mut days = open_days(scenario);
        let mut alerts: Vec<OpenAlert> = scenario
            .alerts
            .iter()
            .filter_map(|alert| {
                Some(OpenAlert {
                    id: alert.id.clone(),
                    client: alert.client.clone(),
                    days: days.remove(&alert.id)?,
                    minute: alert.updates.first()?.minute,
                })
            })
            .collect();
        // Stable: alerts that open at the same minute keep the scenario's order.
        alerts.sort_by_key(|alert| (*alert.days.start(), alert.minute));
        Alerts(alerts)
    }

    /// `client`'s alerts open on `day` that the turns before it didn't settle, in the order they
    /// opened.
    pub fn unsettled<'a>(
        &'a self,
        client: &'a ClientId,
        day: Day,
        turns: &'a [Turn],
    ) -> impl Iterator<Item = &'a AlertId> {
        self.unsettled_alerts(day, turns)
            .filter(move |alert| alert.client == *client)
            .map(|alert| &alert.id)
    }

    /// The clients waiting when `day` starts, in order: those still waiting from the day before,
    /// then those with a new alert, by the time of their first.
    pub fn queue(&self, day: Day, turns: &[Turn]) -> Vec<&ClientId> {
        (1..=day).fold(Vec::new(), |waiting, day| {
            self.next_queue(waiting, day, turns)
        })
    }

    /// The client in front of the player on `day`: the first in its queue without a turn that day.
    pub fn front(&self, day: Day, turns: &[Turn]) -> Option<&ClientId> {
        let seen = |client: &ClientId| turns.iter().any(|t| t.day == day && t.client == *client);
        let queue = self.queue(day, turns);
        queue.into_iter().find(|client| !seen(client))
    }

    /// The first of `days` with someone in the queue.
    pub fn next_day(&self, mut days: Range<Day>, turns: &[Turn]) -> Option<Day> {
        days.find(|&day| !self.queue(day, turns).is_empty())
    }

    /// The queue on `day`, from the one the day before.
    fn next_queue<'a>(
        &'a self,
        mut queue: Vec<&'a ClientId>,
        day: Day,
        turns: &[Turn],
    ) -> Vec<&'a ClientId> {
        queue.retain(|client| {
            let settled_yesterday = turns
                .iter()
                .any(|t| t.day + 1 == day && t.client == **client && t.decision.settles());
            // One settled yesterday leaves, and comes in again below if they have a new alert.
            !settled_yesterday
                && self
                    .unsettled_alerts(day, turns)
                    .any(|alert| alert.client == **client)
        });
        for alert in self.0.iter().filter(|alert| *alert.days.start() == day) {
            if !queue.contains(&&alert.client) {
                queue.push(&alert.client);
            }
        }
        queue
    }

    fn unsettled_alerts<'a>(
        &'a self,
        day: Day,
        turns: &'a [Turn],
    ) -> impl Iterator<Item = &'a OpenAlert> {
        self.0.iter().filter(move |alert| {
            let settled = turns.iter().any(|t| {
                t.client == alert.client
                    && t.decision.settles()
                    && t.day < day
                    && alert.days.contains(&t.day)
            });
            alert.days.contains(&day) && !settled
        })
    }
}
