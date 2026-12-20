//! 確認画面を送ったあとの画面（予約しています・結果・代わりの候補）
//!
//! 予約を作るにはカレンダーへ書くので時間がかかる。送ったらすぐ「予約しています」に
//! 替え、終わったら同じ画面を結果か代わりの候補に書き換える。

use super::candidates::{self, Found};
use super::form::FindForm;
use crate::infrastructure::config::ResourceConfig;
use crate::interface::slack::constants::*;
use slack_morphism::prelude::*;

/// 予約しているあいだの画面
pub fn pending() -> SlackView {
    SlackView::Modal(SlackModalView::new(
        pt!("予約の確認"),
        vec![SlackBlock::Section(
            SlackSectionBlock::new().with_text(md!("⏳ 予約しています…")),
        )],
    ))
}

/// 結果の画面。閉じると「空きを探す」画面ごと閉じる
pub fn result(message: &str) -> SlackView {
    SlackView::Modal(
        SlackModalView::new(
            pt!("予約の結果"),
            vec![SlackBlock::Section(
                SlackSectionBlock::new().with_text(md!(message.to_string())),
            )],
        )
        .with_callback_id(CALLBACK_FIND_RESULT.into())
        .with_close(pt!("閉じる"))
        .with_clear_on_close(true),
    )
}

/// 先に別の予約が入ったときの画面。閉じずに、近い候補を出す
///
/// 候補の予約ボタンは「空きを探す」画面と同じで、この画面を確認画面に書き換える。
/// 「条件を変える」で「空きを探す」画面に戻る。
pub fn alternatives(
    conflict: &str,
    form: &FindForm,
    found: &Found,
    config: &ResourceConfig,
) -> SlackView {
    let mut blocks = vec![SlackBlock::Alert(
        SlackAlertBlock::new(md!(format!("直前に別の予約が入りました\n{conflict}")))
            .with_level(SlackAlertLevel::Warning),
    )];
    blocks.extend(candidates::blocks(found, config));
    SlackView::Modal(
        SlackModalView::new(pt!("代わりの候補"), blocks)
            .with_callback_id(CALLBACK_FIND_ALTERNATIVES.into())
            .with_close(pt!("条件を変える"))
            .with_private_metadata(form.to_metadata()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modal(view: &SlackView) -> &SlackModalView {
        match view {
            SlackView::Modal(modal) => modal,
            _ => panic!("モーダル"),
        }
    }

    #[test]
    fn closing_the_result_closes_the_whole_stack() {
        let view = result("✅ 予約しました");

        assert_eq!(modal(&view).clear_on_close, Some(true));
        assert!(modal(&view).submit.is_none());
    }

    #[test]
    fn alternatives_keep_the_search_and_offer_candidates() {
        let form = FindForm::default();
        let config = ResourceConfig {
            servers: Vec::new(),
            rooms: Vec::new(),
        };

        let view = alternatives(
            "bob さんの予約",
            &form,
            &Found::Candidates(Vec::new(), Default::default()),
            &config,
        );

        let modal = modal(&view);
        assert_eq!(
            FindForm::from_metadata(modal.private_metadata.as_deref()),
            form
        );
        let text = serde_json::to_string(&view).unwrap();
        assert!(text.contains("直前に別の予約が入りました") && text.contains("bob さんの予約"));
    }
}
