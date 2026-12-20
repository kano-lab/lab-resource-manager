//! メールアドレス登録モーダル送信ハンドラ

use crate::domain::aggregates::identity_link::value_objects::ExternalSystem;
use crate::domain::common::EmailAddress;
use crate::domain::ports::repositories::{ReservationRepository, ReservedSlotQuery};
use crate::interface::slack::app::SlackApp;
use crate::interface::slack::constants::{ACTION_EMAIL_INPUT, REGISTRATION_THEN_RESERVE};
use crate::interface::slack::slack_client::modals;
use crate::interface::slack::utility::extract_form_data;
use crate::interface::slack::utility::user_feedback;
use crate::interface::slack::views::modals::{registration, reserve};
use slack_morphism::prelude::*;
use tracing::{debug, error, info};

/// メールアドレス登録モーダル送信を処理
///
/// メールアドレスを登録し、カレンダーアクセス権を付与
pub async fn handle<R>(
    app: &SlackApp<R>,
    view_submission: &SlackInteractionViewSubmissionEvent,
) -> Result<Option<SlackViewSubmissionResponse>, Box<dyn std::error::Error + Send + Sync>>
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    debug!("handling email registration submission");

    let user_id = view_submission.user.id.clone();

    let email_value = extract_form_data::get_plain_text_input(view_submission, ACTION_EMAIL_INPUT)
        .ok_or("メールアドレスが入力されていません")?;

    let email_result = EmailAddress::new(email_value.trim().to_string());

    let registration_result = match &email_result {
        Ok(email) => app
            .usecases()
            .grant_access
            .execute(ExternalSystem::Slack, user_id.to_string(), email.clone())
            .await
            .map_err(|e| e.into()),
        Err(e) => Err(Box::new(e.clone()) as Box<dyn std::error::Error + Send + Sync>),
    };

    let then_reserve = extract_form_data::get_private_metadata(view_submission).as_deref()
        == Some(REGISTRATION_THEN_RESERVE);
    if then_reserve {
        let view_id = &view_submission.view.state_params.id;
        let next = match &registration_result {
            Ok(_) => {
                info!("email address registered; continuing to the reservation form");
                let config = app.resource_config();
                reserve::create_reserve_modal(
                    config,
                    &reserve::ReserveModalParams {
                        selected_server: config.servers.first().map(|s| s.name.as_str()),
                        ..Default::default()
                    },
                )
            }
            Err(e) => {
                error!(error = %e, "registering the calendar access failed");
                registration::failed(&e.to_string())
            }
        };
        modals::update(app.slack_client(), app.bot_token(), view_id, next).await?;
        return Ok(None);
    }

    // エフェメラルメッセージで結果を送信
    let message_text = match registration_result {
        Ok(_) => {
            info!(
                email = %email_result.as_ref().unwrap().as_str(),
                "email address registered"
            );
            format!(
                "✅ メールアドレス {} を登録しました",
                email_result.as_ref().unwrap().as_str()
            )
        }
        Err(e) => {
            error!(error = %e, "registering the calendar access failed");
            format!("❌ 登録に失敗しました: {}", e)
        }
    };

    // 結果は本人に必ず届ける（チャンネルに出せなければ DM）
    user_feedback::tell(app, &user_id, message_text).await;

    // モーダルを閉じる
    Ok(None)
}
