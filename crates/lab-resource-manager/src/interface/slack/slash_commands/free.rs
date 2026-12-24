//! /free コマンドハンドラ

use crate::domain::ports::repositories::{ReservationRepository, ReservedSlotQuery};
use crate::interface::slack::app::SlackApp;
use crate::interface::slack::slack_client::messages::Placement;
use crate::interface::slack::utility::availability_report::AvailabilityReport;
use crate::interface::slack::utility::{availability_delivery, availability_report};
use slack_morphism::prelude::*;
use std::sync::Arc;
use tracing::{debug, error};

/// /free スラッシュコマンドを処理
///
/// いま空いているリソースを、本人にのみ見えるエフェメラルメッセージで返す。
/// 応答に置いたボタンから、この先の日の空きへ切り替えられる。
///
/// 空きを調べるには全リソースのカレンダーを読む必要があり、Slackがコマンドに求める
/// 3秒の応答期限を超えることがある。そのためコマンドにはすぐ応答し、結果は後から届ける。
/// 「処理中」のような仮のメッセージは、結果の上に残り続けるため返さない。
pub async fn handle<R>(
    app: &Arc<SlackApp<R>>,
    event: SlackCommandEvent,
) -> Result<SlackCommandEventResponse, Box<dyn std::error::Error + Send + Sync>>
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    debug!(slack_user = %event.user_id, "checking resource availability");

    let report_app = Arc::clone(app);
    app.task_tracker().spawn(async move {
        let report = availability_report::now_view(&report_app)
            .await
            .unwrap_or_else(|e| {
                error!(command = "/free", error = %e, "slash command failed");
                AvailabilityReport::text(
                    SlackMessageContent::new().with_text(format!("エラー: {}", e)),
                )
            });
        availability_delivery::deliver(
            report_app.http_client(),
            &event.response_url,
            report,
            Placement::New,
        )
        .await;
    });

    Ok(SlackCommandEventResponse::new(SlackMessageContent::new()))
}
