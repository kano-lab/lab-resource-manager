//! 候補を予約する前の確認画面

use super::candidates::{CandidatePayload, describe};
use super::form::FindForm;
use crate::infrastructure::config::ResourceConfig;
use crate::interface::slack::constants::*;
use crate::interface::slack::utility::slack_time;
use serde::{Deserialize, Serialize};
use slack_morphism::prelude::*;

/// 過去の備考を、選択肢としていくつまで並べるか
const PAST_NOTES_SHOWN: usize = 10;
/// 選択肢に持たせる備考1つの長さの上限（`private_metadata`は3000文字まで）
const PAST_NOTE_MAX_CHARS: usize = 200;

/// 確認画面の`private_metadata`: 選んだ候補と、探したときの入力
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfirmMetadata {
    /// 選んだ候補
    pub candidate: CandidatePayload,
    /// 探したときの入力（予約に残す条件はここから作る）
    pub form: FindForm,
    /// 自分の過去の備考（新しい順）。選択肢の値はこの並びの位置
    #[serde(default)]
    pub past_notes: Vec<String>,
}

impl ConfirmMetadata {
    /// 候補と入力と過去の備考から作る。備考は重なりを除いて新しいものから並べ、長すぎるものは除く
    pub fn new(
        candidate: CandidatePayload,
        form: FindForm,
        notes_newest_first: Vec<String>,
    ) -> Self {
        let mut past_notes: Vec<String> = Vec::new();
        for note in notes_newest_first {
            let note = note.trim().to_string();
            if note.is_empty()
                || note.chars().count() > PAST_NOTE_MAX_CHARS
                || past_notes.contains(&note)
            {
                continue;
            }
            past_notes.push(note);
            if past_notes.len() == PAST_NOTES_SHOWN {
                break;
            }
        }
        Self {
            candidate,
            form,
            past_notes,
        }
    }

    /// 選んだ過去の備考（選択肢の値から）
    pub fn past_note(&self, value: &str) -> Option<&String> {
        self.past_notes.get(value.parse::<usize>().ok()?)
    }

    /// `private_metadata`から読む
    pub fn from_metadata(metadata: &str) -> Option<Self> {
        serde_json::from_str(metadata).ok()
    }
}

/// 他の人が使えるかの選択肢の値
pub const SHARING_EXCLUSIVE: &str = "exclusive";
/// 一緒に使ってよい
pub const SHARING_SHARED: &str = "shared";
/// 譲ってよい
pub const SHARING_YIELDABLE: &str = "yieldable";

/// 確認画面
///
/// 候補のリソースで予約する。開始・終了はその場で直せる。
pub fn build(metadata: &ConfirmMetadata, config: &ResourceConfig) -> SlackView {
    let sharing_options = vec![
        sharing_choice("使わせない", SHARING_EXCLUSIVE),
        sharing_choice("一緒に使ってよい", SHARING_SHARED),
        sharing_choice(
            "譲ってよい（重ねて予約されたら、その時間を譲る）",
            SHARING_YIELDABLE,
        ),
    ];
    let mut blocks = vec![
        SlackBlock::Section(SlackSectionBlock::new().with_text(md!(format!(
            "この内容で予約しますか？\n\n{}",
            describe(&metadata.candidate, config)
        )))),
        date_time_input("開始", ACTION_FIND_START, metadata.candidate.start),
        date_time_input("終了", ACTION_FIND_END, metadata.candidate.end),
        SlackBlock::Input(SlackInputBlock::new(
            pt!("他の人は"),
            SlackInputBlockElement::RadioButtons(
                SlackBlockRadioButtonsElement::new(sharing_options.clone())
                    .with_action_id(ACTION_FIND_SHARING.into())
                    .with_initial_option(sharing_options[0].clone()),
            ),
        )),
    ];
    if !metadata.past_notes.is_empty() {
        blocks.push(past_notes_input(&metadata.past_notes));
    }
    blocks.push(SlackBlock::Input(
        SlackInputBlock::new(
            pt!("備考"),
            SlackInputBlockElement::PlainTextInput(
                SlackBlockPlainTextInputElement::new()
                    .with_action_id(ACTION_RESERVE_NOTES.into())
                    .with_multiline(true),
            ),
        )
        .with_optional(true)
        .with_hint(pt!("空のままなら、上で選んだ過去の備考を使います")),
    ));
    SlackView::Modal(
        SlackModalView::new(pt!("予約の確認"), blocks)
            .with_callback_id(CALLBACK_FIND_CONFIRM.into())
            .with_submit(pt!("予約する"))
            .with_close(pt!("戻る"))
            .with_private_metadata(serde_json::to_string(metadata).unwrap_or_default()),
    )
}

/// 日時ピッカーの入力欄（block_idはアクションIDと同じ。入力の誤りをこの欄の下に出す）
fn date_time_input(
    label: &str,
    action_id: &str,
    initial: chrono::DateTime<chrono::Utc>,
) -> SlackBlock {
    let picker = SlackBlockDateTimePickerElement::new().with_action_id(action_id.into());
    let picker = match slack_time::to_slack(initial) {
        Some(initial) => picker.with_initial_date_time(initial),
        None => picker,
    };
    SlackBlock::Input(
        SlackInputBlock::new(
            pt!(label.to_string()),
            SlackInputBlockElement::DateTimePicker(picker),
        )
        .with_block_id(action_id.into()),
    )
}

fn past_notes_input(notes: &[String]) -> SlackBlock {
    let options: Vec<_> = notes
        .iter()
        .enumerate()
        .map(|(index, note)| {
            let shown: String = note.replace('\n', " ").chars().take(70).collect();
            SlackBlockChoiceItem::new(pt!(shown), index.to_string())
        })
        .collect();
    SlackBlock::Input(
        SlackInputBlock::new(
            pt!("自分の過去の備考から選ぶ"),
            SlackInputBlockElement::StaticSelect(
                SlackBlockStaticSelectElement::new()
                    .with_action_id(ACTION_FIND_PAST_NOTES.into())
                    .with_placeholder(pt!("選ばなくてもよい"))
                    .with_options(options),
            ),
        )
        .with_optional(true),
    )
}

fn sharing_choice(text: &str, value: &str) -> SlackBlockChoiceItem<SlackBlockText> {
    SlackBlockChoiceItem::new(
        SlackBlockText::Plain(pt!(text.to_string())),
        value.to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    fn candidate() -> CandidatePayload {
        CandidatePayload {
            name: "Thalys".to_string(),
            devices: vec![0],
            room: false,
            start: Utc.with_ymd_and_hms(2026, 8, 3, 1, 0, 0).unwrap(),
            end: Utc.with_ymd_and_hms(2026, 8, 3, 3, 0, 0).unwrap(),
            takes_yieldable: false,
        }
    }

    #[test]
    fn past_notes_are_distinct_recent_and_short_enough() {
        let mut notes = vec![
            "卒論の実験".to_string(),
            "  ".to_string(),
            "卒論の実験".to_string(),
            "x".repeat(PAST_NOTE_MAX_CHARS + 1),
        ];
        notes.extend((0..20).map(|i| format!("実験{i}")));

        let metadata = ConfirmMetadata::new(candidate(), FindForm::default(), notes);

        assert_eq!(metadata.past_notes.len(), PAST_NOTES_SHOWN);
        assert_eq!(metadata.past_notes[0], "卒論の実験");
        assert_eq!(metadata.past_notes[1], "実験0");
        assert_eq!(
            metadata.past_note("0").map(String::as_str),
            Some("卒論の実験")
        );
        assert_eq!(metadata.past_note("99"), None);
    }

    #[test]
    fn the_confirmation_round_trips_and_offers_edits() {
        let metadata =
            ConfirmMetadata::new(candidate(), FindForm::default(), vec!["メモ".to_string()]);
        let config = ResourceConfig {
            servers: Vec::new(),
            rooms: Vec::new(),
        };

        let view = build(&metadata, &config);

        let SlackView::Modal(modal) = &view else {
            panic!("モーダル");
        };
        assert_eq!(
            ConfirmMetadata::from_metadata(modal.private_metadata.as_deref().unwrap()),
            Some(metadata)
        );
        let text = serde_json::to_string(&view).unwrap();
        for id in [
            ACTION_FIND_START,
            ACTION_FIND_END,
            ACTION_FIND_PAST_NOTES,
            ACTION_FIND_SHARING,
        ] {
            assert!(text.contains(id), "{id}: {text}");
        }
    }
}
