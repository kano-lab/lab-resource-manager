//! 空き状況メッセージのボタンハンドラ
//!
//! `/free`の応答に置いた「いま」「今日」「明日」「他の日」と、
//! 「空いているものを予約」（「空きを探す」画面を開く）を処理します。
//!
//! 日を切り替えたときは、新しいメッセージを積まずに元のメッセージを差し替えます。
//! 積み上がると、どれがいまの状態なのか読み手が判断できなくなります。

use crate::domain::ports::repositories::{ReservationRepository, ReservedSlotQuery};
use crate::interface::slack::app::SlackApp;
use crate::interface::slack::block_actions::find_modal;
use crate::interface::slack::slack_client::{messages::Placement, modals};
use crate::interface::slack::utility::{availability_delivery, availability_report};
use crate::interface::slack::views::messages::availability::NOW;
use chrono::NaiveDate;
use slack_morphism::prelude::*;
use tracing::{debug, error, info, warn};

/// 日を切り替えるボタン・メニューのクリックを処理
pub async fn handle_day_change<R>(
    app: &SlackApp<R>,
    block_actions: &SlackInteractionBlockActionsEvent,
    action: &SlackInteractionActionInfo,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>>
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let Some(response_url) = &block_actions.response_url else {
        error!("cannot replace the availability message: no response url");
        return Ok(());
    };

    let Some(selection) = selected_day(action) else {
        warn!(action_id = %action.action_id, "the availability button carried no day");
        return Ok(());
    };

    let report = match selection {
        DaySelection::Now => availability_report::now_view(app).await?,
        DaySelection::Day(date) => availability_report::day_view(app, date).await?,
    };

    debug!(selection = ?selection, "replacing the availability message");
    availability_delivery::deliver(app.http_client(), response_url, report, Placement::Replace)
        .await;

    Ok(())
}

/// 表示を切り替える先
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DaySelection {
    /// いまの空き状況
    Now,
    /// ある一日の空き時間帯
    Day(NaiveDate),
}

/// ボタンやメニューが運んできた値を読む
///
/// ボタンは`value`に、セレクトメニューは選ばれた選択肢に日を持つ。
fn selected_day(action: &SlackInteractionActionInfo) -> Option<DaySelection> {
    let raw = action.value.clone().or_else(|| {
        action
            .selected_option
            .as_ref()
            .map(|option| option.value.clone())
    })?;

    if raw == NOW {
        return Some(DaySelection::Now);
    }

    raw.parse::<NaiveDate>().ok().map(DaySelection::Day)
}

/// 「空いているものを予約」ボタンのクリックを処理
///
/// 「今から」を入れた「空きを探す」画面を開く。空いているものが条件に合わなければ、
/// その画面で台数や長さを変えられる。
pub async fn handle_reserve<R>(
    app: &SlackApp<R>,
    block_actions: &SlackInteractionBlockActionsEvent,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>>
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let Some(user) = &block_actions.user else {
        warn!("a reserve button press without a user");
        return Ok(());
    };
    info!(slack_user = %user.id, "opening the find-availability modal from /free");
    let view = find_modal::initial_view(app, &user.id).await;
    modals::open(
        app.slack_client(),
        app.bot_token(),
        &block_actions.trigger_id,
        view,
    )
    .await
}
