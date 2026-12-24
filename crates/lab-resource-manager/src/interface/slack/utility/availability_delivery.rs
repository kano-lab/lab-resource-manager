//! 空き状況の応答を届ける
//!
//! 画像つきで送れなければ、文字だけの内容に切り替えて必ず答えます。

use crate::interface::slack::slack_client::messages::{self, Placement};
use crate::interface::slack::utility::availability_report::AvailabilityReport;
use slack_morphism::prelude::*;
use std::time::Duration;
use tracing::{error, warn};

/// 画像つきの内容を送ってみる回数
///
/// アップロード直後の画像はSlack側の処理が終わっておらず、断られることがありうる。
/// response URLは5回までしか使えないため、文字だけで送り直す1回を残しておく。
const PICTURE_ATTEMPTS: u32 = 3;
/// 送り直すまでの間隔
const RETRY_INTERVAL: Duration = Duration::from_secs(1);

/// 応答を本人だけに見えるメッセージとして届ける
pub async fn deliver(
    http_client: &reqwest::Client,
    response_url: &SlackResponseUrl,
    report: AvailabilityReport,
    placement: Placement,
) {
    if let Some(content) = &report.with_pictures {
        for attempt in 1..=PICTURE_ATTEMPTS {
            match messages::respond(http_client, response_url, content, placement).await {
                Ok(()) => return,
                Err(e) => warn!(attempt, error = %e, "slack did not accept the picture"),
            }
            if attempt < PICTURE_ATTEMPTS {
                tokio::time::sleep(RETRY_INTERVAL).await;
            }
        }
    }

    if let Err(e) = messages::respond(http_client, response_url, &report.text_only, placement).await
    {
        error!(error = %e, "sending the availability failed");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, Router, extract::State, http::StatusCode, routing::post};
    use std::sync::{Arc, Mutex};

    type Received = Arc<Mutex<Vec<serde_json::Value>>>;

    /// 画像つきの内容だけを、指定した応答で断るresponse URL
    async fn slack_rejecting_pictures(
        status: StatusCode,
        body: &'static str,
    ) -> (SlackResponseUrl, Received) {
        let received = Received::default();
        let app = Router::new()
            .route(
                "/",
                post(
                    move |State(received): State<Received>,
                          Json(payload): Json<serde_json::Value>| async move {
                        let has_picture = payload.to_string().contains("slack_file");
                        received.lock().unwrap().push(payload);
                        if has_picture {
                            (status, body)
                        } else {
                            (StatusCode::OK, "ok")
                        }
                    },
                ),
            )
            .with_state(received.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await });

        (SlackResponseUrl(url.parse().unwrap()), received)
    }

    fn report() -> AvailabilityReport {
        AvailabilityReport {
            with_pictures: Some(
                SlackMessageContent::new().with_blocks(vec![SlackBlock::Image(
                    SlackImageBlock::new(
                        SlackImageUrlOrFile::SlackFile {
                            slack_file: SlackFileId::new("F1".to_string()).into(),
                        },
                        "空き".to_string(),
                    ),
                )]),
            ),
            text_only: SlackMessageContent::new().with_text("文字だけ".to_string()),
        }
    }

    async fn deliver_to(url: &SlackResponseUrl, placement: Placement) {
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        deliver(&client, url, report(), placement).await;
    }

    #[tokio::test]
    async fn an_accepted_picture_is_sent_once() {
        let (url, received) = slack_rejecting_pictures(StatusCode::OK, "ok").await;

        deliver_to(&url, Placement::Replace).await;

        let received = received.lock().unwrap();
        assert_eq!(received.len(), 1);
        assert_eq!(received[0]["blocks"][0]["slack_file"]["id"], "F1");
        assert_eq!(received[0]["response_type"], "ephemeral");
        assert_eq!(received[0]["replace_original"], true);
    }

    #[tokio::test]
    async fn a_picture_slack_refuses_falls_back_to_text() {
        // Slackは断るとき、エラーのステータスか、200のまま`ok: false`を返す
        for (status, body) in [
            (StatusCode::BAD_REQUEST, "invalid_blocks"),
            (StatusCode::OK, r#"{"ok":false,"error":"invalid_blocks"}"#),
        ] {
            let (url, received) = slack_rejecting_pictures(status, body).await;

            deliver_to(&url, Placement::New).await;

            let received = received.lock().unwrap();
            assert_eq!(received.len(), 4, "response URLの上限5回に収める");
            assert_eq!(received[3]["text"], "文字だけ");
        }
    }
}
