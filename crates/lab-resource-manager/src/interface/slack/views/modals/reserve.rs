//! 予約枠の変更モーダルビルダー

use crate::domain::read_models::ReservedSlotView;
use crate::interface::slack::constants::*;
use chrono::Local;
use slack_morphism::prelude::*;

/// 予約枠の変更用のモーダルを作成
///
/// 今の期間と備考を入れた状態で開く。変更できるのは期間と備考だけなので、リソースは
/// 選ぶ欄ではなく表示だけにする（選び直すと別のフォームに作り直されてしまう、という
/// 入口もなくなる）。
///
/// # 引数
/// * `slot` - 変更する予約枠
/// * `summary` - 予約枠の要約（対象リソースと期間）
pub fn create_update_modal(slot: &ReservedSlotView, summary: &str) -> SlackView {
    let start = slot.time_period().start().with_timezone(&Local);
    let end = slot.time_period().end().with_timezone(&Local);

    let mut blocks: Vec<SlackBlock> = vec![SlackBlock::Section(
        SlackSectionBlock::new().with_text(md!(summary.to_string())),
    )];
    add_datetime_blocks(
        &mut blocks,
        &start.format("%Y-%m-%d").to_string(),
        &start.format("%H:%M").to_string(),
        &end.format("%Y-%m-%d").to_string(),
        &end.format("%H:%M").to_string(),
    );
    blocks.push(notes_block(slot.notes().map(String::as_str)));

    SlackView::Modal(
        SlackModalView::new(pt!("予約更新"), blocks)
            .with_callback_id(CALLBACK_RESERVE_UPDATE.into())
            .with_submit(pt!("更新"))
            .with_close(pt!("キャンセル"))
            .with_private_metadata(slot.id().as_str().to_string()),
    )
}

/// 備考の入力欄（任意）
fn notes_block(initial: Option<&str>) -> SlackBlock {
    let mut element = SlackBlockPlainTextInputElement::new()
        .with_action_id(SlackActionId::new(ACTION_RESERVE_NOTES.to_string()))
        .with_multiline(true);
    if let Some(initial) = initial.filter(|notes| !notes.is_empty()) {
        element = element.with_initial_value(initial.to_string());
    }
    SlackBlock::Input(
        SlackInputBlock::new(pt!("備考"), SlackInputBlockElement::PlainTextInput(element))
            .with_optional(true),
    )
}

/// 日時選択ブロックを追加
fn add_datetime_blocks(
    blocks: &mut Vec<SlackBlock>,
    start_date: &str,
    start_time: &str,
    end_date: &str,
    end_time: &str,
) {
    blocks.push(SlackBlock::Input(
        SlackInputBlock::new(
            pt!("開始日"),
            SlackInputBlockElement::DatePicker(
                SlackBlockDatePickerElement::new()
                    .with_action_id(SlackActionId::new(ACTION_RESERVE_START_DATE.to_string()))
                    .with_initial_date(start_date.to_string()),
            ),
        )
        // 入力の誤りをこの欄に示すため（form_errors）
        .with_block_id(SlackBlockId::new(ACTION_RESERVE_START_DATE.to_string())),
    ));

    blocks.push(SlackBlock::Input(
        SlackInputBlock::new(
            pt!("開始時刻"),
            SlackInputBlockElement::TimePicker(
                SlackBlockTimePickerElement::new()
                    .with_action_id(SlackActionId::new(ACTION_RESERVE_START_TIME.to_string()))
                    .with_initial_time(start_time.to_string()),
            ),
        )
        // 入力の誤りをこの欄に示すため（form_errors）
        .with_block_id(SlackBlockId::new(ACTION_RESERVE_START_TIME.to_string())),
    ));

    blocks.push(SlackBlock::Input(
        SlackInputBlock::new(
            pt!("終了日"),
            SlackInputBlockElement::DatePicker(
                SlackBlockDatePickerElement::new()
                    .with_action_id(SlackActionId::new(ACTION_RESERVE_END_DATE.to_string()))
                    .with_initial_date(end_date.to_string()),
            ),
        )
        // 入力の誤りをこの欄に示すため（form_errors）
        .with_block_id(SlackBlockId::new(ACTION_RESERVE_END_DATE.to_string())),
    ));

    blocks.push(SlackBlock::Input(
        SlackInputBlock::new(
            pt!("終了時刻"),
            SlackInputBlockElement::TimePicker(
                SlackBlockTimePickerElement::new()
                    .with_action_id(SlackActionId::new(ACTION_RESERVE_END_TIME.to_string()))
                    .with_initial_time(end_time.to_string()),
            ),
        )
        // 入力の誤りをこの欄に示すため（form_errors）
        .with_block_id(SlackBlockId::new(ACTION_RESERVE_END_TIME.to_string())),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update_slot(notes: Option<&str>) -> ReservedSlotView {
        use crate::domain::aggregates::reservation::Reservation;
        use crate::domain::aggregates::reservation::value_objects::{Gpu, Resource};
        use crate::domain::common::{EmailAddress, TimePeriod};
        use chrono::TimeZone;

        let start = Local
            .with_ymd_and_hms(2027, 6, 7, 14, 0, 0)
            .unwrap()
            .with_timezone(&chrono::Utc);
        let period = TimePeriod::new(start, start + chrono::Duration::hours(5)).unwrap();
        let reservation = Reservation::one_time(
            EmailAddress::new("a@example.com".to_string()).unwrap(),
            period.clone(),
            vec![Resource::Gpu(Gpu::new(
                "gpu-server-1".to_string(),
                0,
                "A100".to_string(),
            ))],
            notes.map(str::to_string),
        )
        .unwrap();
        let slot = reservation.slots_in(&period).first().unwrap().clone();
        ReservedSlotView::of(&reservation, &slot)
    }

    #[test]
    fn the_update_modal_starts_from_the_current_period_and_notes() {
        let view = create_update_modal(&update_slot(Some("評価の続き")), "💻 gpu-server-1 GPU0");
        let json = serde_json::to_string(&view).unwrap();

        assert!(json.contains("\"initial_date\":\"2027-06-07\""), "{json}");
        assert!(json.contains("\"initial_time\":\"14:00\""), "{json}");
        assert!(json.contains("\"initial_time\":\"19:00\""), "{json}");
        assert!(json.contains("評価の続き"), "{json}");
        assert!(json.contains(CALLBACK_RESERVE_UPDATE), "{json}");
    }

    #[test]
    fn the_update_modal_has_nothing_that_rebuilds_it() {
        let view = create_update_modal(&update_slot(None), "💻 gpu-server-1 GPU0");
        let json = serde_json::to_string(&view).unwrap();

        assert!(
            !json.contains("\"dispatch_action\":true"),
            "選び直しの欄があると、作り直したときに変更用でなくなる: {json}"
        );
        assert!(!json.contains("reserve_server_select"), "{json}");
    }
}
