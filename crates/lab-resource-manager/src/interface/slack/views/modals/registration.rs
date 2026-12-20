//! メールアドレス登録モーダルビルダー

use crate::interface::slack::constants::{
    ACTION_EMAIL_INPUT, CALLBACK_REGISTER_EMAIL, REGISTRATION_THEN_RESERVE,
};
use slack_morphism::prelude::*;

/// メールアドレス登録モーダルを作成
///
/// `/register-calendar` コマンドなどで使用される、
/// Google Calendarメールアドレスを登録するモーダル
pub fn create() -> SlackView {
    let blocks = vec![
        SlackBlock::Section(
            SlackSectionBlock::new()
                .with_text(md!("Googleカレンダーと連携するためのメールアドレスを登録してください。\n登録されたアドレスに、カレンダーへのアクセス権が自動的に付与されます。"))
        ),
        SlackBlock::Input(
            SlackInputBlock::new(
                pt!("メールアドレス"),
                SlackInputBlockElement::PlainTextInput(
                    SlackBlockPlainTextInputElement::new().with_action_id(SlackActionId::new(ACTION_EMAIL_INPUT.to_string()))
                    .with_placeholder(pt!("your-email@gmail.com"))
                )
            )
            .with_block_id(SlackBlockId::new(ACTION_EMAIL_INPUT.to_string()))
        ),
    ];

    SlackView::Modal(
        SlackModalView::new(pt!("メールアドレスの登録"), blocks)
            .with_callback_id(CALLBACK_REGISTER_EMAIL.into())
            .with_submit(pt!("登録"))
            .with_close(pt!("キャンセル")),
    )
}

/// 登録が済んだら予約フォームに進む、メールアドレス登録モーダルを作成
///
/// `/reserve`を未登録の人が打ったときに使う。登録だけで終わると、もう一度`/reserve`を
/// 打ち直すことになるため。
pub fn create_then_reserve() -> SlackView {
    match create() {
        SlackView::Modal(modal) => {
            SlackView::Modal(modal.with_private_metadata(REGISTRATION_THEN_RESERVE.to_string()))
        }
        other => other,
    }
}

/// 登録を進めている間に見せるモーダル
///
/// カレンダーへのアクセス権の付与には数秒かかる。終わるまでこの画面を出しておき、
/// 終わったら予約フォームに差し替える。
pub fn registering() -> SlackView {
    status_view("⏳ 登録しています…\n終わると予約のフォームに切り替わります。")
}

/// 登録に失敗したことを見せるモーダル
pub fn failed(reason: &str) -> SlackView {
    status_view(&format!("❌ 登録に失敗しました\n\n{reason}"))
}

fn status_view(text: &str) -> SlackView {
    SlackView::Modal(
        SlackModalView::new(
            pt!("メールアドレスの登録"),
            vec![SlackBlock::Section(
                SlackSectionBlock::new().with_text(md!(text.to_string())),
            )],
        )
        .with_close(pt!("閉じる")),
    )
}
