//! 「空きを探す」画面を組み立てる
//!
//! 条件の行は layout ブロックで「ラベル｜操作」と横に並べる。slack-morphism には layout の型が
//! 無いので、画面は JSON で組み、`SlackView`に読み込む（型の無いブロックはそのまま送られる）。

use super::candidates::{self, Found};
use super::form::{Amount, FindForm, Kind, When};
use super::form_update::{
    LENGTH_UNTIL, ROW_KIND, ROW_LENGTH, ROW_NVLINK, ROW_ROOM, ROW_SERVER, ROW_WHEN, ROW_YIELD,
    when_value,
};
use crate::infrastructure::config::ResourceConfig;
use crate::interface::slack::constants::*;
use chrono::{DateTime, Duration, Local, NaiveDate, NaiveTime, Utc};
use serde_json::{Value, json};
use slack_morphism::prelude::*;

/// 「ほかの時間」の選択肢（分）
const OTHER_LENGTHS: [u32; 13] = [
    30, 60, 120, 180, 240, 360, 480, 720, 1440, 2880, 4320, 7200, 10080,
];
/// 「必要 VRAM 量から検索」の選択肢（GB）
const MEMORY_GBS: [u32; 10] = [24, 48, 80, 96, 160, 192, 240, 320, 480, 640];

/// 「空きを探す」画面
///
/// # 引数
/// * `form` - いまの入力（`private_metadata`に持たせる）
/// * `found` - 入力から探した候補、または探せなかった理由
/// * `config` - リソース設定
/// * `now` - 日の選択肢を作る基準
pub fn build(
    form: &FindForm,
    found: &Found,
    config: &ResourceConfig,
    now: DateTime<Utc>,
) -> SlackView {
    let mut blocks = vec![layout("検索の条件", condition_rows(form, config))];
    blocks.extend(date_time_rows(form, now));
    blocks.push(actions(
        "find_details",
        vec![button(
            ACTION_FIND_DETAILS,
            if form.details_open {
                "▾ 詳細設定"
            } else {
                "▸ 詳細設定"
            },
            "",
            false,
        )],
    ));
    if form.details_open {
        blocks.push(layout("詳細設定", detail_rows(form, config)));
    }
    blocks.push(json!({"type": "divider"}));
    blocks.extend(
        candidates::blocks(found, config)
            .into_iter()
            .map(|block| serde_json::to_value(block).unwrap_or(Value::Null)),
    );

    let mut modal = json!({
        "type": "modal",
        "callback_id": CALLBACK_FIND,
        "title": plain("空きを探す"),
        "close": plain("閉じる"),
        "private_metadata": form.to_metadata(),
        "blocks": blocks,
    });
    if form.has_number_input() {
        modal["submit"] = plain("この条件で探す");
    }
    serde_json::from_value(modal).unwrap_or_else(|error| {
        tracing::error!(%error, "the find-availability view could not be read back");
        SlackView::Modal(SlackModalView::new(pt!("空きを探す"), Vec::new()))
    })
}

fn plain(text: &str) -> Value {
    json!({"type": "plain_text", "text": text})
}

fn button(action_id: &str, text: &str, value: &str, selected: bool) -> Value {
    let mut button = json!({"type": "button", "action_id": action_id, "text": plain(text)});
    // Slack は空の value を断る。空なら持たせず、受け取る側は値なしを「指定しない」と読む
    if !value.is_empty() {
        button["value"] = json!(value);
    }
    if selected {
        button["style"] = json!("primary");
    }
    button
}

/// 1行のボタン（行の接頭辞に番号を付けたアクションID、値は選んだもの）
fn button_row(block_id: &str, row: &str, choices: &[(String, String)], current: &str) -> Value {
    let buttons = choices
        .iter()
        .enumerate()
        .map(|(i, (text, value))| button(&format!("{row}{i}"), text, value, value == current))
        .collect();
    actions(block_id, buttons)
}

fn actions(block_id: &str, elements: Vec<Value>) -> Value {
    json!({"type": "actions", "block_id": block_id, "elements": elements})
}

fn select(
    action_id: &str,
    placeholder: &str,
    options: Vec<(String, String)>,
    current: Option<&str>,
) -> Value {
    let option = |(text, value): &(String, String)| json!({"text": plain(text), "value": value});
    let mut select = json!({
        "type": "static_select",
        "action_id": action_id,
        "placeholder": plain(placeholder),
        "options": options.iter().map(option).collect::<Vec<_>>(),
    });
    if let Some(chosen) = current.and_then(|c| options.iter().find(|(_, value)| value == c)) {
        select["initial_option"] = option(chosen);
    }
    select
}

/// 数を入れる欄（数字を入れるたびに知らせる）
///
/// Enter だけで知らせると、入れたあとにほかのボタンを押したとき、画面には入れた数が
/// 残るのに前の数で探してしまう（ボタンの知らせから、入力途中の値は読めない）。
fn number_input(
    block_id: &str,
    action_id: &str,
    label: &str,
    max: u32,
    initial: Option<u32>,
) -> Value {
    let mut element = json!({
        "type": "number_input",
        "action_id": action_id,
        "is_decimal_allowed": false,
        "min_value": "1",
        "max_value": max.to_string(),
        "dispatch_action_config": {"trigger_actions_on": ["on_character_entered", "on_enter_pressed"]},
    });
    if let Some(initial) = initial {
        element["initial_value"] = json!(initial.to_string());
    }
    json!({
        "type": "input", "block_id": block_id, "dispatch_action": true,
        "label": plain(label), "element": element,
    })
}

fn layout(label: &str, rows: Vec<Vec<(Value, &str)>>) -> Value {
    let rows: Vec<Value> = rows
        .into_iter()
        .map(|items| {
            let items: Vec<Value> = items
                .into_iter()
                .map(|(block, width)| json!({"block": block, "width": width}))
                .collect();
            json!({"items": items})
        })
        .collect();
    json!({
        "type": "layout", "label": label, "grid_lines": "rows", "rows": rows,
        "fallback": [{"type": "section", "text": {"type": "mrkdwn", "text": format!("*{label}*（この Slack では表示できません）")}}],
    })
}

fn label(text: &str) -> (Value, &'static str) {
    (
        json!({"type": "section", "text": {"type": "mrkdwn", "text": format!("*{text}*")}}),
        "narrow",
    )
}

fn pairs(items: &[(&str, &str)]) -> Vec<(String, String)> {
    items
        .iter()
        .map(|(t, v)| (t.to_string(), v.to_string()))
        .collect()
}

fn condition_rows(form: &FindForm, config: &ResourceConfig) -> Vec<Vec<(Value, &'static str)>> {
    let kind = match form.kind {
        Kind::Gpu => "gpu",
        Kind::Room => "room",
    };
    let mut rows = vec![vec![
        label("予約対象"),
        (
            button_row(
                "find_kind",
                ROW_KIND,
                &pairs(&[("GPU", "gpu"), ("部屋", "room")]),
                kind,
            ),
            "wide",
        ),
    ]];
    match form.kind {
        Kind::Gpu => rows.extend(gpu_rows(form, config)),
        Kind::Room => rows.extend(room_rows(form, config)),
    }
    rows.push(vec![label("予約開始日時"), (when_row(form), "wide")]);
    rows.push(vec![label("利用時間"), (length_row(form), "wide")]);
    rows
}

fn gpu_rows(form: &FindForm, config: &ResourceConfig) -> Vec<Vec<(Value, &'static str)>> {
    let mut servers = vec![("指定しない".to_string(), String::new())];
    servers.extend(
        config
            .servers
            .iter()
            .map(|s| (s.name.clone(), s.name.clone())),
    );
    let current = form.server.clone().unwrap_or_default();
    let server_row = vec![
        label("サーバー"),
        (
            button_row("find_server", ROW_SERVER, &servers, &current),
            "wide",
        ),
    ];
    if form.picks_devices() {
        let text = format!("詳細設定で選んだ {}台をすべて使います", form.devices.len());
        let chosen = json!({"type": "section", "text": {"type": "mrkdwn", "text": text}});
        return vec![server_row, vec![label("必要な GPU"), (chosen, "wide")]];
    }
    let max_devices = config
        .servers
        .iter()
        .map(|s| s.devices.len() as u32)
        .max()
        .unwrap_or(1);
    let (count, memory) = match form.amount {
        Amount::Gpus(n) => (Some(n), None),
        Amount::MemoryGb(gb) => (None, Some(gb.to_string())),
    };
    // Slack は同じ block_id の欄に、前に入れた値を残す。台数と VRAM のどちらで探すかで
    // block_id を変え、使わない方の欄を空にする
    let (count_block, memory_block) = match form.amount {
        Amount::Gpus(_) => ("find_count", "find_memory_unused"),
        Amount::MemoryGb(_) => ("find_count_unused", "find_memory"),
    };
    let mut count_input = number_input(count_block, ACTION_FIND_COUNT, "台数", max_devices, count);
    // VRAM で探すときは台数を入れなくても送信できるようにする
    count_input["optional"] = json!(count.is_none());
    let memory_select = select(
        ACTION_FIND_MEMORY,
        "または 必要 VRAM 量から検索",
        MEMORY_GBS
            .iter()
            .map(|gb| (format!("{gb}GB 以上"), gb.to_string()))
            .collect(),
        memory.as_deref(),
    );
    vec![
        server_row,
        vec![
            label("必要な GPU"),
            (count_input, "standard"),
            (actions(memory_block, vec![memory_select]), "standard"),
        ],
    ]
}

fn room_rows(form: &FindForm, config: &ResourceConfig) -> Vec<Vec<(Value, &'static str)>> {
    let mut rooms = vec![("指定しない".to_string(), String::new())];
    rooms.extend(
        config
            .rooms
            .iter()
            .map(|r| (r.name.clone(), r.name.clone())),
    );
    let current = form.room.clone().unwrap_or_default();
    let mut rows = vec![vec![
        label("部屋"),
        (button_row("find_room", ROW_ROOM, &rooms, &current), "wide"),
    ]];
    if form.room.is_none() {
        let max = config
            .rooms
            .iter()
            .filter_map(|r| r.capacity)
            .max()
            .unwrap_or(100);
        rows.push(vec![
            label("利用人数"),
            (
                number_input("find_people", ACTION_FIND_PEOPLE, "人数", max, form.people),
                "wide",
            ),
        ]);
    }
    rows
}

fn when_row(form: &FindForm) -> Value {
    let choices = pairs(&[
        ("今から", "now"),
        ("30分後", "in30"),
        ("1時間後", "in60"),
        ("3時間後", "in180"),
        ("今日", "today"),
        ("明日", "tomorrow"),
        ("日時を指定", "at"),
    ]);
    button_row("find_when", ROW_WHEN, &choices, &when_value(form.when))
}

fn length_row(form: &FindForm) -> Value {
    let current = form
        .length_minutes
        .map(|m| m.to_string())
        .unwrap_or_else(|| LENGTH_UNTIL.to_string());
    let mut elements: Vec<Value> = form
        .length_steps
        .iter()
        .enumerate()
        .map(|(i, m)| {
            button(
                &format!("{ROW_LENGTH}{i}"),
                &length_label(*m),
                &m.to_string(),
                m.to_string() == current,
            )
        })
        .collect();
    let others: Vec<(String, String)> = OTHER_LENGTHS
        .iter()
        .filter(|m| !form.length_steps.contains(m))
        .map(|m| (length_label(*m), m.to_string()))
        .collect();
    let chosen_other = form
        .length_minutes
        .filter(|m| !form.length_steps.contains(m))
        .map(|m| m.to_string());
    elements.push(select(
        ACTION_FIND_LENGTH_OTHER,
        "ほかの時間",
        others,
        chosen_other.as_deref(),
    ));
    elements.push(button(
        &format!("{ROW_LENGTH}until"),
        "終了日時を指定",
        LENGTH_UNTIL,
        form.length_minutes.is_none(),
    ));
    actions("find_len", elements)
}

/// 利用時間の表示（例: "30分"、"2時間"、"3日"）
pub fn length_label(minutes: u32) -> String {
    match minutes {
        m if m < 60 => format!("{m}分"),
        m if m % (24 * 60) == 0 => format!("{}日", m / (24 * 60)),
        m if m % 60 == 0 => format!("{}時間", m / 60),
        m => format!("{}時間{}分", m / 60, m % 60),
    }
}

/// 日時を指定するときの、日と時刻を選ぶ行
fn date_time_rows(form: &FindForm, now: DateTime<Utc>) -> Vec<Value> {
    let mut rows = Vec::new();
    if form.when == When::At {
        rows.push(date_time_selects(
            "find_at",
            "開始",
            (ACTION_FIND_AT_DAY, ACTION_FIND_AT_TIME),
            (form.at_day, form.at_time),
            now,
        ));
    }
    if form.length_minutes.is_none() {
        rows.push(date_time_selects(
            "find_until",
            "終了",
            (ACTION_FIND_UNTIL_DAY, ACTION_FIND_UNTIL_TIME),
            (form.until_day, form.until_time),
            now,
        ));
    }
    rows
}

fn date_time_selects(
    block_id: &str,
    what: &str,
    (day_action, time_action): (&str, &str),
    (day, time): (Option<NaiveDate>, Option<NaiveTime>),
    now: DateTime<Utc>,
) -> Value {
    let today = now.with_timezone(&Local).date_naive();
    let days = (0..30)
        .map(|offset| today + Duration::days(offset))
        .map(|d| {
            (
                d.format("%-m/%-d").to_string(),
                d.format("%Y-%m-%d").to_string(),
            )
        })
        .collect();
    let times = (0..48)
        .filter_map(|half| NaiveTime::from_hms_opt(half / 2, (half % 2) * 30, 0))
        .map(|t| (t.format("%H:%M").to_string(), t.format("%H:%M").to_string()))
        .collect();
    let day = day.map(|d| d.format("%Y-%m-%d").to_string());
    let time = time.map(|t| t.format("%H:%M").to_string());
    actions(
        block_id,
        vec![
            select(day_action, &format!("{what}日"), days, day.as_deref()),
            select(time_action, &format!("{what}時刻"), times, time.as_deref()),
        ],
    )
}

fn detail_rows(form: &FindForm, config: &ResourceConfig) -> Vec<Vec<(Value, &'static str)>> {
    let yield_row = button_row(
        "find_yield",
        ROW_YIELD,
        &pairs(&[("重なってもよい", "ok"), ("避ける", "avoid")]),
        if form.avoid_yieldable { "avoid" } else { "ok" },
    );
    if form.kind == Kind::Room {
        return vec![vec![label("譲渡可の予約"), (yield_row, "wide")]];
    }
    let nvlink_row = button_row(
        "find_nvlink",
        ROW_NVLINK,
        &pairs(&[("考慮する", "prefer"), ("必須", "require")]),
        if form.nvlink_required {
            "require"
        } else {
            "prefer"
        },
    );
    vec![
        vec![label("NVLink"), (nvlink_row, "wide")],
        vec![label("譲渡可の予約"), (yield_row, "wide")],
        vec![label("GPU を選ぶ"), (device_choice(form, config), "wide")],
    ]
}

fn device_choice(form: &FindForm, config: &ResourceConfig) -> Value {
    let Some(server) = form
        .server
        .as_ref()
        .and_then(|name| config.get_server(name))
    else {
        return json!({"type": "context", "elements": [{"type": "mrkdwn", "text": "サーバーを指定すると、使う GPU を1台ずつ選べます"}]});
    };
    let option = |id: u32, model: &str, memory: Option<u32>| {
        let memory = memory.map(|gb| format!(" {gb}GB")).unwrap_or_default();
        json!({"text": plain(&format!("GPU{id} {model}{memory}")), "value": id.to_string()})
    };
    let options: Vec<Value> = server
        .devices
        .iter()
        .map(|d| option(d.id, &d.model, d.memory_gb))
        .collect();
    let initial: Vec<Value> = server
        .devices
        .iter()
        .filter(|d| form.devices.contains(&d.id))
        .map(|d| option(d.id, &d.model, d.memory_gb))
        .collect();
    let mut checkboxes =
        json!({"type": "checkboxes", "action_id": ACTION_FIND_DEVICES, "options": options});
    if !initial.is_empty() {
        checkboxes["initial_options"] = json!(initial);
    }
    actions("find_devices", vec![checkboxes])
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
