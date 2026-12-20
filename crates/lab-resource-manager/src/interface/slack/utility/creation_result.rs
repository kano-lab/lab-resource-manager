//! 予約を作った結果を利用者に伝える文面
//!
//! 予約を作る入口（変更前のフォーム、「空きを探す」画面の確認）で同じ文面にする。

use crate::application::error::ApplicationError;
use crate::domain::aggregates::reservation::ReservationId;
use crate::domain::aggregates::reservation::value_objects::ReservedSlotId;
use crate::domain::ports::repositories::{ReservationRepository, ReservedSlotQuery};
use crate::interface::slack::app::SlackApp;
use crate::interface::slack::utility::{conflict_message, reservation_summary};

/// 予約を作った結果の文面
///
/// 作れたら予約の詳細を、重なって断られたら重なった予約を添える。
pub async fn message<R>(
    app: &SlackApp<R>,
    result: &Result<ReservationId, ApplicationError>,
) -> String
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    match result {
        Ok(id) => format!(
            "✅ 予約しました\n\n{}",
            // 単発予約は予約枠を1つだけ持ち、予約のIDがそのまま予約枠のIDになる
            reservation_summary::describe(
                app,
                &ReservedSlotId::from_string(id.as_str().to_string())
            )
            .await
        ),
        Err(ApplicationError::ResourceConflict { conflicts }) => {
            let detail = conflict_message::build(
                conflicts,
                app.resource_config(),
                &app.repositories().identity_link,
            )
            .await;
            format!("❌ 予約の作成に失敗しました\n\n{detail}")
        }
        Err(error) => format!("❌ 予約の作成に失敗しました\n\n{error}"),
    }
}
