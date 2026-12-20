//! 操作した本人へ結果を届ける
//!
//! モーダルの送信イベントは、どのチャンネルから開かれたかを伝えてこない。最後にコマンドを
//! 打ったチャンネルを覚えていれば、そこへ本人にだけ見えるメッセージを出す。覚えていない
//! （再起動の後など）か、出せない（ボットがそのチャンネルにいないなど）ときは DM で届ける。
//! 結果を黙って捨てない。

use crate::domain::ports::repositories::{ReservationRepository, ReservedSlotQuery};
use crate::interface::slack::app::SlackApp;
use slack_morphism::prelude::*;
use tracing::{error, warn};

/// `text`を`user_id`の本人に届ける
///
/// 届けられなかったときはログに残す（呼び出し側に返しても、ほかに届ける手段がない）。
pub async fn tell<R>(app: &SlackApp<R>, user_id: &SlackUserId, text: String)
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let session = app.slack_client().open_session(app.bot_token());

    let channel = app
        .user_channel_map()
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .get(user_id)
        .cloned();
    if let Some(channel) = channel {
        let ephemeral = SlackApiChatPostEphemeralRequest::new(
            channel,
            user_id.clone(),
            SlackMessageContent::new().with_text(text.clone()),
        );
        match session.chat_post_ephemeral(&ephemeral).await {
            Ok(_) => return,
            Err(e) => warn!(error = %e, "posting the result in the channel failed; sending a DM"),
        }
    }

    let opened = match session
        .conversations_open(
            &SlackApiConversationsOpenRequest::new().with_users(vec![user_id.clone()]),
        )
        .await
    {
        Ok(opened) => opened,
        Err(e) => {
            error!(error = %e, "opening a DM to deliver the result failed");
            return;
        }
    };
    let message = SlackApiChatPostMessageRequest::new(
        opened.channel.id,
        SlackMessageContent::new().with_text(text),
    );
    if let Err(e) = session.chat_post_message(&message).await {
        error!(error = %e, "delivering the result by DM failed");
    }
}
