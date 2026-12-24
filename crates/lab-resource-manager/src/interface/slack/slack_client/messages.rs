//! Slack message operations
//!
//! Wrappers around Slack API for message operations

use slack_morphism::prelude::*;
use tracing::{debug, error};

/// response URL経由でフォローアップメッセージを送信
///
/// # 引数
/// * `http_client` - HTTP client
/// * `response_url` - Slack response URL from the event
/// * `message` - Message text to send
pub async fn send_followup(
    http_client: &reqwest::Client,
    response_url: &SlackResponseUrl,
    message: String,
) {
    let payload = serde_json::json!({
        "text": message,
        "response_type": "in_channel"
    });

    match http_client
        .post(response_url.0.as_str())
        .json(&payload)
        .send()
        .await
    {
        Ok(_) => debug!("follow-up message sent"),
        Err(e) => error!(error = %e, "sending the follow-up message failed"),
    }
}

/// 応答をどこに出すか
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// 新しいメッセージとして出す
    New,
    /// いま表示されているメッセージと差し替える
    ///
    /// ボタンを押した結果を新しいメッセージとして積むと、古い状態が残ったまま
    /// ボタンだけが増えていく。同じ場所を書き換えることで、画面は常に1つになる。
    Replace,
}

/// response URLに、本人だけに見えるメッセージを送る
///
/// Slackは内容を断るとき、エラーのステータスのほか、200のまま`ok: false`を
/// 返すことがある。どちらも失敗として返す。
///
/// # 引数
/// * `http_client` - HTTP client
/// * `response_url` - Slack response URL from the event
/// * `content` - 送信する内容
/// * `placement` - 新しく出すか、差し替えるか
pub async fn respond(
    http_client: &reqwest::Client,
    response_url: &SlackResponseUrl,
    content: &SlackMessageContent,
    placement: Placement,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // 空の項目を送らないよう、Slackの応答形式そのままで直列化する
    let mut payload = serde_json::to_value(
        SlackCommandEventResponse::new(content.clone())
            .with_response_type(SlackMessageResponseType::Ephemeral),
    )?;
    if placement == Placement::Replace {
        payload["replace_original"] = true.into();
    }

    let response = http_client
        .post(response_url.0.as_str())
        .json(&payload)
        .send()
        .await?;
    let status = response.status();
    let body = response.text().await?;
    let refused =
        serde_json::from_str::<serde_json::Value>(&body).is_ok_and(|answer| answer["ok"] == false);
    if !status.is_success() || refused {
        return Err(format!("{status}: {body}").into());
    }

    debug!("ephemeral message sent");
    Ok(())
}

/// エフェメラルメッセージを送信（ユーザーのみに表示）
///
/// # 引数
/// * `http_client` - HTTP client
/// * `response_url` - Slack response URL from the event
/// * `message` - Message text to send
pub async fn send_ephemeral(
    http_client: &reqwest::Client,
    response_url: &SlackResponseUrl,
    message: String,
) {
    let content = SlackMessageContent::new().with_text(message);
    if let Err(e) = respond(http_client, response_url, &content, Placement::New).await {
        error!(error = %e, "sending the ephemeral message failed");
    }
}
