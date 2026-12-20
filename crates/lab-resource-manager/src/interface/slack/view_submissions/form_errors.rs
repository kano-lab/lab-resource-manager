//! モーダルの入力の誤りを、送信を受け付ける前に見つける
//!
//! 送信を受け付けるとモーダルは閉じ、入力は消える。入力の誤りは受け付ける前に見つけ、
//! 該当する欄の下に示してモーダルを開いたままにする（`response_action: errors`）。
//! Slack への応答は3秒以内に返す必要があるため、ここでは外部に問い合わせず、
//! 入力そのものだけを見る。

use crate::domain::common::EmailAddress;
use crate::interface::slack::constants::*;
use crate::interface::slack::utility::datetime_parser::parse_datetime;
use crate::interface::slack::utility::extract_form_data;
use slack_morphism::prelude::*;
use std::collections::HashMap;

/// 欄（block_id）ごとの誤り。誤りがなければ`None`
pub fn find(
    view_submission: &SlackInteractionViewSubmissionEvent,
) -> Option<HashMap<String, String>> {
    let callback_id = match &view_submission.view.view {
        SlackView::Modal(modal) => modal.callback_id.as_ref().map(|id| id.to_string()),
        _ => None,
    }?;
    let errors = match callback_id.as_str() {
        CALLBACK_RESERVE_SUBMIT | CALLBACK_RESERVE_UPDATE => period_errors(&PeriodInput {
            start_date: extract_form_data::get_selected_date(
                view_submission,
                ACTION_RESERVE_START_DATE,
            ),
            start_time: extract_form_data::get_selected_time(
                view_submission,
                ACTION_RESERVE_START_TIME,
            ),
            end_date: extract_form_data::get_selected_date(
                view_submission,
                ACTION_RESERVE_END_DATE,
            ),
            end_time: extract_form_data::get_selected_time(
                view_submission,
                ACTION_RESERVE_END_TIME,
            ),
        }),
        CALLBACK_FIND_CONFIRM => picked_period_errors(
            extract_form_data::get_selected_date_time(view_submission, ACTION_FIND_START),
            extract_form_data::get_selected_date_time(view_submission, ACTION_FIND_END),
        ),
        CALLBACK_REGISTER_EMAIL => email_errors(
            extract_form_data::get_plain_text_input(view_submission, ACTION_EMAIL_INPUT).as_deref(),
        ),
        _ => HashMap::new(),
    };
    (!errors.is_empty()).then_some(errors)
}

/// 日時ピッカーで選んだ期間の誤り（確認画面）
fn picked_period_errors(
    start: Option<chrono::DateTime<chrono::Utc>>,
    end: Option<chrono::DateTime<chrono::Utc>>,
) -> HashMap<String, String> {
    let mut errors = HashMap::new();
    match (start, end) {
        (None, _) => {
            errors.insert(
                ACTION_FIND_START.to_string(),
                "開始日時を選んでください".to_string(),
            );
        }
        (_, None) => {
            errors.insert(
                ACTION_FIND_END.to_string(),
                "終了日時を選んでください".to_string(),
            );
        }
        (Some(start), Some(end)) if end <= start => {
            errors.insert(
                ACTION_FIND_END.to_string(),
                "終了は開始より後にしてください".to_string(),
            );
        }
        _ => {}
    }
    errors
}

/// メールアドレスの入力の誤り
fn email_errors(input: Option<&str>) -> HashMap<String, String> {
    let mut errors = HashMap::new();
    let valid = input
        .map(|email| EmailAddress::new(email.trim().to_string()).is_ok())
        .unwrap_or(false);
    if !valid {
        errors.insert(
            ACTION_EMAIL_INPUT.to_string(),
            "メールアドレスの形で入力してください（例: name@example.com）".to_string(),
        );
    }
    errors
}

/// 予約フォームの期間の入力
struct PeriodInput {
    start_date: Option<String>,
    start_time: Option<String>,
    end_date: Option<String>,
    end_time: Option<String>,
}

/// 期間の入力の誤り
///
/// 欄の識別子は、予約フォームで各入力欄に付けた block_id（アクションIDと同じ文字列）。
fn period_errors(input: &PeriodInput) -> HashMap<String, String> {
    let mut errors = HashMap::new();
    let start = moment(
        &input.start_date,
        &input.start_time,
        ACTION_RESERVE_START_DATE,
        ACTION_RESERVE_START_TIME,
        &mut errors,
    );
    let end = moment(
        &input.end_date,
        &input.end_time,
        ACTION_RESERVE_END_DATE,
        ACTION_RESERVE_END_TIME,
        &mut errors,
    );
    if let (Some(start), Some(end)) = (start, end)
        && end <= start
    {
        errors.insert(
            ACTION_RESERVE_END_TIME.to_string(),
            "終了は開始より後にしてください".to_string(),
        );
    }
    errors
}

/// 日付と時刻から時点を作る。作れなければ該当する欄に誤りを入れる
fn moment(
    date: &Option<String>,
    time: &Option<String>,
    date_block: &str,
    time_block: &str,
    errors: &mut HashMap<String, String>,
) -> Option<chrono::DateTime<chrono::Utc>> {
    let Some(date) = date else {
        errors.insert(date_block.to_string(), "日付を選んでください".to_string());
        return None;
    };
    let Some(time) = time else {
        errors.insert(time_block.to_string(), "時刻を選んでください".to_string());
        return None;
    };
    match parse_datetime(date, time) {
        Ok(moment) => Some(moment),
        Err(_) => {
            errors.insert(
                time_block.to_string(),
                "この日時は使えません（夏時間の切り替えにあたる時刻など）".to_string(),
            );
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(start: (&str, &str), end: (&str, &str)) -> PeriodInput {
        PeriodInput {
            start_date: Some(start.0.to_string()),
            start_time: Some(start.1.to_string()),
            end_date: Some(end.0.to_string()),
            end_time: Some(end.1.to_string()),
        }
    }

    #[test]
    fn a_period_that_ends_after_it_starts_has_no_errors() {
        let errors = period_errors(&input(("2027-06-07", "10:00"), ("2027-06-07", "12:00")));
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn an_end_before_the_start_is_pointed_out_on_the_end_time() {
        let errors = period_errors(&input(("2027-06-07", "12:00"), ("2027-06-07", "10:00")));
        assert_eq!(
            errors.get(ACTION_RESERVE_END_TIME).map(String::as_str),
            Some("終了は開始より後にしてください")
        );
    }

    #[test]
    fn an_end_equal_to_the_start_is_an_error() {
        let errors = period_errors(&input(("2027-06-07", "10:00"), ("2027-06-07", "10:00")));
        assert!(errors.contains_key(ACTION_RESERVE_END_TIME));
    }

    #[test]
    fn a_missing_field_is_pointed_out_where_it_is() {
        let errors = period_errors(&PeriodInput {
            start_date: None,
            start_time: Some("10:00".to_string()),
            end_date: Some("2027-06-07".to_string()),
            end_time: None,
        });
        assert!(errors.contains_key(ACTION_RESERVE_START_DATE));
        assert!(errors.contains_key(ACTION_RESERVE_END_TIME));
    }

    #[test]
    fn an_email_without_an_at_sign_is_pointed_out() {
        assert!(email_errors(Some("name.example.com")).contains_key(ACTION_EMAIL_INPUT));
        assert!(email_errors(None).contains_key(ACTION_EMAIL_INPUT));
        assert!(email_errors(Some(" name@example.com ")).is_empty());
    }

    #[test]
    fn an_unreadable_time_is_pointed_out_on_the_time() {
        let errors = period_errors(&input(("2027-06-07", "25:00"), ("2027-06-07", "12:00")));
        assert!(errors.contains_key(ACTION_RESERVE_START_TIME));
    }

    #[test]
    fn a_picked_period_must_have_both_ends_in_order() {
        use chrono::{Duration, TimeZone, Utc};
        let start = Utc.with_ymd_and_hms(2026, 8, 3, 1, 0, 0).unwrap();

        assert!(picked_period_errors(Some(start), Some(start + Duration::hours(1))).is_empty());
        assert!(picked_period_errors(None, Some(start)).contains_key(ACTION_FIND_START));
        assert!(picked_period_errors(Some(start), None).contains_key(ACTION_FIND_END));
        assert!(picked_period_errors(Some(start), Some(start)).contains_key(ACTION_FIND_END));
    }
}
