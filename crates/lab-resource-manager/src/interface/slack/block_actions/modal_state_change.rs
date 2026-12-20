//! モーダル状態変更ハンドラ（リンク対象の種類の選択）

use crate::domain::ports::repositories::{ReservationRepository, ReservedSlotQuery};
use crate::interface::slack::app::SlackApp;
use crate::interface::slack::constants::*;
use crate::interface::slack::slack_client::modals;
use crate::interface::slack::views::modals::link_user;
use slack_morphism::prelude::*;
use tracing::{debug, error};

/// モーダル状態変更を処理（リンク対象種別選択）
///
/// 適切なフィールドを表示するようモーダルを動的に更新
pub async fn handle<R>(
    app: &SlackApp<R>,
    block_actions: &SlackInteractionBlockActionsEvent,
    action: &SlackInteractionActionInfo,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>>
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let action_id = action.action_id.to_string();
    debug!(action_id = %action_id, "modal update triggered");

    // Get view_id from container
    let view_id = match &block_actions.container {
        SlackInteractionActionContainer::View(view_container) => {
            debug!(view_id = %view_container.view_id, "resolved the modal to update");
            view_container.view_id.clone()
        }
        SlackInteractionActionContainer::Message(_)
        | SlackInteractionActionContainer::MessageAttachment(_) => {
            error!("interaction did not come from a modal");
            return Ok(());
        }
    };

    let updated_modal = match action_id.as_str() {
        ACTION_LINK_TARGET_TYPE => build_updated_link_user_modal(app, action),
        _ => return Ok(()),
    };

    // Update modal
    debug!("requesting a modal update");
    modals::update(app.slack_client(), app.bot_token(), &view_id, updated_modal).await?;

    debug!(view_id = %view_id, "modal updated");

    Ok(())
}

/// `/link-user`モーダルの再構築（リンク対象種別変更）
fn build_updated_link_user_modal<R>(
    app: &SlackApp<R>,
    action: &SlackInteractionActionInfo,
) -> SlackView
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let new_target_type = action
        .selected_option
        .as_ref()
        .map(|opt| opt.value.as_str());

    debug!(target_type = ?new_target_type, "selection changed");

    link_user::create(app.resource_config(), new_target_type)
}
