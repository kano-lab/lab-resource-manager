//! 「空きを探す」画面の入力
//!
//! Slackはモーダルの中の操作を、変えた欄の値だけで知らせてくる。画面全体の入力は
//! モーダルの`private_metadata`にJSONで持ち、操作のたびに変えた欄だけを反映する。

use crate::domain::aggregates::reservation::value_objects::{
    GpuAmount, GpuMemory, GpuRequirement, ResourceSelection,
};
use crate::domain::common::TimePeriod;
use crate::domain::services::reservation::length_suggestions;
use chrono::{DateTime, Duration, Local, NaiveDate, NaiveTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;

/// どこまで先まで探すか
const SEARCH_HORIZON_DAYS: i64 = 14;

/// いつから使うか
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum When {
    /// 今から（空いていなければ空き次第）
    #[default]
    Now,
    /// 何分後から
    In(u32),
    /// 今日のうちに始める
    Today,
    /// 明日のうちに始める
    Tomorrow,
    /// 日時を指定する（`FindForm::at_day`と`at_time`）
    At,
}

/// どれだけ使うか
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Amount {
    /// GPUの台数
    Gpus(u32),
    /// GPUメモリの合計（GB）
    MemoryGb(u32),
    /// 部屋
    Room,
}

impl Default for Amount {
    fn default() -> Self {
        Self::Gpus(1)
    }
}

/// 「空きを探す」画面の入力
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindForm {
    /// いつから
    pub when: When,
    /// `When::At`の日
    pub at_day: Option<NaiveDate>,
    /// `When::At`の時刻
    pub at_time: Option<NaiveTime>,
    /// 長さ（分）。`None`なら終了日時を指定する
    pub length_minutes: Option<u32>,
    /// 長さを「ほかの長さ」から選んでいるか
    #[serde(default)]
    pub length_other: bool,
    /// 長さの主な選択肢（分、短い順）。開いたときに最近の予約の長さから作る
    #[serde(default = "default_length_steps")]
    pub length_steps: Vec<u32>,
    /// 終了日時を指定するときの日
    pub until_day: Option<NaiveDate>,
    /// 終了日時を指定するときの時刻
    pub until_time: Option<NaiveTime>,
    /// どれだけ
    pub amount: Amount,
    /// 「条件を細かく」を開いているか
    pub details_open: bool,
    /// サーバーを絞る
    pub server: Option<String>,
    /// GPUを個別に選ぶ（`server`のデバイス番号）
    pub devices: Vec<u32>,
    /// NVLinkでつながったGPUが要るか
    pub needs_nvlink: bool,
}

impl Default for FindForm {
    fn default() -> Self {
        Self {
            when: When::Now,
            at_day: None,
            at_time: None,
            length_minutes: Some(120),
            length_other: false,
            length_steps: default_length_steps(),
            until_day: None,
            until_time: None,
            amount: Amount::default(),
            details_open: false,
            server: None,
            devices: Vec::new(),
            needs_nvlink: false,
        }
    }
}

/// 入力から組み立てた検索
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FindQuery {
    /// 条件でGPUを探す
    Gpus {
        /// 求める条件
        requirement: GpuRequirement,
        /// 個別に選んだGPU（選んでいなければ`None`）
        among: Option<ResourceSelection>,
        /// 長さ
        length: Duration,
        /// 始めてよい範囲
        starts: TimePeriod,
    },
    /// 部屋を探す
    Rooms {
        /// 長さ
        length: Duration,
        /// 始めてよい範囲
        starts: TimePeriod,
    },
}

/// 何も分からないときの長さの選択肢（分）
fn default_length_steps() -> Vec<u32> {
    length_suggestions::default_lengths()
        .iter()
        .filter_map(|length| u32::try_from(length.num_minutes()).ok())
        .collect()
}

impl FindForm {
    /// 長さの選択肢を持たせた入力。長さは選択肢の真ん中を選んでおく
    pub fn with_length_steps(lengths: &[Duration]) -> Self {
        let steps: Vec<u32> = lengths
            .iter()
            .filter_map(|length| u32::try_from(length.num_minutes()).ok())
            .filter(|minutes| *minutes > 0)
            .collect();
        if steps.is_empty() {
            return Self::default();
        }
        Self {
            length_minutes: Some(steps[steps.len() / 2]),
            length_steps: steps,
            ..Self::default()
        }
    }

    /// `private_metadata`から読む。読めなければ既定の入力
    pub fn from_metadata(metadata: Option<&str>) -> Self {
        metadata
            .and_then(|json| serde_json::from_str(json).ok())
            .unwrap_or_default()
    }

    /// `private_metadata`に書く
    pub fn to_metadata(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// 検索を組み立てる。まだ組み立てられない入力（日時の指定が途中など）なら`Err`で理由を返す
    pub fn query(&self, now: DateTime<Utc>) -> Result<FindQuery, &'static str> {
        let starts = self.starts(now)?;
        let length = match self.length_minutes {
            Some(minutes) => Duration::minutes(i64::from(minutes)),
            None => self.until()? - starts.start(),
        };
        if length <= Duration::zero() {
            return Err("終了日時は開始より後にしてください");
        }
        // 終了日時を決めたときは、決めた開始時刻ちょうどだけを試す
        let starts = if self.length_minutes.is_none() {
            TimePeriod::new(starts.start(), starts.start() + Duration::minutes(1))
                .map_err(|_| "開始日時を読めません")?
        } else {
            starts
        };
        match self.amount {
            Amount::Room => Ok(FindQuery::Rooms { length, starts }),
            amount => Ok(FindQuery::Gpus {
                requirement: self.requirement(amount)?,
                among: self.among(),
                length,
                starts,
            }),
        }
    }

    /// 始めてよい範囲
    fn starts(&self, now: DateTime<Utc>) -> Result<TimePeriod, &'static str> {
        let horizon = |from: DateTime<Utc>| from + Duration::days(SEARCH_HORIZON_DAYS);
        let (from, to) = match self.when {
            When::Now => (now, horizon(now)),
            When::In(minutes) => {
                let from = now + Duration::minutes(i64::from(minutes));
                (from, horizon(from))
            }
            When::Today => (now, local_midnight_after(now, 1)?),
            When::Tomorrow => (local_midnight_after(now, 1)?, local_midnight_after(now, 2)?),
            When::At => {
                let at = local(
                    self.at_day.ok_or("日を選んでください")?,
                    self.at_time.ok_or("時刻を選んでください")?,
                )?;
                (at, horizon(at))
            }
        };
        TimePeriod::new(from, to).map_err(|_| "今日はもう始められる時間がありません")
    }

    fn until(&self) -> Result<DateTime<Utc>, &'static str> {
        local(
            self.until_day.ok_or("終了日を選んでください")?,
            self.until_time.ok_or("終了時刻を選んでください")?,
        )
    }

    /// 予約に残す条件
    ///
    /// 部屋や、GPUを個別に選んだときは、条件ではなく選んだものを予約するので`None`。
    pub fn requirement_to_keep(&self) -> Option<GpuRequirement> {
        if self.among().is_some() {
            return None;
        }
        self.requirement(self.amount).ok()
    }

    fn requirement(&self, amount: Amount) -> Result<GpuRequirement, &'static str> {
        let amount = match amount {
            Amount::Gpus(count) => {
                GpuAmount::Count(NonZeroU32::new(count).ok_or("台数は1以上にしてください")?)
            }
            Amount::MemoryGb(gb) => GpuAmount::TotalMemory(
                GpuMemory::from_gb(gb).ok_or("メモリは1GB以上にしてください")?,
            ),
            Amount::Room => return Err("部屋はGPUの条件になりません"),
        };
        Ok(GpuRequirement::new(
            self.server.clone(),
            amount,
            self.needs_nvlink,
        ))
    }

    fn among(&self) -> Option<ResourceSelection> {
        let server = self.server.as_ref()?;
        (!self.devices.is_empty())
            .then(|| ResourceSelection::gpus(server.clone(), self.devices.clone()))
    }
}

/// 表示の時間帯での日時
fn local(day: NaiveDate, time: NaiveTime) -> Result<DateTime<Utc>, &'static str> {
    Local
        .from_local_datetime(&day.and_time(time))
        .earliest()
        .map(|at| at.with_timezone(&Utc))
        .ok_or("その日時は存在しません")
}

/// 表示の時間帯で、`days`日後の0時
fn local_midnight_after(now: DateTime<Utc>, days: i64) -> Result<DateTime<Utc>, &'static str> {
    let day = now.with_timezone(&Local).date_naive() + Duration::days(days);
    local(day, NaiveTime::MIN)
}

#[cfg(test)]
#[path = "form_tests.rs"]
mod tests;
