//! 「空きを探す」画面の操作を、入力に反映する
//!
//! ボタンの行は、行ごとの接頭辞に番号を付けたアクションIDを持ち、選んだものはボタンの
//! 値（`value`）で受け取る。サーバー名や部屋名にどんな文字が入っていても読めるようにするため。

use super::form::{Amount, FindForm, Kind, When};
use crate::interface::slack::constants::*;
use chrono::{NaiveDate, NaiveTime};

/// 予約対象のボタンの行（値: `gpu` / `room`）
pub const ROW_KIND: &str = "find_kind_";
/// サーバーのボタンの行（値: サーバー名。空なら指定しない）
pub const ROW_SERVER: &str = "find_server_";
/// 予約開始日時のボタンの行（値: `now` / `in30` / `today` / `tomorrow` / `at` など）
pub const ROW_WHEN: &str = "find_when_";
/// 利用時間のボタンの行（値: 分。`until`なら終了日時を指定）
pub const ROW_LENGTH: &str = "find_len_";
/// 部屋のボタンの行（値: 部屋名。空なら指定しない）
pub const ROW_ROOM: &str = "find_room_";
/// NVLink のボタンの行（値: `prefer` / `require`）
pub const ROW_NVLINK: &str = "find_nvlink_";
/// 譲渡可の予約のボタンの行（値: `ok` / `avoid`）
pub const ROW_YIELD: &str = "find_yield_";
/// 利用時間で「終了日時を指定」を表す値
pub const LENGTH_UNTIL: &str = "until";

/// 画面で変わった欄の値
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changed<'a> {
    /// 選んだ選択肢の値（セレクトメニュー）
    pub selected: Option<&'a str>,
    /// 選んだ選択肢の値の並び（チェックボックス）
    pub selected_many: Vec<&'a str>,
    /// ボタンの値、または数を入れる欄の値
    pub value: Option<&'a str>,
}

/// 操作を反映した入力を返す。知らない操作や読めない値なら、入力はそのまま
pub fn apply(form: FindForm, action_id: &str, changed: &Changed) -> FindForm {
    let selected = changed.selected;
    let value = changed.value;
    match action_id {
        ACTION_FIND_AT_DAY => FindForm {
            at_day: selected.and_then(parse_day).or(form.at_day),
            ..form
        },
        ACTION_FIND_AT_TIME => FindForm {
            at_time: selected.and_then(parse_time).or(form.at_time),
            ..form
        },
        ACTION_FIND_LENGTH_OTHER => FindForm {
            length_minutes: selected
                .and_then(|v| v.parse().ok())
                .or(form.length_minutes),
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
        ACTION_FIND_COUNT => match value.and_then(parse_positive) {
            Some(count) => FindForm {
                amount: Amount::Gpus(count),
                ..form
            },
            None => form,
        },
        ACTION_FIND_MEMORY => match selected.and_then(parse_positive) {
            Some(gb) => FindForm {
                amount: Amount::MemoryGb(gb),
                ..form
            },
            None => form,
        },
        ACTION_FIND_PEOPLE => FindForm {
            people: value.and_then(parse_positive).or(form.people),
            ..form
        },
        ACTION_FIND_DETAILS => FindForm {
            details_open: !form.details_open,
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
        id => apply_row(form, id, value.unwrap_or_default()),
    }
}

/// ボタンの行の操作を反映する
fn apply_row(form: FindForm, action_id: &str, value: &str) -> FindForm {
    if action_id.starts_with(ROW_KIND) {
        let kind = match value {
            "room" => Kind::Room,
            _ => Kind::Gpu,
        };
        return FindForm { kind, ..form };
    }
    if action_id.starts_with(ROW_SERVER) {
        // サーバーを変えたら、前のサーバーで選んだGPUは意味を失う
        return FindForm {
            server: non_empty(value),
            devices: Vec::new(),
            ..form
        };
    }
    if action_id.starts_with(ROW_ROOM) {
        return FindForm {
            room: non_empty(value),
            ..form
        };
    }
    if action_id.starts_with(ROW_WHEN) {
        return FindForm {
            when: parse_when(value).unwrap_or(form.when),
            ..form
        };
    }
    if action_id.starts_with(ROW_LENGTH) {
        let length_minutes = match value {
            LENGTH_UNTIL => None,
            minutes => minutes.parse().ok().or(form.length_minutes),
        };
        return FindForm {
            length_minutes,
            ..form
        };
    }
    if action_id.starts_with(ROW_NVLINK) {
        return FindForm {
            nvlink_required: value == "require",
            ..form
        };
    }
    if action_id.starts_with(ROW_YIELD) {
        return FindForm {
            avoid_yieldable: value == "avoid",
            ..form
        };
    }
    form
}

fn non_empty(value: &str) -> Option<String> {
    (!value.is_empty()).then(|| value.to_string())
}

fn parse_positive(value: &str) -> Option<u32> {
    value.trim().parse::<u32>().ok().filter(|n| *n > 0)
}

/// 予約開始日時のボタンの値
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
#[path = "form_update_tests.rs"]
mod tests;
