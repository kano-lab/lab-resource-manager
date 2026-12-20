//! 「空きを探す」画面の候補の並び

use crate::domain::aggregates::reservation::value_objects::Resource;
use crate::domain::services::reservation::Candidate;
use crate::infrastructure::config::{DateFormat, ResourceConfig, TimeStyle};
use crate::infrastructure::notifier::formatter::format_time_styled;
use crate::interface::slack::constants::ACTION_FIND_RESERVE;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use slack_morphism::prelude::*;

/// 画面に並べる候補の数
const SHOWN: usize = 6;

/// 入力から探した結果
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// 候補（開始の早い順）
    Candidates(Vec<Candidate>),
    /// 入力がまだ足りないなどで、探せなかった理由
    NotSearched(String),
}

/// 候補の予約ボタンに持たせる、予約に要る最小限のデータ
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidatePayload {
    /// GPUならサーバー名、部屋なら部屋名
    pub name: String,
    /// GPUのデバイス番号（部屋なら空）
    pub devices: Vec<u32>,
    /// 部屋か
    pub room: bool,
    /// 開始
    pub start: DateTime<Utc>,
    /// 終了
    pub end: DateTime<Utc>,
    /// 譲ってよい予約から時間を譲ってもらうか
    pub takes_yieldable: bool,
}

impl CandidatePayload {
    /// 候補から作る
    pub fn of(candidate: &Candidate) -> Self {
        let devices = candidate
            .resources()
            .iter()
            .filter_map(|resource| match resource {
                Resource::Gpu(gpu) => Some(gpu.device_number()),
                Resource::Room { .. } => None,
            })
            .collect::<Vec<_>>();
        Self {
            name: candidate.server().to_string(),
            room: devices.is_empty(),
            devices,
            start: candidate.period().start(),
            end: candidate.period().end(),
            takes_yieldable: candidate.takes_yieldable(),
        }
    }
}

/// 候補を並べるブロック
pub fn blocks(found: &Found, config: &ResourceConfig) -> Vec<SlackBlock> {
    let mut blocks = vec![SlackBlock::Section(
        SlackSectionBlock::new().with_text(md!("*候補*（条件を変えるとすぐ並び直します）")),
    )];
    match found {
        Found::NotSearched(reason) => blocks.push(note(&format!("ℹ️ {reason}"))),
        Found::Candidates(candidates) if candidates.is_empty() => blocks.push(note(
            "条件に合う空きが見つかりませんでした。長さや台数、いつからを変えてみてください",
        )),
        Found::Candidates(candidates) => blocks.extend(
            candidates
                .iter()
                .take(SHOWN)
                .enumerate()
                .map(|(index, candidate)| candidate_block(index, candidate, config)),
        ),
    }
    blocks
}

fn note(text: &str) -> SlackBlock {
    SlackBlock::Context(SlackContextBlock::new(vec![
        SlackContextBlockElement::MarkDown(SlackBlockMarkDownText::new(text.to_string())),
    ]))
}

fn candidate_block(index: usize, candidate: &Candidate, config: &ResourceConfig) -> SlackBlock {
    let payload = CandidatePayload::of(candidate);
    let button_text = if payload.takes_yieldable {
        "譲ってもらう"
    } else {
        "予約"
    };
    let button = SlackBlockButtonElement::new(pt!(button_text.to_string()))
        .with_action_id(format!("{ACTION_FIND_RESERVE}{index}").into())
        .with_value(serde_json::to_string(&payload).unwrap_or_default());
    let button = if payload.takes_yieldable {
        button
    } else {
        button.with_style(SlackBlockButtonStyle::Primary)
    };
    SlackBlock::Section(
        SlackSectionBlock::new()
            .with_text(md!(describe(&payload, config)))
            .with_accessory(SlackSectionBlockElement::Button(button)),
    )
}

/// 候補の説明（例: "*Thalys* GPU0, 1（計160GB）\n📅 8/3 14:00 - 16:00"）
pub fn describe(payload: &CandidatePayload, config: &ResourceConfig) -> String {
    let what = if payload.room {
        format!("*{}*", payload.name)
    } else {
        let devices = payload
            .devices
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "*{}* GPU{devices}{}",
            payload.name,
            memory_text(payload, config)
        )
    };
    let when = crate::domain::common::TimePeriod::new(payload.start, payload.end)
        .map(|period| format_time_styled(&period, None, TimeStyle::Smart, DateFormat::Md))
        .unwrap_or_default();
    let yielded = if payload.takes_yieldable {
        "\n🔁 譲ってよい予約と重なります。予約すると、その時間を譲ってもらいます"
    } else {
        ""
    };
    format!("{what}\n📅 {when}{yielded}")
}

fn memory_text(payload: &CandidatePayload, config: &ResourceConfig) -> String {
    let Some(server) = config.get_server(&payload.name) else {
        return String::new();
    };
    let total: u32 = payload
        .devices
        .iter()
        .filter_map(|id| server.devices.iter().find(|device| device.id == *id))
        .filter_map(|device| device.memory_gb)
        .sum();
    if total == 0 {
        String::new()
    } else {
        format!("（計{total}GB）")
    }
}
