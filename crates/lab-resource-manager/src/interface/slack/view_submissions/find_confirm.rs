//! 「空きを探す」画面から開いた、予約の確認画面の送信
//!
//! 送った時点で画面は「予約しています」に替わっている（`app.rs`）。予約を作ったら、
//! 同じ画面を結果に書き換える。先に別の予約が入っていたら、閉じずに代わりの候補を出す。

use crate::application::error::ApplicationError;
use crate::application::usecases::ReservationTerms;
use crate::domain::aggregates::reservation::ReservationId;
use crate::domain::aggregates::reservation::value_objects::{ResourceSelection, Sharing};
use crate::domain::common::{EmailAddress, TimePeriod};
use crate::domain::ports::repositories::{ReservationRepository, ReservedSlotQuery};
use crate::domain::services::reservation::{Candidate, ResourceConflictError};
use crate::interface::slack::app::SlackApp;
use crate::interface::slack::block_actions::find_modal;
use crate::interface::slack::constants::*;
use crate::interface::slack::slack_client::modals;
use crate::interface::slack::utility::{
    conflict_message, creation_result, extract_form_data, user_feedback, user_resolver,
};
use crate::interface::slack::views::modals::find::candidates::Found;
use crate::interface::slack::views::modals::find::confirm::{
    ConfirmMetadata, SHARING_SHARED, SHARING_YIELDABLE,
};
use crate::interface::slack::views::modals::find::outcome;
use chrono::Utc;
use slack_morphism::prelude::*;
use tracing::{info, warn};

/// 確認画面の送信を処理する（予約を作り、画面を結果か代わりの候補に書き換える）
pub async fn handle<R>(
    app: &SlackApp<R>,
    view_submission: &SlackInteractionViewSubmissionEvent,
) -> Result<Option<SlackViewSubmissionResponse>, Box<dyn std::error::Error + Send + Sync>>
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let user_id = view_submission.user.id.clone();
    let view_id = view_submission.view.state_params.id.clone();
    let metadata = extract_form_data::get_private_metadata(view_submission)
        .as_deref()
        .and_then(ConfirmMetadata::from_metadata)
        .ok_or("確認画面の内容を読めませんでした")?;

    let result = create(app, view_submission, &metadata).await;
    let next = match &result {
        Err(ApplicationError::ResourceConflict { conflicts }) => {
            alternatives(app, &metadata, conflicts).await
        }
        _ => outcome::result(&creation_result::message(app, &result).await),
    };
    if let Err(error) = modals::update(app.slack_client(), app.bot_token(), &view_id, next).await {
        // 画面を閉じられていたら、結果は本人に届ける
        warn!(%error, "showing the reservation outcome failed; telling the user instead");
        user_feedback::tell(app, &user_id, creation_result::message(app, &result).await).await;
    }
    Ok(None)
}

async fn create<R>(
    app: &SlackApp<R>,
    view_submission: &SlackInteractionViewSubmissionEvent,
    metadata: &ConfirmMetadata,
) -> Result<ReservationId, ApplicationError>
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let candidate = &metadata.candidate;
    let start = extract_form_data::get_selected_date_time(view_submission, ACTION_FIND_START)
        .unwrap_or(candidate.start);
    let end = extract_form_data::get_selected_date_time(view_submission, ACTION_FIND_END)
        .unwrap_or(candidate.end);
    let period = TimePeriod::new(start, end)?;
    let sharing = sharing_from(
        extract_form_data::get_selected_option_value(view_submission, ACTION_FIND_SHARING)
            .as_deref(),
    );
    let typed = extract_form_data::get_plain_text_input(view_submission, ACTION_RESERVE_NOTES)
        .filter(|notes| !notes.trim().is_empty());
    let picked =
        extract_form_data::get_selected_option_value(view_submission, ACTION_FIND_PAST_NOTES)
            .and_then(|value| metadata.past_note(&value).cloned());
    let notes = typed.or(picked);

    let email = user_resolver::resolve_user_email(
        &view_submission.user.id,
        &app.repositories().identity_link,
    )
    .await
    .map_err(|error| ApplicationError::Unauthorized(error.to_string()))?;
    let holder = EmailAddress::new(email)
        .map_err(|error| ApplicationError::Unauthorized(error.to_string()))?;
    let selection = if candidate.room {
        ResourceSelection::room(candidate.name.clone())
    } else {
        ResourceSelection::gpus(candidate.name.clone(), candidate.devices.clone())
    };
    let terms = ReservationTerms::new(metadata.form.requirement_to_keep(), sharing);
    let result = app
        .usecases()
        .create_reservation
        .execute_with_terms(holder, period, &selection, notes, terms)
        .await;
    match &result {
        Ok(id) => info!(
            reservation_id = %id.as_str(),
            takes_yieldable = candidate.takes_yieldable,
            origin = "slack-find",
            "reservation created"
        ),
        Err(error) => warn!(%error, origin = "slack-find", "creating the reservation failed"),
    }
    result
}

/// 先に入った予約と重ならない、近い候補の画面
async fn alternatives<R>(
    app: &SlackApp<R>,
    metadata: &ConfirmMetadata,
    conflicts: &[ResourceConflictError],
) -> SlackView
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let detail = conflict_message::build(
        conflicts,
        app.resource_config(),
        &app.repositories().identity_link,
    )
    .await;
    // 写しがまだ新しい予約を知らなくても、重なった候補は出さない
    let found = match find_modal::search(app, &metadata.form, Utc::now()).await {
        Found::Candidates(candidates) => Found::Candidates(
            candidates
                .into_iter()
                .filter(|candidate| !runs_into(candidate, conflicts))
                .collect(),
        ),
        other => other,
    };
    outcome::alternatives(&detail, &metadata.form, &found, app.resource_config())
}

fn runs_into(candidate: &Candidate, conflicts: &[ResourceConflictError]) -> bool {
    conflicts.iter().any(|conflict| {
        let slot = &conflict.existing_slot;
        slot.time_period().overlaps_with(candidate.period())
            && slot.resources().iter().any(|held| {
                candidate
                    .resources()
                    .iter()
                    .any(|resource| resource.conflicts_with(held))
            })
    })
}

fn sharing_from(value: Option<&str>) -> Sharing {
    match value {
        Some(SHARING_SHARED) => Sharing::Shared,
        Some(SHARING_YIELDABLE) => Sharing::Yieldable,
        _ => Sharing::Exclusive,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::aggregates::reservation::value_objects::{
        Gpu, GpuAmount, GpuRequirement, Resource, ResourceCatalog,
    };
    use crate::domain::services::reservation::find_candidates;
    use chrono::{Duration, TimeZone};
    use std::num::NonZeroU32;

    fn gpu(device: u32) -> Resource {
        Resource::Gpu(Gpu::new("Thalys".to_string(), device, "A100".to_string()))
    }

    #[test]
    fn candidates_that_run_into_the_new_booking_are_dropped() {
        let start = Utc.with_ymd_and_hms(2026, 8, 3, 1, 0, 0).unwrap();
        let one = GpuRequirement::new(None, GpuAmount::Count(NonZeroU32::new(1).unwrap()), false);
        let candidates = find_candidates(
            &one,
            Duration::hours(1),
            &TimePeriod::new(start, start + Duration::minutes(1)).unwrap(),
            &ResourceCatalog::new([gpu(0), gpu(1)]),
            &[],
        );
        let booked = crate::testing::reserved_slot_of_new_one_time_reservation(
            EmailAddress::new("bob@example.com".to_string()).unwrap(),
            TimePeriod::new(start, start + Duration::hours(2)).unwrap(),
            vec![gpu(0)],
            None,
        )
        .unwrap();
        let conflicts = [ResourceConflictError::new(vec![gpu(0)], booked)];

        let kept: Vec<_> = candidates
            .iter()
            .filter(|candidate| !runs_into(candidate, &conflicts))
            .collect();

        assert_eq!(
            candidates.len(),
            1,
            "空いて見えるのは GPU0 だけ（写しが古い）"
        );
        assert!(kept.is_empty(), "先に入った予約と重なる候補は出さない");
    }
}
