//! 「空きを探す」画面の候補の並び
//!
//! 候補は横幅いっぱいの行で並べる（カードは Slack が幅を狭く決めるので使わない）。
//! 譲渡可の予約と重なる候補には、誰の・どのデバイスの・どの時間を譲ってもらうかを添える。

use crate::domain::aggregates::reservation::value_objects::Resource;
use crate::domain::common::TimePeriod;
use crate::domain::services::reservation::Candidate;
use crate::infrastructure::config::{DateFormat, ResourceConfig, TimeStyle};
use crate::infrastructure::notifier::formatter::format_time_styled;
use crate::interface::slack::constants::ACTION_FIND_RESERVE;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use slack_morphism::prelude::*;
use std::collections::HashMap;

/// 画面に並べる候補の数
const SHOWN: usize = 6;

/// 入力から探した結果
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// 候補（開始の早い順）と、譲ってもらう相手の Slack での表し方（メールアドレス → メンション）
    Candidates(Vec<Candidate>, HashMap<String, String>),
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
    /// NVLink でつながった GPU か
    #[serde(default)]
    pub nvlink: bool,
    /// 譲ってもらう予約（1件1行、相手・デバイス・時間）。空なら譲ってもらわない
    #[serde(default)]
    pub yields: Vec<String>,
}

impl CandidatePayload {
    /// 候補から作る
    pub fn of(candidate: &Candidate, mentions: &HashMap<String, String>) -> Self {
        Self {
            name: candidate.server().to_string(),
            room: matches!(candidate.resources().first(), Some(Resource::Room { .. })),
            devices: device_numbers(candidate.resources()),
            start: candidate.period().start(),
            end: candidate.period().end(),
            nvlink: candidate.is_nvlink_connected(),
            yields: candidate
                .yields()
                .iter()
                .map(|y| {
                    let who = mentions
                        .get(y.holder_email().as_str())
                        .cloned()
                        .unwrap_or_else(|| y.holder_email().as_str().to_string());
                    let devices = device_list(y.resources());
                    let what = if devices.is_empty() {
                        String::new()
                    } else {
                        format!("　GPU{devices}")
                    };
                    format!("・{who} さん{what}　{}", period_text(y.overlap()))
                })
                .collect(),
        }
    }

    /// 譲ってもらうか
    pub fn takes_yieldable(&self) -> bool {
        !self.yields.is_empty()
    }
}

/// 候補を並べるブロック
pub fn blocks(found: &Found, config: &ResourceConfig) -> Vec<SlackBlock> {
    let mut blocks = vec![SlackBlock::Header(SlackHeaderBlock::new(pt!("候補")))];
    match found {
        Found::NotSearched(reason) => blocks.push(note(&format!("ℹ️ {reason}"))),
        Found::Candidates(candidates, _) if candidates.is_empty() => blocks.push(note(
            "条件に合う空きが見つかりませんでした。利用時間や予約開始日時、必要な数を変えてみてください",
        )),
        Found::Candidates(candidates, mentions) => {
            for (index, candidate) in candidates.iter().take(SHOWN).enumerate() {
                blocks.extend(candidate_blocks(index, &CandidatePayload::of(candidate, mentions), config));
            }
        }
    }
    blocks
}

fn note(text: &str) -> SlackBlock {
    SlackBlock::Context(SlackContextBlock::new(vec![
        SlackContextBlockElement::MarkDown(SlackBlockMarkDownText::new(text.to_string())),
    ]))
}

fn candidate_blocks(
    index: usize,
    payload: &CandidatePayload,
    config: &ResourceConfig,
) -> Vec<SlackBlock> {
    let takes = payload.takes_yieldable();
    let button = SlackBlockButtonElement::new(pt!(if takes {
        "譲ってもらう"
    } else {
        "予約"
    }
    .to_string()))
    .with_action_id(format!("{ACTION_FIND_RESERVE}{index}").into())
    .with_value(serde_json::to_string(payload).unwrap_or_default());
    let button = if takes {
        button
    } else {
        button.with_style(SlackBlockButtonStyle::Primary)
    };
    let mut blocks = vec![SlackBlock::Section(
        SlackSectionBlock::new()
            .with_text(md!(describe(payload, config)))
            .with_accessory(SlackSectionBlockElement::Button(button)),
    )];
    if takes {
        blocks.push(note(&yield_text(payload)));
    }
    blocks
}

/// 譲ってもらう予約の説明（候補の下や確認画面に出す）
pub fn yield_text(payload: &CandidatePayload) -> String {
    format!(
        "🔁 次の予約と重なります。予約すると、この時間を譲ってもらいます\n{}",
        payload.yields.join("\n")
    )
}

/// 候補の説明（例: "*Thalys GPU2, 7*　A100 80GB ×2・計160GB・NVLink\n📅 今日 13:00 - 15:00"）
pub fn describe(payload: &CandidatePayload, config: &ResourceConfig) -> String {
    let what = if payload.room {
        let capacity = config
            .rooms
            .iter()
            .find(|room| room.name == payload.name)
            .and_then(|room| room.capacity)
            .map(|c| format!("　定員 {c}人"))
            .unwrap_or_default();
        format!("*{}*{capacity}", payload.name)
    } else {
        let devices = payload
            .devices
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "*{} GPU{devices}*{}",
            payload.name,
            gpu_detail(payload, config)
        )
    };
    let when = TimePeriod::new(payload.start, payload.end)
        .map(|period| period_text(&period))
        .unwrap_or_default();
    format!("{what}\n📅 {when}")
}

/// GPU の種類・合計 VRAM・NVLink（例: "　A100 80GB ×2・計160GB・NVLink"）
fn gpu_detail(payload: &CandidatePayload, config: &ResourceConfig) -> String {
    let Some(server) = config.get_server(&payload.name) else {
        return String::new();
    };
    let devices: Vec<_> = payload
        .devices
        .iter()
        .filter_map(|id| server.devices.iter().find(|device| device.id == *id))
        .collect();
    let mut parts = Vec::new();
    if let Some(first) = devices.first()
        && devices.iter().all(|device| device.model == first.model)
    {
        parts.push(if devices.len() > 1 {
            format!("{} ×{}", first.model, devices.len())
        } else {
            first.model.clone()
        });
    }
    let total: u32 = devices.iter().filter_map(|device| device.memory_gb).sum();
    if total > 0 && devices.len() > 1 {
        parts.push(format!("計{total}GB"));
    }
    if payload.nvlink {
        parts.push("NVLink".to_string());
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!("　{}", parts.join("・"))
    }
}

fn period_text(period: &TimePeriod) -> String {
    format_time_styled(period, None, TimeStyle::Relative, DateFormat::Md)
}

fn device_numbers(resources: &[Resource]) -> Vec<u32> {
    resources
        .iter()
        .filter_map(|resource| match resource {
            Resource::Gpu(gpu) => Some(gpu.device_number()),
            Resource::Room { .. } => None,
        })
        .collect()
}

fn device_list(resources: &[Resource]) -> String {
    device_numbers(resources)
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}
