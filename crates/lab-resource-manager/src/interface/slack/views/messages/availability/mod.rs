//! 空き状況メッセージ
//!
//! `/free`の応答を組み立てます。
//!
//! # 構成
//!
//! 「いま使えるか」に見出しで答え、続けてGPUの埋まり具合を記号の表で示し、
//! 最後に使用中の予約者と終了時刻を並べます。表は「どこが」空いているかを、
//! 内訳は「誰が・いつまで」を担い、同じことを二度書きません。
//!
//! # モジュール
//!
//! - `day`: ある一日の空き時間帯メッセージ
//! - `days`: 表示する日の選択肢
//! - `grid`: GPUの埋まり具合を表す記号の表（画像を出せないときに使う）
//! - `timeline`: 空き時間帯を表す画像
//! - `typeface`: 画像に使うフォントと文字幅の計測

pub mod day;
pub mod days;
mod grid;
pub mod timeline;
mod typeface;

use crate::domain::aggregates::reservation::value_objects::{ReservedSlotId, Resource};
use crate::domain::common::EmailAddress;
use crate::domain::services::reservation::availability::{AvailabilityState, ResourceAvailability};
use crate::infrastructure::config::ResourceStyle;
use crate::infrastructure::notifier::formatter::{format_resources_styled, to_zoned};
use crate::interface::slack::constants::{
    ACTION_FREE_RESERVE, ACTION_FREE_SELECT_DAY, ACTION_FREE_SHOW_DAY,
};
use chrono::{DateTime, Utc};
use days::DayOption;
use slack_morphism::prelude::*;
use std::collections::HashMap;

/// 「いま」に戻るボタンが持つ値
///
/// 日を表す値（YYYY-MM-DD）と同じ場所に入るため、日付として解釈できない語を選ぶ。
pub const NOW: &str = "now";

/// 空き状況メッセージを組み立てる
///
/// # 引数
/// * `availabilities` - 各リソースの空き（設定順）
/// * `now` - 状態を判定する時刻
/// * `timezone` - 時刻表示に使うタイムゾーン名。未指定ならボットのローカル時刻
/// * `holder_displays` - 予約者の表示名。解決できなかった予約者はメールアドレスで表示する
/// * `day_options` - 表示する日を切り替える選択肢
/// * `pictures` - アップロード済みのタイムライン画像。空なら記号の表で示す
pub fn build(
    availabilities: &[ResourceAvailability],
    now: DateTime<Utc>,
    timezone: Option<&str>,
    holder_displays: &HashMap<EmailAddress, String>,
    day_options: &[DayOption],
    pictures: &[SlackFileId],
) -> SlackMessageContent {
    if availabilities.is_empty() {
        return SlackMessageContent::new()
            .with_text("予約できるリソースが設定されていません。".to_string());
    }

    let headline = headline(availabilities, now);
    let mut blocks: Vec<SlackBlock> = vec![section(format!("*{}*", headline))];

    if let Some(line) = earliest_free_line(availabilities, now, timezone) {
        blocks.push(section(line));
    }

    if !pictures.is_empty() {
        // 画像が見えない環境や読み上げでも、どれが空いているかは伝わるようにする
        blocks.extend(free_gpu_line(availabilities, now).map(section));
        blocks.extend(picture_blocks(pictures, &headline));
    } else if let Some(rendered) = grid::render(&servers_of(availabilities, now)) {
        blocks.push(section(format!("```\n{}\n```", rendered)));
        blocks.push(context(format!(
            "`{}` 空き 　`{}` 使用中",
            grid::FREE_MARK,
            grid::BUSY_MARK
        )));
    }

    if let Some(rooms) = room_lines(availabilities, now, timezone, holder_displays) {
        blocks.push(section(rooms));
    }

    if let Some(ongoing) = ongoing_gpu_lines(availabilities, now, timezone, holder_displays) {
        blocks.push(SlackBlock::Divider(SlackDividerBlock::new()));
        blocks.push(section(ongoing));
    }

    blocks.push(context(format!(
        "{} 時点",
        to_zoned(now, timezone).format("%-m月%-d日 %H:%M")
    )));

    // 「空いているものを予約」はGPUを予約するフォームを開く。部屋だけ空いているときに出すと、
    // 押しても「空いているGPUがありません」と断ることになる
    if availabilities.iter().any(|availability| {
        availability.is_free_at(now) && matches!(availability.resource(), Resource::Gpu(_))
    }) {
        blocks.push(reserve_action());
    }
    blocks.push(day_actions(day_options));

    SlackMessageContent::new()
        .with_text(headline)
        .with_blocks(blocks)
}

/// 空いているものをそのまま予約するためのボタン
///
/// 空きがないときは押しても選ぶものがないため、呼び出し側が出し分ける。
fn reserve_action() -> SlackBlock {
    let button = SlackBlockButtonElement::new(pt!("空いているものを予約"))
        .with_action_id(SlackActionId::new(ACTION_FREE_RESERVE.to_string()))
        .with_style(SlackBlockButtonStyle::Primary);

    SlackBlock::Actions(SlackActionsBlock::new(vec![
        SlackActionBlockElement::Button(button),
    ]))
}

/// 表示する日を切り替える操作
///
/// よく使う手前の数日はボタンにして1手で押せるようにし、残りはメニューに送る。
/// 「いま」へ戻るボタンは常に置く。日を見た後に現在の状況へ帰る道が要る。
fn day_actions(options: &[DayOption]) -> SlackBlock {
    let mut elements = vec![SlackActionBlockElement::Button(
        SlackBlockButtonElement::new(pt!("いま"))
            .with_action_id(SlackActionId::new(ACTION_FREE_SHOW_DAY.to_string()))
            .with_value(NOW.to_string()),
    )];

    for option in days::buttons(options) {
        elements.push(SlackActionBlockElement::Button(
            SlackBlockButtonElement::new(pt!(option.label.clone()))
                .with_action_id(SlackActionId::new(format!(
                    "{}_{}",
                    ACTION_FREE_SHOW_DAY, option.date
                )))
                .with_value(option.date.to_string()),
        ));
    }

    let menu_items = days::menu_items(options);
    if !menu_items.is_empty() {
        let choices: Vec<SlackBlockChoiceItem<SlackBlockPlainTextOnly>> = menu_items
            .iter()
            .map(|option| {
                SlackBlockChoiceItem::new(pt!(option.label.clone()), option.date.to_string())
            })
            .collect();

        elements.push(SlackActionBlockElement::StaticSelect(
            SlackBlockStaticSelectElement::new()
                .with_action_id(SlackActionId::new(ACTION_FREE_SELECT_DAY.to_string()))
                .with_placeholder(pt!("他の日"))
                .with_options(choices),
        ));
    }

    SlackBlock::Actions(SlackActionsBlock::new(elements))
}

/// リソースの短い表記（例: "gpu-server-1 0,1"）
fn format_resource(resource: &Resource) -> String {
    format_resources_styled(std::slice::from_ref(resource), ResourceStyle::Compact)
}

/// 空いている台数を伝える見出し
///
/// GPUと部屋は数え方が違う（台と件）ため、種類ごとに数えて並べる。
/// 空きのない種類は句ごと省く。
fn headline(availabilities: &[ResourceAvailability], now: DateTime<Utc>) -> String {
    let free_gpus = count_free(availabilities, now, |resource| {
        matches!(resource, Resource::Gpu(_))
    });
    let free_rooms = count_free(availabilities, now, |resource| {
        matches!(resource, Resource::Room { .. })
    });

    let mut parts = Vec::new();
    if free_gpus > 0 {
        parts.push(format!("GPU {}台", free_gpus));
    }
    if free_rooms > 0 {
        parts.push(format!("部屋 {}件", free_rooms));
    }

    if parts.is_empty() {
        return "いま空いているリソースはありません".to_string();
    }

    format!("いま {} が空いています", parts.join("、"))
}

/// 条件に合うリソースのうち、いま空いているものを数える
fn count_free(
    availabilities: &[ResourceAvailability],
    now: DateTime<Utc>,
    matches_kind: impl Fn(&Resource) -> bool,
) -> usize {
    availabilities
        .iter()
        .filter(|availability| matches_kind(availability.resource()))
        .filter(|availability| availability.is_free_at(now))
        .count()
}

/// ひとつも空いていないとき、最も早く空くものを伝える
///
/// 空きがあるときは表と内訳で足りるため何も足さない。
fn earliest_free_line(
    availabilities: &[ResourceAvailability],
    now: DateTime<Utc>,
    timezone: Option<&str>,
) -> Option<String> {
    if availabilities
        .iter()
        .any(|availability| availability.is_free_at(now))
    {
        return None;
    }

    let (resource, free_at) = availabilities
        .iter()
        .filter_map(|availability| {
            availability
                .next_free_at(now)
                .map(|free_at| (availability.resource(), free_at))
        })
        .min_by_key(|(_, free_at)| *free_at)?;

    Some(format!(
        "最も早く空くのは {}（{}）です。",
        format_resource(resource),
        format_moment(free_at, now, timezone)
    ))
}

/// いま空いているGPU（1行）
///
/// 空いているGPUがなければ`None`。
fn free_gpu_line(availabilities: &[ResourceAvailability], now: DateTime<Utc>) -> Option<String> {
    let free: Vec<Resource> = availabilities
        .iter()
        .filter(|availability| {
            matches!(availability.resource(), Resource::Gpu(_)) && availability.is_free_at(now)
        })
        .map(|availability| availability.resource().clone())
        .collect();

    if free.is_empty() {
        return None;
    }

    Some(format!(
        "✅ {}",
        format_resources_styled(&free, ResourceStyle::Compact).replace('\n', " / ")
    ))
}

/// アップロード済みの画像を並べるブロック
fn picture_blocks(pictures: &[SlackFileId], alt_text: &str) -> Vec<SlackBlock> {
    pictures
        .iter()
        .map(|file_id| {
            SlackBlock::Image(SlackImageBlock::new(
                SlackImageUrlOrFile::SlackFile {
                    slack_file: file_id.clone().into(),
                },
                alt_text.to_string(),
            ))
        })
        .collect()
}

/// 表に渡すサーバーとデバイスの状態を設定順に集める
fn servers_of(availabilities: &[ResourceAvailability], now: DateTime<Utc>) -> Vec<grid::Server> {
    let mut servers: Vec<grid::Server> = Vec::new();

    for availability in availabilities {
        let Resource::Gpu(gpu) = availability.resource() else {
            continue;
        };
        let device = grid::Device {
            number: gpu.device_number(),
            is_free: availability.is_free_at(now),
        };

        match servers
            .iter_mut()
            .find(|server| server.name == gpu.server())
        {
            Some(server) => server.devices.push(device),
            None => servers.push(grid::Server {
                name: gpu.server().to_string(),
                devices: vec![device],
            }),
        }
    }

    servers
}

/// 部屋の空き状況（1部屋1行）
///
/// 部屋には番号の並びがないため表にはせず、使用中なら予約者と終了時刻もこの行に書く。
/// 部屋が設定されていなければ`None`。
fn room_lines(
    availabilities: &[ResourceAvailability],
    now: DateTime<Utc>,
    timezone: Option<&str>,
    holder_displays: &HashMap<EmailAddress, String>,
) -> Option<String> {
    let lines: Vec<String> = availabilities
        .iter()
        .filter_map(|availability| {
            let Resource::Room { name } = availability.resource() else {
                return None;
            };

            Some(match availability.state_at(now) {
                AvailabilityState::Free { .. } => format!("✅ {}", name),
                AvailabilityState::Busy(busy) => format!(
                    "🔴 {} — {} 〜{}",
                    name,
                    display_name(busy.holder_email(), holder_displays),
                    format_moment(busy.period().end(), now, timezone)
                ),
            })
        })
        .collect();

    if lines.is_empty() {
        return None;
    }

    Some(format!("*部屋*\n{}", lines.join("\n")))
}

/// 使用中のGPUを予約ごとにまとめた内訳
///
/// 使用中のGPUがなければ`None`。
fn ongoing_gpu_lines(
    availabilities: &[ResourceAvailability],
    now: DateTime<Utc>,
    timezone: Option<&str>,
    holder_displays: &HashMap<EmailAddress, String>,
) -> Option<String> {
    let reservations = ongoing_gpu_reservations(availabilities, now);

    if reservations.is_empty() {
        return None;
    }

    let lines: Vec<String> = reservations
        .iter()
        .map(|reservation| {
            format!(
                "🔴 {} — {} 〜{}",
                format_resources_styled(&reservation.resources, ResourceStyle::Compact)
                    .replace('\n', " / "),
                display_name(&reservation.holder_email, holder_displays),
                format_moment(reservation.ends_at, now, timezone)
            )
        })
        .collect();

    Some(format!("*使用中のGPU*\n{}", lines.join("\n")))
}

/// 内訳に並べる、いま動いている予約
struct OngoingReservation {
    slot_id: ReservedSlotId,
    holder_email: EmailAddress,
    resources: Vec<Resource>,
    ends_at: DateTime<Utc>,
}

/// 使用中のGPUを予約ごとにまとめる
///
/// ひとつの予約が複数のGPUを押さえていれば1件にまとめる。
/// 表と同じ順で読めるよう、最初に現れた順を保つ。
fn ongoing_gpu_reservations(
    availabilities: &[ResourceAvailability],
    now: DateTime<Utc>,
) -> Vec<OngoingReservation> {
    let mut reservations: Vec<OngoingReservation> = Vec::new();

    for availability in availabilities {
        if !matches!(availability.resource(), Resource::Gpu(_)) {
            continue;
        }
        let AvailabilityState::Busy(busy) = availability.state_at(now) else {
            continue;
        };

        match reservations
            .iter_mut()
            .find(|reservation| reservation.slot_id == *busy.slot_id())
        {
            Some(reservation) => reservation.resources.push(availability.resource().clone()),
            None => reservations.push(OngoingReservation {
                slot_id: busy.slot_id().clone(),
                holder_email: busy.holder_email().clone(),
                resources: vec![availability.resource().clone()],
                ends_at: busy.period().end(),
            }),
        }
    }

    reservations
}

/// 予約者の表示名（解決できていなければメールアドレス）
fn display_name(email: &EmailAddress, holder_displays: &HashMap<EmailAddress, String>) -> String {
    holder_displays
        .get(email)
        .cloned()
        .unwrap_or_else(|| email.as_str().to_string())
}

/// 時刻を今日からの近さに応じて整形する
fn format_moment(instant: DateTime<Utc>, now: DateTime<Utc>, timezone: Option<&str>) -> String {
    let zoned = to_zoned(instant, timezone);
    let today = to_zoned(now, timezone).date_naive();
    let time = zoned.format("%H:%M");

    match zoned.date_naive().signed_duration_since(today).num_days() {
        0 => time.to_string(),
        1 => format!("明日 {}", time),
        2 => format!("明後日 {}", time),
        _ => format!("{} {}", zoned.format("%-m/%-d"), time),
    }
}

/// mrkdwnのセクションブロック
fn section(text: impl Into<String>) -> SlackBlock {
    let text: String = text.into();

    SlackBlock::Section(SlackSectionBlock::new().with_text(md!(text)))
}

/// mrkdwnのコンテキストブロック（本文より小さく薄い文字）
fn context(text: impl Into<String>) -> SlackBlock {
    let text: String = text.into();
    let element = SlackContextBlockElement::MarkDown(SlackBlockMarkDownText::new(text));

    SlackBlock::Context(SlackContextBlock::new(vec![element]))
}

#[cfg(test)]
mod tests;
