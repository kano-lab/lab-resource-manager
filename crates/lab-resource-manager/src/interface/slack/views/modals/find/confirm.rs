//! 候補を予約する前の確認画面

use super::candidates::{CandidatePayload, describe};
use super::form::FindForm;
use crate::infrastructure::config::ResourceConfig;
use crate::interface::slack::constants::*;
use serde::{Deserialize, Serialize};
use slack_morphism::prelude::*;

/// 確認画面の`private_metadata`: 選んだ候補と、探したときの入力
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfirmMetadata {
    /// 選んだ候補
    pub candidate: CandidatePayload,
    /// 探したときの入力（予約に残す条件はここから作る）
    pub form: FindForm,
}

impl ConfirmMetadata {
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
pub fn build(metadata: &ConfirmMetadata, config: &ResourceConfig) -> SlackView {
    let sharing_options = vec![
        sharing_choice("使わせない", SHARING_EXCLUSIVE),
        sharing_choice("一緒に使ってよい", SHARING_SHARED),
        sharing_choice(
            "譲ってよい（重ねて予約されたら、その時間を譲る）",
            SHARING_YIELDABLE,
        ),
    ];
    let blocks = vec![
        SlackBlock::Section(SlackSectionBlock::new().with_text(md!(format!(
            "この内容で予約しますか？\n\n{}",
            describe(&metadata.candidate, config)
        )))),
        SlackBlock::Input(SlackInputBlock::new(
            pt!("他の人は"),
            SlackInputBlockElement::RadioButtons(
                SlackBlockRadioButtonsElement::new(sharing_options.clone())
                    .with_action_id(ACTION_FIND_SHARING.into())
                    .with_initial_option(sharing_options[0].clone()),
            ),
        )),
        SlackBlock::Input(
            SlackInputBlock::new(
                pt!("備考"),
                SlackInputBlockElement::PlainTextInput(
                    SlackBlockPlainTextInputElement::new()
                        .with_action_id(ACTION_RESERVE_NOTES.into())
                        .with_multiline(true),
                ),
            )
            .with_optional(true),
        ),
    ];
    SlackView::Modal(
        SlackModalView::new(pt!("予約の確認"), blocks)
            .with_callback_id(CALLBACK_FIND_CONFIRM.into())
            .with_submit(pt!("予約する"))
            .with_close(pt!("戻る"))
            .with_private_metadata(serde_json::to_string(metadata).unwrap_or_default()),
    )
}

fn sharing_choice(text: &str, value: &str) -> SlackBlockChoiceItem<SlackBlockText> {
    SlackBlockChoiceItem::new(
        SlackBlockText::Plain(pt!(text.to_string())),
        value.to_string(),
    )
}
