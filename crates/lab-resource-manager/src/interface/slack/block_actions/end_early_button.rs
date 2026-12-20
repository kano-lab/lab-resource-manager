//! 予約を今の時点で終了するボタンハンドラ

use crate::application::error::ApplicationError;
use crate::domain::aggregates::reservation::value_objects::ReservedSlotId;
use crate::domain::common::EmailAddress;
use crate::domain::ports::repositories::{ReservationRepository, ReservedSlotQuery};
use crate::interface::slack::app::SlackApp;
use crate::interface::slack::utility::user_feedback;
use crate::interface::slack::utility::{
    interaction_reply, reservation_failure, reservation_summary,
};
use slack_morphism::prelude::*;
use tracing::{error, info, warn};

/// 「今で終了」ボタンのクリックを処理
pub async fn handle<R>(
    app: &SlackApp<R>,
    block_actions: &SlackInteractionBlockActionsEvent,
    action: &SlackInteractionActionInfo,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>>
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let Some(slot_id_str) = &action.value else {
        error!("release button carried no reserved slot id");
        return Ok(());
    };

    let Some(user) = &block_actions.user else {
        error!("interaction carried no user information");
        return Ok(());
    };

    let Some(channel_id) = interaction_reply::channel_id(block_actions) else {
        error!("cannot send the ephemeral message: no channel id");
        return Ok(());
    };

    // 結果を本人に返す先として、ボタンが押されたチャンネルを覚えておく
    app.user_channel_map()
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .insert(user.id.clone(), channel_id.clone());
    let Some(email) = user_feedback::registered_email(app, &user.id).await else {
        return Ok(());
    };
    let requested_by = EmailAddress::new(email)?;
    let slot_id = ReservedSlotId::from_string(slot_id_str.to_string());

    info!(
        reserved_slot_id = %slot_id.as_str(),
        requested_by = %requested_by.as_str(),
        origin = "slack",
        "releasing a reservation early"
    );

    let outcome = app
        .usecases()
        .end_reserved_slot_early
        .execute(&slot_id, &requested_by)
        .await;

    let feedback = match &outcome {
        Ok(released) => {
            info!(
                reserved_slot_id = %slot_id.as_str(),
                end = %released.time_period().end(),
                origin = "slack",
                "reservation released early"
            );
            format!(
                "✅ 予約を終了しました。残りの時間を解放しました。\n\n{}",
                reservation_summary::build(released, app.resource_config())
            )
        }
        Err(failure) => {
            log_failure(&slot_id, failure);
            reservation_failure::end_early_message(failure)
        }
    };

    if outcome.is_ok() {
        super::cancel_button::settle_notification(
            app,
            block_actions,
            &format!("⏹️ <@{}> が今すぐ返却しました", user.id),
        )
        .await;
    }

    let ephemeral_req = SlackApiChatPostEphemeralRequest::new(
        channel_id,
        user.id.clone(),
        SlackMessageContent::new().with_text(feedback),
    );

    let session = app.slack_client().open_session(app.bot_token());
    if let Err(e) = session.chat_post_ephemeral(&ephemeral_req).await {
        error!(error = %e, "sending the ephemeral message failed");
    }

    // 利用者には結果を伝え済みのため、Slackの既定のエラー表示は出さない
    Ok(())
}

/// 終了できなかった事実を記録する
///
/// まだ始まっていない・すでに終わった・他人の予約といった結果は、ボタンを押した
/// タイミングから生まれる正常な結果であり、運用者に対処できることはない。
/// `error`に置くと押されるたびに運用者を呼ぶことになるためwarnとする。
fn log_failure(slot_id: &ReservedSlotId, failure: &ApplicationError) {
    match failure {
        ApplicationError::Reservation(_) | ApplicationError::Unauthorized(_) => warn!(
            reserved_slot_id = %slot_id.as_str(),
            reason = %failure,
            origin = "slack",
            "releasing the reservation early was refused"
        ),
        other => error!(
            reserved_slot_id = %slot_id.as_str(),
            error = %other,
            origin = "slack",
            "releasing the reservation early failed"
        ),
    }
}
