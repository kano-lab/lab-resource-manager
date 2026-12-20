//! 「空きを探す」画面を組み立てる

use super::candidates::{self, Found};
use super::form::{Amount, FindForm, When};
use super::form_update::{ANY_SERVER, LENGTH_OTHER, LENGTH_UNTIL, when_value};
use crate::infrastructure::config::ResourceConfig;
use crate::interface::slack::constants::*;
use chrono::{DateTime, Duration, Local, NaiveDate, NaiveTime, Utc};
use slack_morphism::prelude::*;

/// 「ほかの長さ」の選択肢（分、表示）
const OTHER_LENGTHS: [(u32, &str); 10] = [
    (30, "30分"),
    (60, "1時間"),
    (180, "3時間"),
    (300, "5時間"),
    (720, "12時間"),
    (2880, "2日"),
    (5760, "4日"),
    (10080, "7日"),
    (14400, "10日"),
    (20160, "14日"),
];

const GPU_COUNTS: [u32; 8] = [1, 2, 3, 4, 5, 6, 7, 8];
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
    let mut blocks = Vec::new();
    blocks.extend(when_blocks(form, now));
    blocks.extend(length_blocks(form, now));
    blocks.extend(amount_blocks(form));
    blocks.extend(detail_blocks(form, config));
    blocks.push(SlackBlock::Divider(SlackDividerBlock::new()));
    blocks.extend(candidates::blocks(found, config));

    SlackView::Modal(
        SlackModalView::new(pt!("空きを探す"), blocks)
            .with_callback_id(CALLBACK_FIND.into())
            .with_close(pt!("閉じる"))
            .with_private_metadata(form.to_metadata()),
    )
}

fn label(text: &str) -> SlackBlock {
    SlackBlock::Section(SlackSectionBlock::new().with_text(md!(format!("*{text}*"))))
}

fn actions(block_id: &str, elements: Vec<SlackActionBlockElement>) -> SlackBlock {
    SlackBlock::Actions(SlackActionsBlock::new(elements).with_block_id(block_id.into()))
}

fn choice(text: &str, value: &str) -> SlackBlockChoiceItem<SlackBlockText> {
    SlackBlockChoiceItem::new(
        SlackBlockText::Plain(pt!(text.to_string())),
        value.to_string(),
    )
}

fn plain_choice(text: &str, value: &str) -> SlackBlockChoiceItem<SlackBlockPlainTextOnly> {
    SlackBlockChoiceItem::new(pt!(text.to_string()), value.to_string())
}

fn radio(
    action_id: &str,
    options: Vec<SlackBlockChoiceItem<SlackBlockText>>,
    current: &str,
) -> SlackActionBlockElement {
    let initial = options
        .iter()
        .find(|option| option.value == current)
        .cloned();
    let element = SlackBlockRadioButtonsElement::new(options).with_action_id(action_id.into());
    let element = match initial {
        Some(initial) => element.with_initial_option(initial),
        None => element,
    };
    SlackActionBlockElement::RadioButtons(element)
}

fn select(
    action_id: &str,
    placeholder: &str,
    options: Vec<SlackBlockChoiceItem<SlackBlockPlainTextOnly>>,
    current: Option<&str>,
) -> SlackActionBlockElement {
    let initial = current.and_then(|current| {
        options
            .iter()
            .find(|option| option.value == current)
            .cloned()
    });
    let element = SlackBlockStaticSelectElement::new()
        .with_action_id(action_id.into())
        .with_placeholder(pt!(placeholder.to_string()))
        .with_options(options);
    let element = match initial {
        Some(initial) => element.with_initial_option(initial),
        None => element,
    };
    SlackActionBlockElement::StaticSelect(element)
}

fn when_blocks(form: &FindForm, now: DateTime<Utc>) -> Vec<SlackBlock> {
    let options = vec![
        choice("今から", "now"),
        choice("30分後", "in30"),
        choice("1時間後", "in60"),
        choice("3時間後", "in180"),
        choice("今日のうち", "today"),
        choice("明日", "tomorrow"),
        choice("日時を指定", "at"),
    ];
    let mut blocks = vec![
        label("いつから"),
        actions(
            "find_when",
            vec![radio(ACTION_FIND_WHEN, options, &when_value(form.when))],
        ),
    ];
    if form.when == When::At {
        blocks.push(date_time_selects(
            "find_at",
            (ACTION_FIND_AT_DAY, ACTION_FIND_AT_TIME),
            (form.at_day, form.at_time),
            now,
        ));
    }
    blocks
}

fn length_blocks(form: &FindForm, now: DateTime<Utc>) -> Vec<SlackBlock> {
    let mut options: Vec<_> = form
        .length_steps
        .iter()
        .map(|minutes| choice(&length_label(*minutes), &minutes.to_string()))
        .collect();
    options.push(choice("ほかの長さ", LENGTH_OTHER));
    options.push(choice("終了日時を指定", LENGTH_UNTIL));
    let current = match form.length_minutes {
        None => LENGTH_UNTIL.to_string(),
        Some(minutes) if form.length_other || !form.length_steps.contains(&minutes) => {
            LENGTH_OTHER.to_string()
        }
        Some(minutes) => minutes.to_string(),
    };
    let mut blocks = vec![
        label("長さ"),
        actions(
            "find_length",
            vec![radio(ACTION_FIND_LENGTH, options, &current)],
        ),
    ];
    if form.length_other
        || form
            .length_minutes
            .is_some_and(|m| !form.length_steps.contains(&m))
    {
        let options = OTHER_LENGTHS
            .iter()
            .map(|(minutes, text)| plain_choice(text, &minutes.to_string()))
            .collect();
        let current = form.length_minutes.map(|minutes| minutes.to_string());
        blocks.push(actions(
            "find_length_other",
            vec![select(
                ACTION_FIND_LENGTH_OTHER,
                "長さを選ぶ",
                options,
                current.as_deref(),
            )],
        ));
    }
    if form.length_minutes.is_none() {
        blocks.push(date_time_selects(
            "find_until",
            (ACTION_FIND_UNTIL_DAY, ACTION_FIND_UNTIL_TIME),
            (form.until_day, form.until_time),
            now,
        ));
    }
    blocks
}

/// 長さの表示（例: "30分"、"2時間"、"3日"）
fn length_label(minutes: u32) -> String {
    match minutes {
        m if m < 60 => format!("{m}分"),
        m if m % (24 * 60) == 0 => format!("{}日", m / (24 * 60)),
        m if m % 60 == 0 => format!("{}時間", m / 60),
        m => format!("{}時間{}分", m / 60, m % 60),
    }
}

fn amount_blocks(form: &FindForm) -> Vec<SlackBlock> {
    let options = vec![
        choice("GPU の台数", "gpus"),
        choice("GPU メモリの合計", "memory"),
        choice("部屋", "room"),
    ];
    let current = match form.amount {
        Amount::Gpus(_) => "gpus",
        Amount::MemoryGb(_) => "memory",
        Amount::Room => "room",
    };
    let mut blocks = vec![
        label("どれだけ"),
        actions(
            "find_amount",
            vec![radio(ACTION_FIND_AMOUNT, options, current)],
        ),
    ];
    let amount_select = match form.amount {
        Amount::Gpus(count) => Some(select(
            ACTION_FIND_COUNT,
            "台数",
            GPU_COUNTS
                .iter()
                .map(|n| plain_choice(&format!("{n}台"), &n.to_string()))
                .collect(),
            Some(&count.to_string()),
        )),
        Amount::MemoryGb(gb) => Some(select(
            ACTION_FIND_MEMORY,
            "合計",
            MEMORY_GBS
                .iter()
                .map(|n| plain_choice(&format!("{n}GB 以上"), &n.to_string()))
                .collect(),
            Some(&gb.to_string()),
        )),
        Amount::Room => None,
    };
    // 種類ごとにブロックを分ける。同じIDのまま中身を変えると、Slackが前の選択を残すことがある
    let block_id = match form.amount {
        Amount::Gpus(_) => "find_amount_gpus",
        _ => "find_amount_memory",
    };
    blocks.extend(amount_select.map(|element| actions(block_id, vec![element])));
    blocks
}

fn detail_blocks(form: &FindForm, config: &ResourceConfig) -> Vec<SlackBlock> {
    if form.amount == Amount::Room {
        return Vec::new();
    }
    let toggle_text = if form.details_open {
        "▾ 条件を細かく（閉じる）"
    } else {
        "▸ 条件を細かく（サーバーを絞る・GPU を選ぶ・NVLink）"
    };
    let mut blocks = vec![actions(
        "find_details",
        vec![SlackActionBlockElement::Button(
            SlackBlockButtonElement::new(pt!(toggle_text.to_string()))
                .with_action_id(ACTION_FIND_DETAILS.into()),
        )],
    )];
    if !form.details_open {
        return blocks;
    }
    let mut servers = vec![plain_choice("どのサーバーでも", ANY_SERVER)];
    servers.extend(
        config
            .servers
            .iter()
            .map(|server| plain_choice(&server.name, &server.name)),
    );
    let current = form.server.as_deref().unwrap_or(ANY_SERVER);
    let mut elements = vec![select(
        ACTION_FIND_SERVER,
        "サーバー",
        servers,
        Some(current),
    )];
    let nvlink = choice("NVLink でつながった GPU", "yes");
    let nvlink_box = SlackBlockCheckboxesElement::new(vec![nvlink.clone()])
        .with_action_id(ACTION_FIND_NVLINK.into());
    let nvlink_box = if form.needs_nvlink {
        nvlink_box.with_initial_options(vec![nvlink])
    } else {
        nvlink_box
    };
    elements.push(SlackActionBlockElement::Checkboxes(nvlink_box));
    blocks.push(actions("find_scope", elements));
    if let Some(server) = form
        .server
        .as_ref()
        .and_then(|name| config.get_server(name))
    {
        blocks.push(device_checkboxes(server, &form.devices));
    }
    blocks
}

fn device_checkboxes(
    server: &crate::infrastructure::config::resource_config::ServerConfig,
    chosen: &[u32],
) -> SlackBlock {
    let options: Vec<_> = server
        .devices
        .iter()
        .map(|device| {
            let memory = device
                .memory_gb
                .map(|gb| format!(" {gb}GB"))
                .unwrap_or_default();
            choice(
                &format!("GPU{} {}{memory}", device.id, device.model),
                &device.id.to_string(),
            )
        })
        .collect();
    let initial: Vec<_> = options
        .iter()
        .filter(|option| chosen.iter().any(|id| id.to_string() == option.value))
        .cloned()
        .collect();
    let element =
        SlackBlockCheckboxesElement::new(options).with_action_id(ACTION_FIND_DEVICES.into());
    let element = if initial.is_empty() {
        element
    } else {
        element.with_initial_options(initial)
    };
    actions(
        "find_devices",
        vec![SlackActionBlockElement::Checkboxes(element)],
    )
}

/// 日と時刻（30分刻み）を選ぶ2つのセレクトメニュー
fn date_time_selects(
    block_id: &str,
    (day_action, time_action): (&str, &str),
    (day, time): (Option<NaiveDate>, Option<NaiveTime>),
    now: DateTime<Utc>,
) -> SlackBlock {
    let today = now.with_timezone(&Local).date_naive();
    let days = (0..30)
        .map(|offset| today + Duration::days(offset))
        .map(|d| {
            plain_choice(
                &d.format("%-m/%-d").to_string(),
                &d.format("%Y-%m-%d").to_string(),
            )
        })
        .collect();
    let times = (0..48)
        .filter_map(|half| NaiveTime::from_hms_opt(half / 2, (half % 2) * 30, 0))
        .map(|t| {
            plain_choice(
                &t.format("%H:%M").to_string(),
                &t.format("%H:%M").to_string(),
            )
        })
        .collect();
    let day = day.map(|d| d.format("%Y-%m-%d").to_string());
    let time = time.map(|t| t.format("%H:%M").to_string());
    actions(
        block_id,
        vec![
            select(day_action, "日", days, day.as_deref()),
            select(time_action, "時刻", times, time.as_deref()),
        ],
    )
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
