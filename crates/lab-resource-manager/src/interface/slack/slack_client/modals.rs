//! Slack modal operations
//!
//! Wrappers around Slack API for modal operations

use slack_morphism::prelude::*;
use std::sync::Arc;
use tracing::{debug, error};

/// モーダルビューを開く
///
/// # 引数
/// * `client` - Slack HTTPクライアント
/// * `token` - Botトークン
/// * `trigger_id` - インタラクションイベントからのトリガーID
/// * `view` - 開くモーダルビュー
pub async fn open(
    client: &Arc<SlackHyperClient>,
    token: &SlackApiToken,
    trigger_id: &SlackTriggerId,
    view: SlackView,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    debug!("opening a modal");

    let session = client.open_session(token);
    let request = SlackApiViewsOpenRequest::new(trigger_id.clone(), view);

    match session.views_open(&request).await {
        Ok(_) => {
            debug!("modal opened");
            Ok(())
        }
        Err(e) => {
            error!(error = ?e, "opening the modal failed");
            Err(e.into())
        }
    }
}

/// 既存のモーダルビューを更新
///
/// # 引数
/// * `client` - Slack HTTPクライアント
/// * `token` - Botトークン
/// * `view_id` - 更新するビューのID
/// * `view` - 新しいモーダルビュー
pub async fn update(
    client: &Arc<SlackHyperClient>,
    token: &SlackApiToken,
    view_id: &SlackViewId,
    view: SlackView,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    debug!(view_id = %view_id, "updating a modal");

    let session = client.open_session(token);
    let request = SlackApiViewsUpdateRequest::new(view).with_view_id(view_id.clone());

    match session.views_update(&request).await {
        Ok(_) => {
            debug!("modal updated");
            Ok(())
        }
        Err(e) => {
            error!(error = ?e, "updating the modal failed");
            Err(e.into())
        }
    }
}

/// 開いたときから変わっていなければ、モーダルビューを書き換える
///
/// 速く続けて操作されると、古い入力から作った画面が新しい画面を上書きしうる。
/// `hash`を渡すと、その間に書き換わっていたときはSlackが断る（`hash_conflict`）。
/// 断られたら、新しい画面の方を残すので失敗にしない。
pub async fn update_if_unchanged(
    client: &Arc<SlackHyperClient>,
    token: &SlackApiToken,
    view_id: &SlackViewId,
    hash: Option<String>,
    view: SlackView,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let session = client.open_session(token);
    let mut request = SlackApiViewsUpdateRequest::new(view).with_view_id(view_id.clone());
    request.hash = hash;
    match session.views_update(&request).await {
        Ok(_) => Ok(()),
        Err(e) if e.to_string().contains("hash_conflict") => {
            debug!(view_id = %view_id, "a newer view is already shown; keeping it");
            Ok(())
        }
        Err(e) => {
            error!(error = ?e, "updating the modal failed");
            Err(e.into())
        }
    }
}
