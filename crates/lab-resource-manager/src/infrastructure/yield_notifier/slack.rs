//! Slack DMで、予約が時間を譲ったことを元の予約者へ知らせる

use crate::domain::ports::notifier::NotificationError;
use crate::domain::ports::repositories::IdentityLinkRepository;
use crate::domain::ports::{YieldNotice, YieldNotifier};
use crate::infrastructure::config::{DateFormat, ResourceStyle, TimeStyle};
use crate::infrastructure::notifier::formatter::{format_resources_styled, format_time_styled};
use crate::infrastructure::slack_direct_message::SlackDirectMessenger;
use async_trait::async_trait;
use slack_morphism::prelude::*;
use std::sync::Arc;

/// Slack DMで知らせる実装
pub struct SlackYieldNotifier {
    messenger: SlackDirectMessenger,
}

impl SlackYieldNotifier {
    /// 新しい実装を作成
    pub fn new(
        slack_client: Arc<SlackHyperClient>,
        bot_token: SlackApiToken,
        identity_repo: Arc<dyn IdentityLinkRepository>,
    ) -> Self {
        Self {
            messenger: SlackDirectMessenger::new(slack_client, bot_token, identity_repo),
        }
    }
}

#[async_trait]
impl YieldNotifier for SlackYieldNotifier {
    async fn notify_yielded(&self, notice: &YieldNotice) -> Result<(), NotificationError> {
        let taker = self.messenger.mention(&notice.taker_email).await;
        let text = yield_text(notice, &taker);
        let sent = self
            .messenger
            .send(&notice.holder_email, text, Vec::new())
            .await?;
        tracing::info!(
            channel = %sent.channel,
            ts = %sent.ts,
            recipient = %notice.holder_email.as_str(),
            slot_id = %notice.slot_id.as_str(),
            "sent a yield notice dm"
        );
        Ok(())
    }
}

fn period_text(period: &crate::domain::common::TimePeriod) -> String {
    format_time_styled(period, None, TimeStyle::Smart, DateFormat::Md)
}

/// 知らせの本文（純粋関数、ユニットテスト対象）
fn yield_text(notice: &YieldNotice, taker: &str) -> String {
    let outcome = match (notice.yielded.remaining(), notice.yielded.split_off()) {
        (Some(before), Some(after)) => format!(
            "残った予約: {} と {}（2つの予約に分かれました）",
            period_text(before),
            period_text(after)
        ),
        (Some(remaining), None) => format!("残った予約: {}", period_text(remaining)),
        (None, _) => "予約の時間をすべて譲ったので、この予約はキャンセルされました".to_string(),
    };
    let requirement = notice
        .requirement
        .as_ref()
        .map(|requirement| format!("\n🔎 予約したときの条件: {requirement}"))
        .unwrap_or_default();
    format!(
        "🔁 {taker}さんが重ねて予約したので、譲ってよい予約から {} を譲りました\n\n💻 {}\n📅 元の予約: {}\n{outcome}{requirement}",
        period_text(&notice.taken),
        format_resources_styled(&notice.resources, ResourceStyle::Full),
        period_text(notice.yielded.original()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::aggregates::reservation::value_objects::{Gpu, Resource, Sharing};
    use crate::domain::aggregates::reservation::{OccurrenceKey, Reservation};
    use crate::domain::common::{EmailAddress, TimePeriod};
    use chrono::{TimeZone, Utc};

    fn notice(taken_hours: (u32, u32)) -> YieldNotice {
        let at = |hour| Utc.with_ymd_and_hms(2026, 8, 3, hour, 0, 0).unwrap();
        let gpu = Resource::Gpu(Gpu::new("Thalys".to_string(), 0, "A100".to_string()));
        let holder = EmailAddress::new("holder@example.com".to_string()).unwrap();
        let mut reservation = Reservation::one_time(
            holder,
            TimePeriod::new(at(10), at(18)).unwrap(),
            vec![gpu],
            None,
        )
        .unwrap()
        .with_sharing(Sharing::Yieldable);
        let taken = TimePeriod::new(at(taken_hours.0), at(taken_hours.1)).unwrap();
        let yielded = reservation
            .yield_slot(&OccurrenceKey::Only, &taken)
            .unwrap();
        YieldNotice::new(
            reservation.slot_id(OccurrenceKey::Only),
            reservation.holder_email().clone(),
            EmailAddress::new("taker@example.com".to_string()).unwrap(),
            reservation.resources().to_vec(),
            yielded,
            taken,
            None,
        )
    }

    #[test]
    fn the_text_says_what_was_given_and_what_is_left() {
        let text = yield_text(&notice((14, 20)), "<@U1>");

        assert!(text.contains("<@U1>さんが重ねて予約した"), "{text}");
        assert!(text.contains("残った予約"), "{text}");
        assert!(text.contains("Thalys"), "{text}");
    }

    #[test]
    fn giving_the_middle_says_both_parts_are_kept() {
        let text = yield_text(&notice((12, 14)), "<@U1>");

        assert!(text.contains("2つの予約に分かれました"), "{text}");
    }

    #[test]
    fn giving_everything_says_the_reservation_is_gone() {
        let text = yield_text(&notice((9, 19)), "<@U1>");

        assert!(text.contains("キャンセルされました"), "{text}");
    }
}
