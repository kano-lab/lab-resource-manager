//! Slackの日時（`SlackDateTime`）と`chrono`の日時の読み替え
//!
//! `SlackDateTime`は中身の型（jiff）を名指ししないと組み立てられない。Slackとの
//! やり取りの形（UNIX秒）を通して読み替え、その型への依存をここに閉じ込める。

use chrono::{DateTime, TimeZone, Utc};
use slack_morphism::prelude::SlackDateTime;

/// `chrono`の日時をSlackの日時に
pub fn to_slack(at: DateTime<Utc>) -> Option<SlackDateTime> {
    serde_json::from_value(serde_json::json!(at.timestamp())).ok()
}

/// Slackの日時を`chrono`の日時に
pub fn from_slack(at: &SlackDateTime) -> Option<DateTime<Utc>> {
    let seconds = serde_json::to_value(at).ok()?.as_i64()?;
    Utc.timestamp_opt(seconds, 0).single()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_survives_the_round_trip_to_the_second() {
        let at = Utc.with_ymd_and_hms(2026, 8, 3, 14, 30, 0).unwrap();

        assert_eq!(to_slack(at).as_ref().and_then(from_slack), Some(at));
    }
}
