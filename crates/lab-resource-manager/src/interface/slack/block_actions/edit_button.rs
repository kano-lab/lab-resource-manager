//! 予約編集ボタンハンドラ

use crate::application::error::ApplicationError;
use crate::domain::aggregates::reservation::value_objects::ReservedSlotId;
use crate::domain::ports::repositories::{
    RepositoryError, ReservationRepository, ReservedSlotQuery,
};
use crate::interface::slack::app::SlackApp;
use crate::interface::slack::slack_client::modals;
use crate::interface::slack::utility::{reservation_summary, user_feedback, user_resolver};
use crate::interface::slack::views::modals::{registration, reserve};
use slack_morphism::prelude::*;
use tracing::error;

/// 予約編集ボタンのクリックを処理
///
/// 予約枠を先に読み、今の期間と備考を入れた変更用のフォームを開く。予約枠がもう無い、
/// または押した人の予約枠でないときは、フォームを開かずにそう伝える
/// （入力し終えてから断られることがないように）。
pub async fn handle<R>(
    app: &SlackApp<R>,
    block_actions: &SlackInteractionBlockActionsEvent,
    action: &SlackInteractionActionInfo,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>>
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let Some(slot_id_str) = &action.value else {
        error!("edit button carried no reserved slot id");
        return Ok(());
    };

    let Some(user) = &block_actions.user else {
        error!("interaction carried no user information");
        return Ok(());
    };

    let slack_client = app.slack_client();
    let bot_token = app.bot_token();
    let identity_repo = &app.repositories().identity_link;
    let trigger_id = &block_actions.trigger_id;

    // 結果を本人に返す先として、ボタンが押されたチャンネルを覚えておく
    if let SlackInteractionActionContainer::Message(msg) = &block_actions.container
        && let Some(channel_id) = &msg.channel_id
    {
        app.user_channel_map()
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(user.id.clone(), channel_id.clone());
    }

    let Ok(email) = user_resolver::resolve_user_email(&user.id, identity_repo).await else {
        // 未登録: メールアドレス登録モーダルを表示
        modals::open(slack_client, bot_token, trigger_id, registration::create()).await?;
        return Ok(());
    };

    let slot_id = ReservedSlotId::from_string(slot_id_str.clone());
    let slot = match app.usecases().get_reserved_slot.execute(&slot_id).await {
        Ok(slot) => slot,
        Err(ApplicationError::Repository(RepositoryError::NotFound)) => {
            let text = "ℹ️ この予約枠はもうありません。キャンセルされた可能性があります。";
            user_feedback::tell(app, &user.id, text.to_string()).await;
            return Ok(());
        }
        Err(e) => return Err(e.into()),
    };

    if slot.holder_email().as_str() != email {
        let text = "❌ 自分の予約枠だけを変更できます。";
        user_feedback::tell(app, &user.id, text.to_string()).await;
        return Ok(());
    }

    let summary = reservation_summary::build(&slot, app.resource_config());
    let modal = reserve::create_update_modal(&slot, &summary);
    modals::open(slack_client, bot_token, trigger_id, modal).await?;

    Ok(())
}
