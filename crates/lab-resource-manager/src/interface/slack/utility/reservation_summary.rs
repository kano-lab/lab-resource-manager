//! 予約の要約（対象リソースと期間）の構築
//!
//! 予約チャンネルへの通知と、操作へのフィードバックで時刻やリソースの書き方が変わると、
//! 同じ予約の話をしていることが読み手に伝わりにくくなる。対象リソースに設定された
//! 通知設定（タイムゾーン・フォーマットスタイル）を流用して見え方を揃える。

use crate::domain::read_models::ReservedSlotView;
use crate::infrastructure::config::ResourceConfig;
use crate::infrastructure::notifier::formatter::{format_resources_styled, format_time_styled};

/// 予約の対象リソースと期間を2行にまとめる
///
/// 複数リソースをまとめた予約では先頭のリソースの通知設定を使う。
/// 1件の予約が複数の設定にまたがることは通常なく、見え方を1つに決める必要があるため。
pub fn build(slot: &ReservedSlotView, resource_config: &ResourceConfig) -> String {
    let notification = slot
        .resources()
        .first()
        .map(|resource| resource_config.get_notifications_for_resource(resource))
        .unwrap_or_default()
        .into_iter()
        .next();

    let customization = notification
        .as_ref()
        .map(|config| config.customization())
        .unwrap_or_default();
    let timezone = notification
        .as_ref()
        .and_then(|config| config.timezone())
        .map(str::to_string);

    format!(
        "💻 {}\n📅 {}",
        format_resources_styled(slot.resources(), customization.format.resource_style),
        format_time_styled(
            slot.time_period(),
            timezone.as_deref(),
            customization.format.time_style,
            customization.format.date_format,
        )
    )
}

/// 予約の対象リソース・期間に、備考があれば備考を足した要約
///
/// 操作の結果として本人に返すときに使う。何を押さえたかを、通知を待たずに確かめられる。
pub fn build_with_notes(slot: &ReservedSlotView, resource_config: &ResourceConfig) -> String {
    let summary = build(slot, resource_config);
    match slot.notes().filter(|notes| !notes.is_empty()) {
        Some(notes) => format!("{summary}\n📝 {notes}"),
        None => summary,
    }
}

/// 予約枠を読み直して要約にする。読めなければ予約枠のIDだけを書く
///
/// 予約や変更は済んでいるので、要約を作れなくても失敗にはしない。
pub async fn describe<R>(
    app: &crate::interface::slack::app::SlackApp<R>,
    slot_id: &crate::domain::aggregates::reservation::value_objects::ReservedSlotId,
) -> String
where
    R: crate::domain::ports::repositories::ReservationRepository
        + crate::domain::ports::repositories::ReservedSlotQuery
        + Send
        + Sync
        + 'static,
{
    match app.usecases().get_reserved_slot.execute(slot_id).await {
        Ok(slot) => build_with_notes(&slot, app.resource_config()),
        Err(e) => {
            tracing::warn!(error = %e, "reading the reserved slot back for the result failed");
            format!("予約枠: {}", slot_id.as_str())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::aggregates::reservation::value_objects::{Gpu, Resource};
    use crate::domain::common::EmailAddress;
    use crate::domain::common::TimePeriod;
    use crate::infrastructure::config::{DeviceConfig, ServerConfig};
    use chrono::{TimeZone, Utc};

    fn config() -> ResourceConfig {
        ResourceConfig {
            servers: vec![ServerConfig {
                name: "Thalys".to_string(),
                devices: vec![DeviceConfig {
                    id: 0,
                    model: "A100".to_string(),
                    memory_gb: None,
                }],
                notifications: vec![],
                nvlink: Vec::new(),
            }],
            rooms: vec![],
        }
    }

    fn slot() -> ReservedSlotView {
        slot_with(None)
    }

    fn slot_with(notes: Option<&str>) -> ReservedSlotView {
        let start = Utc.with_ymd_and_hms(2024, 1, 15, 10, 0, 0).unwrap();
        let end = Utc.with_ymd_and_hms(2024, 1, 15, 12, 0, 0).unwrap();
        crate::testing::reserved_slot_of_new_one_time_reservation(
            EmailAddress::new("holder@example.com".to_string()).unwrap(),
            TimePeriod::new(start, end).unwrap(),
            vec![Resource::Gpu(Gpu::new(
                "Thalys".to_string(),
                0,
                "A100".to_string(),
            ))],
            notes.map(str::to_string),
        )
        .unwrap()
    }

    #[test]
    fn the_summary_names_the_resource_and_the_period() {
        let summary = build(&slot(), &config());

        assert!(
            summary.contains("Thalys"),
            "対象リソースが分かる: {summary}"
        );
        assert_eq!(summary.lines().count(), 2, "1行に詰めない: {summary}");
    }

    #[test]
    fn the_result_adds_the_notes_when_there_are_some() {
        let with_notes = build_with_notes(&slot_with(Some("評価の続き")), &config());
        assert!(with_notes.contains("📝 評価の続き"), "{with_notes}");
        assert!(with_notes.contains("Thalys"), "{with_notes}");

        let without = build_with_notes(&slot(), &config());
        assert!(!without.contains("📝"), "{without}");
    }
}
