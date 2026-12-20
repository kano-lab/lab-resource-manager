//! 「空きを探す」画面から開いた、予約の確認画面の送信

use crate::application::error::ApplicationError;
use crate::application::usecases::ReservationTerms;
use crate::domain::aggregates::reservation::value_objects::{ResourceSelection, Sharing};
use crate::domain::common::{EmailAddress, TimePeriod};
use crate::domain::ports::repositories::{ReservationRepository, ReservedSlotQuery};
use crate::interface::slack::app::SlackApp;
use crate::interface::slack::constants::*;
use crate::interface::slack::utility::{
    creation_result, extract_form_data, user_feedback, user_resolver,
};
use crate::interface::slack::views::modals::find::confirm::{
    ConfirmMetadata, SHARING_SHARED, SHARING_YIELDABLE,
};
use slack_morphism::prelude::*;
use tracing::{info, warn};

/// 確認画面の送信を処理する（予約を作り、結果を本人に届ける）
pub async fn handle<R>(
    app: &SlackApp<R>,
    view_submission: &SlackInteractionViewSubmissionEvent,
) -> Result<Option<SlackViewSubmissionResponse>, Box<dyn std::error::Error + Send + Sync>>
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let user_id = view_submission.user.id.clone();
    let metadata = extract_form_data::get_private_metadata(view_submission)
        .as_deref()
        .and_then(ConfirmMetadata::from_metadata)
        .ok_or("確認画面の内容を読めませんでした")?;
    let sharing = sharing_from(
        extract_form_data::get_selected_option_value(view_submission, ACTION_FIND_SHARING)
            .as_deref(),
    );
    let notes = extract_form_data::get_plain_text_input(view_submission, ACTION_RESERVE_NOTES)
        .filter(|notes| !notes.trim().is_empty());

    let holder =
        user_resolver::resolve_user_email(&user_id, &app.repositories().identity_link).await?;
    let candidate = &metadata.candidate;
    let period = TimePeriod::new(candidate.start, candidate.end)?;
    let selection = if candidate.room {
        ResourceSelection::room(candidate.name.clone())
    } else {
        ResourceSelection::gpus(candidate.name.clone(), candidate.devices.clone())
    };
    let terms = ReservationTerms::new(metadata.form.requirement_to_keep(), sharing);

    let result = app
        .usecases()
        .create_reservation
        .execute_with_terms(EmailAddress::new(holder)?, period, &selection, notes, terms)
        .await;
    log(&result, candidate.takes_yieldable);

    let message = creation_result::message(app, &result).await;
    user_feedback::tell(app, &user_id, message).await;
    Ok(None)
}

fn sharing_from(value: Option<&str>) -> Sharing {
    match value {
        Some(SHARING_SHARED) => Sharing::Shared,
        Some(SHARING_YIELDABLE) => Sharing::Yieldable,
        _ => Sharing::Exclusive,
    }
}

fn log(
    result: &Result<crate::domain::aggregates::reservation::ReservationId, ApplicationError>,
    takes_yieldable: bool,
) {
    match result {
        Ok(id) => info!(
            reservation_id = %id.as_str(),
            takes_yieldable,
            origin = "slack-find",
            "reservation created"
        ),
        Err(error) => warn!(%error, origin = "slack-find", "creating the reservation failed"),
    }
}
