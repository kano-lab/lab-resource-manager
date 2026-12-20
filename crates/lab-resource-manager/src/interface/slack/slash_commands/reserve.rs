//! /reserve コマンドハンドラ

use crate::domain::ports::repositories::{ReservationRepository, ReservedSlotQuery};
use crate::interface::slack::app::SlackApp;
use crate::interface::slack::block_actions::find_modal;
use crate::interface::slack::slack_client::modals;
use crate::interface::slack::utility::user_resolver;
use crate::interface::slack::views::modals::registration;
use slack_morphism::prelude::*;
use tracing::{debug, info};

/// /reserve スラッシュコマンドを処理
///
/// ユーザーが紐付け済みの場合は「空きを探す」画面を表示、未紐付けの場合はメール登録モーダルを表示
pub async fn handle<R>(
    app: &SlackApp<R>,
    event: SlackCommandEvent,
) -> Result<SlackCommandEventResponse, Box<dyn std::error::Error + Send + Sync>>
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let user_id = &event.user_id;
    let trigger_id = &event.trigger_id;

    // Get dependencies
    let slack_client = app.slack_client();
    let bot_token = app.bot_token();
    let identity_repo = &app.repositories().identity_link;

    // Check if user is linked
    let is_linked = user_resolver::is_user_linked(user_id, identity_repo).await;

    if !is_linked {
        // Unlinked: Show email registration modal
        info!(
            slack_user = %user_id,
            "the user has no identity link; opening the email registration modal"
        );

        let modal = registration::create_then_reserve();
        modals::open(slack_client, bot_token, trigger_id, modal).await?;

        debug!("email registration modal opened");
        return Ok(SlackCommandEventResponse::new(SlackMessageContent::new()));
    }

    // Linked: Show the find-availability modal
    info!(
        slack_user = %user_id,
        "opening the find-availability modal"
    );

    let modal = find_modal::initial_view(app, user_id).await;
    modals::open(slack_client, bot_token, trigger_id, modal).await?;

    debug!("reservation modal opened");
    Ok(SlackCommandEventResponse::new(SlackMessageContent::new()))
}
