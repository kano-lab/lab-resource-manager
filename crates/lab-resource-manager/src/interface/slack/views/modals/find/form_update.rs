//! 「空きを探す」画面の操作を、入力に反映する

use super::form::{Amount, FindForm, When};
use crate::interface::slack::constants::*;
use chrono::{NaiveDate, NaiveTime};

/// 画面で変わった欄の値
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changed<'a> {
    /// 選んだ選択肢の値（ラジオボタン・セレクトメニュー）
    pub selected: Option<&'a str>,
    /// 選んだ選択肢の値の並び（チェックボックス）
    pub selected_many: Vec<&'a str>,
}

/// 長さの選択肢のうち「ほかの長さ」
pub const LENGTH_OTHER: &str = "other";
/// 長さの選択肢のうち「終了日時を指定」
pub const LENGTH_UNTIL: &str = "until";
/// サーバーの選択肢のうち「どれでも」
pub const ANY_SERVER: &str = "any";

/// 操作を反映した入力を返す。知らない操作や読めない値なら、入力はそのまま
pub fn apply(form: FindForm, action_id: &str, changed: &Changed) -> FindForm {
    let selected = changed.selected;
    match action_id {
        ACTION_FIND_WHEN => FindForm {
            when: selected.and_then(parse_when).unwrap_or(form.when),
            ..form
        },
        ACTION_FIND_AT_DAY => FindForm {
            at_day: selected.and_then(parse_day).or(form.at_day),
            ..form
        },
        ACTION_FIND_AT_TIME => FindForm {
            at_time: selected.and_then(parse_time).or(form.at_time),
            ..form
        },
        ACTION_FIND_LENGTH => apply_length(form, selected),
        ACTION_FIND_LENGTH_OTHER => FindForm {
            length_minutes: selected
                .and_then(|v| v.parse().ok())
                .or(form.length_minutes),
            length_other: true,
            ..form
        },
        ACTION_FIND_UNTIL_DAY => FindForm {
            until_day: selected.and_then(parse_day).or(form.until_day),
            ..form
        },
        ACTION_FIND_UNTIL_TIME => FindForm {
            until_time: selected.and_then(parse_time).or(form.until_time),
            ..form
        },
        ACTION_FIND_AMOUNT => apply_amount(form, selected),
        ACTION_FIND_COUNT => match selected.and_then(|v| v.trim().parse().ok()) {
            Some(count) => FindForm {
                amount: Amount::Gpus(count),
                ..form
            },
            None => form,
        },
        ACTION_FIND_MEMORY => match selected.and_then(|v| v.trim().parse().ok()) {
            Some(gb) => FindForm {
                amount: Amount::MemoryGb(gb),
                ..form
            },
            None => form,
        },
        ACTION_FIND_DETAILS => FindForm {
            details_open: !form.details_open,
            ..form
        },
        ACTION_FIND_SERVER => FindForm {
            server: selected
                .filter(|server| *server != ANY_SERVER)
                .map(str::to_string),
            // サーバーを変えたら、前のサーバーで選んだGPUは意味を失う
            devices: Vec::new(),
            ..form
        },
        ACTION_FIND_DEVICES => FindForm {
            devices: changed
                .selected_many
                .iter()
                .filter_map(|v| v.parse().ok())
                .collect(),
            ..form
        },
        ACTION_FIND_NVLINK => FindForm {
            needs_nvlink: !changed.selected_many.is_empty(),
            ..form
        },
        _ => form,
    }
}

fn apply_length(form: FindForm, selected: Option<&str>) -> FindForm {
    match selected {
        Some(LENGTH_UNTIL) => FindForm {
            length_minutes: None,
            length_other: false,
            ..form
        },
        Some(LENGTH_OTHER) => FindForm {
            length_minutes: form.length_minutes.or(Some(60)),
            length_other: true,
            ..form
        },
        Some(minutes) => match minutes.parse() {
            Ok(minutes) => FindForm {
                length_minutes: Some(minutes),
                length_other: false,
                ..form
            },
            Err(_) => form,
        },
        None => form,
    }
}

fn apply_amount(form: FindForm, selected: Option<&str>) -> FindForm {
    let amount = match selected {
        Some("gpus") => Amount::Gpus(1),
        Some("memory") => Amount::MemoryGb(80),
        Some("room") => Amount::Room,
        _ => return form,
    };
    // 同じ種類を選び直しても、入れた数は消さない
    let amount = match (form.amount, amount) {
        (current @ Amount::Gpus(_), Amount::Gpus(_))
        | (current @ Amount::MemoryGb(_), Amount::MemoryGb(_)) => current,
        (_, amount) => amount,
    };
    FindForm { amount, ..form }
}

/// いつからの選択肢の値
pub fn when_value(when: When) -> String {
    match when {
        When::Now => "now".to_string(),
        When::In(minutes) => format!("in{minutes}"),
        When::Today => "today".to_string(),
        When::Tomorrow => "tomorrow".to_string(),
        When::At => "at".to_string(),
    }
}

fn parse_when(value: &str) -> Option<When> {
    match value {
        "now" => Some(When::Now),
        "today" => Some(When::Today),
        "tomorrow" => Some(When::Tomorrow),
        "at" => Some(When::At),
        other => other.strip_prefix("in")?.parse().ok().map(When::In),
    }
}

fn parse_day(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()
}

fn parse_time(value: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(value, "%H:%M").ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(value: &str) -> Changed<'_> {
        Changed {
            selected: Some(value),
            ..Changed::default()
        }
    }

    #[test]
    fn choosing_when_and_a_date_time_is_remembered() {
        let form = apply(FindForm::default(), ACTION_FIND_WHEN, &pick("at"));
        let form = apply(form, ACTION_FIND_AT_DAY, &pick("2026-08-04"));
        let form = apply(form, ACTION_FIND_AT_TIME, &pick("13:30"));

        assert_eq!(form.when, When::At);
        assert_eq!(form.at_day, NaiveDate::from_ymd_opt(2026, 8, 4));
        assert_eq!(form.at_time, NaiveTime::from_hms_opt(13, 30, 0));
        assert_eq!(
            apply(form, ACTION_FIND_WHEN, &pick("in30")).when,
            When::In(30)
        );
    }

    #[test]
    fn lengths_switch_between_presets_other_and_an_end_time() {
        let other = apply(FindForm::default(), ACTION_FIND_LENGTH, &pick(LENGTH_OTHER));
        assert!(other.length_other);
        let three_hours = apply(other, ACTION_FIND_LENGTH_OTHER, &pick("180"));
        assert_eq!(three_hours.length_minutes, Some(180));

        let until = apply(three_hours, ACTION_FIND_LENGTH, &pick(LENGTH_UNTIL));
        assert_eq!(until.length_minutes, None);
        assert!(!until.length_other);

        let day = apply(until, ACTION_FIND_LENGTH, &pick("1440"));
        assert_eq!(day.length_minutes, Some(1440));
    }

    #[test]
    fn amounts_keep_the_number_entered_for_their_kind() {
        let three = apply(FindForm::default(), ACTION_FIND_COUNT, &pick("3"));
        assert_eq!(three.amount, Amount::Gpus(3));
        assert_eq!(
            apply(three.clone(), ACTION_FIND_AMOUNT, &pick("gpus")).amount,
            Amount::Gpus(3)
        );
        assert_eq!(
            apply(three, ACTION_FIND_AMOUNT, &pick("room")).amount,
            Amount::Room
        );

        assert_eq!(
            apply(FindForm::default(), ACTION_FIND_MEMORY, &pick("たくさん")),
            FindForm::default()
        );
    }

    #[test]
    fn changing_the_server_forgets_chosen_devices() {
        let chosen = FindForm {
            server: Some("Thalys".to_string()),
            devices: vec![0, 1],
            ..FindForm::default()
        };

        let any = apply(chosen, ACTION_FIND_SERVER, &pick(ANY_SERVER));

        assert_eq!(any.server, None);
        assert!(any.devices.is_empty());
    }

    #[test]
    fn checkboxes_and_the_details_toggle() {
        let devices = Changed {
            selected_many: vec!["2", "3"],
            ..Changed::default()
        };
        let form = apply(FindForm::default(), ACTION_FIND_DEVICES, &devices);
        assert_eq!(form.devices, vec![2, 3]);

        let nvlink = Changed {
            selected_many: vec!["yes"],
            ..Changed::default()
        };
        assert!(apply(form.clone(), ACTION_FIND_NVLINK, &nvlink).needs_nvlink);
        assert!(!apply(form.clone(), ACTION_FIND_NVLINK, &Changed::default()).needs_nvlink);
        assert!(apply(form, ACTION_FIND_DETAILS, &Changed::default()).details_open);
    }
}
