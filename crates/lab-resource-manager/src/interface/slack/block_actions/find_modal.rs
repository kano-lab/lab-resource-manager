//! 「空きを探す」画面と確認画面の操作
//!
//! 入力を変えたら候補を探し直して画面を書き換え、候補の予約ボタンなら確認画面を重ねる。
//! 確認画面の占有設定のボタンは、確認画面を書き換える。

use crate::domain::common::EmailAddress;
use crate::domain::ports::repositories::{ReservationRepository, ReservedSlotQuery};
use crate::domain::services::reservation::Candidate;
use crate::interface::slack::app::SlackApp;
use crate::interface::slack::constants::*;
use crate::interface::slack::slack_client::modals;
use crate::interface::slack::utility::{extract_form_data, user_resolver};
use crate::interface::slack::views::modals::find::candidates::{CandidatePayload, Found};
use crate::interface::slack::views::modals::find::confirm::{self, ConfirmMetadata};
use crate::interface::slack::views::modals::find::form::{FindForm, FindQuery};
use crate::interface::slack::views::modals::find::form_update::{self, Changed};
use crate::interface::slack::views::modals::find::view;
use chrono::Utc;
use slack_morphism::prelude::*;
use std::collections::HashMap;
use tracing::{debug, warn};

/// 「空きを探す」画面の操作を処理する
pub async fn handle<R>(
    app: &SlackApp<R>,
    block_actions: &SlackInteractionBlockActionsEvent,
    action: &SlackInteractionActionInfo,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>>
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let Some(SlackView::Modal(modal)) = &block_actions.view else {
        return Ok(());
    };
    let SlackInteractionActionContainer::View(container) = &block_actions.container else {
        return Ok(());
    };
    let form = FindForm::from_metadata(modal.private_metadata.as_deref());
    let action_id = action.action_id.to_string();

    if action_id.starts_with(ACTION_FIND_RESERVE) {
        return open_confirmation(app, block_actions, action, form).await;
    }

    let changed = Changed {
        selected: action.selected_option.as_ref().map(|o| o.value.as_str()),
        selected_many: action
            .selected_options
            .iter()
            .flatten()
            .map(|o| o.value.as_str())
            .collect(),
        value: action.value.as_deref(),
    };
    let form = form_update::apply(form, &action_id, &changed);
    let updated = refreshed_view(app, &form).await;
    debug!(action_id = %action_id, "refreshing the find-availability modal");
    // 数は1文字ごとに届く。`hash`を付けると、続けて入れた2文字目が断られ、画面の数と
    // 探した数が食い違うので、付けずに書き換える
    let typed_number = matches!(action_id.as_str(), ACTION_FIND_COUNT | ACTION_FIND_PEOPLE);
    let hash = if typed_number {
        None
    } else {
        modal.hash.clone()
    };
    modals::update_if_unchanged(
        app.slack_client(),
        app.bot_token(),
        &container.view_id,
        hash,
        updated,
    )
    .await
}

/// 「この条件で探す」（台数・人数を入れて送った）とき、入れた数で探し直した画面
///
/// 送信への応答で画面を書き換えるので、Slack への応答に間に合うよう、写しだけで探す。
pub async fn refresh_from_submission<R>(
    app: &SlackApp<R>,
    view_submission: &SlackInteractionViewSubmissionEvent,
) -> SlackView
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let metadata = extract_form_data::get_private_metadata(view_submission);
    let mut form = FindForm::from_metadata(metadata.as_deref());
    for action_id in [ACTION_FIND_COUNT, ACTION_FIND_PEOPLE] {
        if let Some(value) = extract_form_data::get_plain_text_input(view_submission, action_id) {
            let changed = Changed {
                value: Some(&value),
                ..Changed::default()
            };
            form = form_update::apply(form, action_id, &changed);
        }
    }
    refreshed_view(app, &form).await
}

/// 確認画面の占有設定のボタン、「占有設定について」の操作を処理する
pub async fn handle_confirm<R>(
    app: &SlackApp<R>,
    block_actions: &SlackInteractionBlockActionsEvent,
    action: &SlackInteractionActionInfo,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>>
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let Some(SlackView::Modal(modal)) = &block_actions.view else {
        return Ok(());
    };
    let SlackInteractionActionContainer::View(container) = &block_actions.container else {
        return Ok(());
    };
    let Some(metadata) = modal
        .private_metadata
        .as_deref()
        .and_then(ConfirmMetadata::from_metadata)
    else {
        warn!("a confirmation without readable metadata");
        return Ok(());
    };
    let metadata = confirm::apply(metadata, action.action_id.as_ref(), action.value.as_deref());
    modals::update_if_unchanged(
        app.slack_client(),
        app.bot_token(),
        &container.view_id,
        modal.hash.clone(),
        confirm::build(&metadata, app.resource_config()),
    )
    .await
}

async fn refreshed_view<R>(app: &SlackApp<R>, form: &FindForm) -> SlackView
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let now = Utc::now();
    let found = search(app, form, now).await;
    view::build(form, &found, app.resource_config(), now)
}

/// 最初に開く「空きを探す」画面（既定の入力で探した候補つき）
///
/// 利用時間のボタンは、開く人の最近の予約の長さから作る。作れなければ既定のボタンにする。
pub async fn initial_view<R>(app: &SlackApp<R>, user_id: &SlackUserId) -> SlackView
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let now = Utc::now();
    let form = match suggested_lengths(app, user_id, now).await {
        Some(lengths) => FindForm::with_length_steps(&lengths),
        None => FindForm::default(),
    };
    refreshed_view(app, &form).await
}

async fn suggested_lengths<R>(
    app: &SlackApp<R>,
    user_id: &SlackUserId,
    now: chrono::DateTime<Utc>,
) -> Option<Vec<chrono::Duration>>
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let email = user_resolver::resolve_user_email(user_id, &app.repositories().identity_link)
        .await
        .ok()?;
    let holder = EmailAddress::new(email).ok()?;
    match app.usecases().suggest_lengths.execute(&holder, now).await {
        Ok(lengths) => Some(lengths),
        Err(error) => {
            warn!(%error, "suggesting lengths failed; using the defaults");
            None
        }
    }
}

/// 入力から候補を探す
pub async fn search<R>(app: &SlackApp<R>, form: &FindForm, now: chrono::DateTime<Utc>) -> Found
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let query = match form.query(now) {
        Ok(query) => query,
        Err(reason) => return Found::NotSearched(reason.to_string()),
    };
    let finder = &app.usecases().find_candidates;
    let result = match &query {
        FindQuery::Gpus {
            requirement,
            filter,
            length,
            starts,
        } => {
            finder
                .execute_with(requirement, *length, starts, filter)
                .await
        }
        FindQuery::Rooms {
            filter,
            length,
            starts,
        } => finder.execute_rooms_with(*length, starts, filter).await,
    };
    match result {
        Ok(candidates) => {
            let mentions = mentions_of(app, &candidates).await;
            Found::Candidates(candidates, mentions)
        }
        Err(error) => {
            warn!(%error, "finding candidates failed");
            Found::NotSearched(format!("候補を探せませんでした: {error}"))
        }
    }
}

/// 譲ってもらう予約の予約者を、Slack のメンションで表す
async fn mentions_of<R>(app: &SlackApp<R>, candidates: &[Candidate]) -> HashMap<String, String>
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let mut mentions = HashMap::new();
    for holder in candidates
        .iter()
        .flat_map(|c| c.yields())
        .map(|y| y.holder_email())
    {
        if !mentions.contains_key(holder.as_str()) {
            let shown =
                user_resolver::resolve_display_name(holder, &app.repositories().identity_link)
                    .await;
            mentions.insert(holder.as_str().to_string(), shown);
        }
    }
    mentions
}

async fn open_confirmation<R>(
    app: &SlackApp<R>,
    block_actions: &SlackInteractionBlockActionsEvent,
    action: &SlackInteractionActionInfo,
    form: FindForm,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>>
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let Some(candidate) = action
        .value
        .as_deref()
        .and_then(|value| serde_json::from_str::<CandidatePayload>(value).ok())
    else {
        warn!("a candidate button without a readable candidate");
        return Ok(());
    };
    let notes = match &block_actions.user {
        Some(user) => past_notes(app, &user.id).await,
        None => Vec::new(),
    };
    let metadata = ConfirmMetadata::new(candidate, form, notes);
    let view = confirm::build(&metadata, app.resource_config());

    // 代わりの候補の画面からなら、その画面を確認画面に書き換える（重ねると戻り先が増えるだけ）
    let from_alternatives = matches!(
        &block_actions.view,
        Some(SlackView::Modal(modal))
            if modal.callback_id.as_ref().map(|id| id.to_string()).as_deref()
                == Some(CALLBACK_FIND_ALTERNATIVES)
    );
    if let (true, SlackInteractionActionContainer::View(container)) =
        (from_alternatives, &block_actions.container)
    {
        return modals::update(
            app.slack_client(),
            app.bot_token(),
            &container.view_id,
            view,
        )
        .await;
    }
    let session = app.slack_client().open_session(app.bot_token());
    session
        .views_push(&SlackApiViewsPushRequest::new(
            block_actions.trigger_id.clone(),
            view,
        ))
        .await?;
    Ok(())
}

/// 本人の最近の予約枠の備考（新しい順）
async fn past_notes<R>(app: &SlackApp<R>, user_id: &SlackUserId) -> Vec<String>
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let Ok(email) =
        user_resolver::resolve_user_email(user_id, &app.repositories().identity_link).await
    else {
        return Vec::new();
    };
    let Ok(holder) = EmailAddress::new(email) else {
        return Vec::new();
    };
    let now = Utc::now();
    let Ok(recent) = crate::domain::common::TimePeriod::new(now - chrono::Duration::days(90), now)
    else {
        return Vec::new();
    };
    match app
        .usecases()
        .recent_slots_held_by
        .execute(&holder, &recent)
        .await
    {
        Ok(slots) => slots
            .iter()
            .rev()
            .filter_map(|slot| slot.notes().cloned())
            .collect(),
        Err(error) => {
            warn!(%error, "reading past notes failed");
            Vec::new()
        }
    }
}
