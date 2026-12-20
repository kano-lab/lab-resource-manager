//! 候補を予約する前の確認画面
//!
//! 開始・終了はその場で直せる。占有設定はボタンで選び、意味は「▸ 占有設定について」で開く。

use super::candidates::{CandidatePayload, describe, yield_text};
use super::form::FindForm;
use crate::infrastructure::config::ResourceConfig;
use crate::interface::slack::constants::*;
use crate::interface::slack::utility::slack_time;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use slack_morphism::prelude::*;

/// 過去の備考を、選択肢としていくつまで並べるか
const PAST_NOTES_SHOWN: usize = 10;
/// 選択肢に持たせる備考1つの長さの上限（`private_metadata`は3000文字まで）
const PAST_NOTE_MAX_CHARS: usize = 100;
/// `private_metadata`の上限（Slack は3000文字まで）に余裕を持たせた長さ
const METADATA_BUDGET: usize = 2800;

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
    /// 選んでいる占有設定（`exclusive` / `shared` / `yieldable`）
    #[serde(default = "exclusive")]
    pub sharing: String,
    /// 「占有設定について」を開いているか
    #[serde(default)]
    pub help_open: bool,
}

fn exclusive() -> String {
    SHARING_EXCLUSIVE.to_string()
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
        let mut metadata = Self {
            candidate,
            form,
            past_notes,
            sharing: exclusive(),
            help_open: false,
        };
        // 入りきらなければ古い備考から外す
        while metadata.to_metadata().chars().count() > METADATA_BUDGET
            && !metadata.past_notes.is_empty()
        {
            metadata.past_notes.pop();
        }
        metadata
    }

    /// `private_metadata`に書く
    pub fn to_metadata(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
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

/// 占有設定の値: 占有
pub const SHARING_EXCLUSIVE: &str = "exclusive";
/// 占有設定の値: 共有
pub const SHARING_SHARED: &str = "shared";
/// 占有設定の値: 譲渡可
pub const SHARING_YIELDABLE: &str = "yieldable";
/// 占有設定のボタンの行（値: 上の3つ）
pub const ROW_SHARING: &str = "confirm_sharing_";
/// 「占有設定について」の開け閉め
pub const ACTION_SHARING_HELP: &str = "confirm_help";

/// 確認画面
pub fn build(metadata: &ConfirmMetadata, config: &ResourceConfig) -> SlackView {
    let candidate = &metadata.candidate;
    let mut blocks = vec![
        json!({"type": "section", "text": {"type": "mrkdwn", "text": describe(candidate, config)}}),
    ];
    if candidate.takes_yieldable() {
        blocks.push(json!({
            "type": "alert", "level": "info",
            "text": {"type": "mrkdwn", "text": format!("{}\nそれぞれに DM で知らせます", yield_text(candidate))},
        }));
    }
    blocks.push(date_time_input("開始", ACTION_FIND_START, candidate.start));
    blocks.push(date_time_input("終了", ACTION_FIND_END, candidate.end));
    blocks.push(json!({"type": "section", "text": {"type": "mrkdwn", "text": "*占有設定*"}}));
    blocks.push(sharing_row(metadata));
    if metadata.help_open {
        blocks.push(json!({"type": "context", "elements": [{"type": "mrkdwn", "text":
            "*占有*: 他の人はこの時間に予約できない（既定）\n*共有*: 「共有」の予約どうしなら、同じリソースを同時に使える\n*譲渡可*: 他の人が重ねて予約したら、重なった時間を譲る。譲ったときは DM で知らせる"}]}));
    }
    if !metadata.past_notes.is_empty() {
        blocks.push(past_notes_input(&metadata.past_notes));
    }
    blocks.push(json!({
        "type": "input", "optional": true, "label": plain("備考"),
        "hint": plain("空のままなら、上で選んだ過去の備考を使います"),
        "element": {"type": "plain_text_input", "action_id": ACTION_RESERVE_NOTES, "multiline": true},
    }));
    let modal = json!({
        "type": "modal",
        "callback_id": CALLBACK_FIND_CONFIRM,
        "title": plain("予約の確認"),
        "submit": plain("予約する"),
        "close": plain("戻る"),
        "private_metadata": metadata.to_metadata(),
        "blocks": blocks,
    });
    serde_json::from_value(modal).unwrap_or_else(|error| {
        tracing::error!(%error, "the confirmation view could not be read back");
        SlackView::Modal(SlackModalView::new(pt!("予約の確認"), Vec::new()))
    })
}

fn plain(text: &str) -> Value {
    json!({"type": "plain_text", "text": text})
}

fn sharing_row(metadata: &ConfirmMetadata) -> Value {
    let choices = [
        ("占有", SHARING_EXCLUSIVE),
        ("共有", SHARING_SHARED),
        ("譲渡可", SHARING_YIELDABLE),
    ];
    let mut elements: Vec<Value> = choices
        .iter()
        .enumerate()
        .map(|(i, (text, value))| {
            let mut button = json!({"type": "button", "action_id": format!("{ROW_SHARING}{i}"), "text": plain(text), "value": value});
            if metadata.sharing == *value {
                button["style"] = json!("primary");
            }
            button
        })
        .collect();
    let help = if metadata.help_open {
        "▾ 占有設定について"
    } else {
        "▸ 占有設定について"
    };
    elements.push(json!({"type": "button", "action_id": ACTION_SHARING_HELP, "text": plain(help), "value": "help"}));
    json!({"type": "actions", "block_id": "confirm_sharing", "elements": elements})
}

/// 日時ピッカーの入力欄（block_idはアクションIDと同じ。入力の誤りをこの欄の下に出す）
fn date_time_input(label: &str, action_id: &str, initial: chrono::DateTime<chrono::Utc>) -> Value {
    let mut element = json!({"type": "datetimepicker", "action_id": action_id});
    if let Some(initial) = slack_time::to_slack(initial) {
        element["initial_date_time"] = serde_json::to_value(initial).unwrap_or(Value::Null);
    }
    json!({"type": "input", "block_id": action_id, "label": plain(label), "element": element})
}

fn past_notes_input(notes: &[String]) -> Value {
    let options: Vec<Value> = notes
        .iter()
        .enumerate()
        .map(|(index, note)| {
            let shown: String = note.replace('\n', " ").chars().take(70).collect();
            json!({"text": plain(&shown), "value": index.to_string()})
        })
        .collect();
    json!({
        "type": "input", "optional": true, "label": plain("自分の過去の備考から選ぶ"),
        "element": {"type": "static_select", "action_id": ACTION_FIND_PAST_NOTES, "placeholder": plain("選ばなくてもよい"), "options": options},
    })
}

/// 占有設定のボタンや「占有設定について」の操作を反映した内容を返す
pub fn apply(metadata: ConfirmMetadata, action_id: &str, value: Option<&str>) -> ConfirmMetadata {
    if action_id == ACTION_SHARING_HELP {
        return ConfirmMetadata {
            help_open: !metadata.help_open,
            ..metadata
        };
    }
    match value {
        Some(sharing @ (SHARING_EXCLUSIVE | SHARING_SHARED | SHARING_YIELDABLE))
            if action_id.starts_with(ROW_SHARING) =>
        {
            ConfirmMetadata {
                sharing: sharing.to_string(),
                ..metadata
            }
        }
        _ => metadata,
    }
}

#[cfg(test)]
#[path = "confirm_tests.rs"]
mod tests;
