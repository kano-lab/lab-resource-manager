//! `find_candidates`の入出力
//!
//! Slack の「空きを探す」画面と同じ探し方を、AI エージェントから使えるようにする。

use crate::application::usecases::CandidateFilter;
use crate::domain::aggregates::reservation::value_objects::{
    GpuAmount, GpuMemory, GpuRequirement, NvlinkPreference, Resource, ResourceSelection,
};
use crate::domain::common::TimePeriod;
use crate::domain::services::reservation::Candidate;
use chrono::{DateTime, Duration, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::num::NonZeroU32;

/// 候補を探す範囲の既定（日）
const DEFAULT_SEARCH_DAYS: i64 = 14;
/// 候補を探す範囲の上限（日）。メモリ上の写しが持つ先の範囲に収める
const MAX_SEARCH_DAYS: i64 = 60;

/// NVLink の扱い
#[derive(Debug, Clone, Copy, Default, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NvlinkDto {
    /// つながった GPU の組を先に選ぶ（既定）
    #[default]
    Prefer,
    /// つながった GPU の組だけを選ぶ
    Require,
}

/// `find_candidates`の引数
#[derive(Debug, Deserialize, JsonSchema)]
pub struct FindCandidatesParams {
    /// リソース種別（"gpu" または "room"）
    pub resource_type: String,
    /// 利用時間（分）
    pub length_minutes: u32,
    /// これ以降に始める（省略時は今）
    #[serde(default)]
    pub earliest_start: Option<DateTime<Utc>>,
    /// これまでに始める（省略時は earliest_start の14日後、最長60日後）
    #[serde(default)]
    pub latest_start: Option<DateTime<Utc>>,
    /// GPU の台数（vram_gb と同時には指定しない。どちらも省略なら1台、device_numbers を指定したときはその全部）
    #[serde(default)]
    pub gpus: Option<u32>,
    /// 必要な VRAM の合計（GB）
    #[serde(default)]
    pub vram_gb: Option<u32>,
    /// GPU のサーバーを絞る
    #[serde(default)]
    pub server: Option<String>,
    /// GPU を番号で選ぶ（server と一緒に指定する）
    #[serde(default)]
    pub device_numbers: Option<Vec<u32>>,
    /// NVLink の扱い（"prefer" または "require"、省略時は prefer）
    #[serde(default)]
    pub nvlink: NvlinkDto,
    /// 部屋を名前で選ぶ
    #[serde(default)]
    pub room: Option<String>,
    /// 部屋の利用人数（定員がこれ以上の部屋だけを探す）
    #[serde(default)]
    pub people: Option<u32>,
    /// 譲渡可の予約と重なる候補を出さない
    #[serde(default)]
    pub avoid_yieldable: bool,
}

/// 引数から組み立てた検索
pub enum FindRequest {
    /// GPU を探す
    Gpus(GpuRequirement, CandidateFilter, Duration, TimePeriod),
    /// 部屋を探す
    Rooms(CandidateFilter, Duration, TimePeriod),
}

impl FindCandidatesParams {
    /// 検索を組み立てる。引数がおかしければ理由を返す
    pub fn request(&self, now: DateTime<Utc>) -> Result<FindRequest, String> {
        let length = Duration::minutes(i64::from(self.length_minutes));
        if self.length_minutes == 0 {
            return Err("length_minutes は1以上にしてください".to_string());
        }
        let from = self.earliest_start.unwrap_or(now);
        let to = self
            .latest_start
            .unwrap_or(from + Duration::days(DEFAULT_SEARCH_DAYS));
        if to - from > Duration::days(MAX_SEARCH_DAYS) {
            return Err(format!("探せる範囲は最長{MAX_SEARCH_DAYS}日です"));
        }
        let starts = TimePeriod::new(from, to).map_err(|e| e.to_string())?;
        match self.resource_type.as_str() {
            "gpu" => Ok(FindRequest::Gpus(
                self.requirement()?,
                self.gpu_filter()?,
                length,
                starts,
            )),
            "room" => {
                let filter = CandidateFilter::new(
                    self.room.clone().map(ResourceSelection::room),
                    self.avoid_yieldable,
                )
                .with_people(self.people);
                Ok(FindRequest::Rooms(filter, length, starts))
            }
            other => Err(format!("resource_type は gpu か room です（{other}）")),
        }
    }

    fn requirement(&self) -> Result<GpuRequirement, String> {
        let amount = match (self.gpus, self.vram_gb) {
            (Some(_), Some(_)) => return Err("gpus と vram_gb は同時に指定できません".to_string()),
            (_, Some(gb)) => GpuAmount::TotalMemory(
                GpuMemory::from_gb(gb).ok_or("vram_gb は1以上にしてください")?,
            ),
            (count, None) => GpuAmount::Count(
                NonZeroU32::new(count.unwrap_or_else(|| self.chosen_devices()))
                    .ok_or("gpus は1以上にしてください")?,
            ),
        };
        let nvlink = match self.nvlink {
            NvlinkDto::Prefer => NvlinkPreference::Prefer,
            NvlinkDto::Require => NvlinkPreference::Require,
        };
        Ok(GpuRequirement::new(self.server.clone(), amount, false).with_nvlink(nvlink))
    }

    /// 番号で選んだ GPU の台数（選んでいなければ1台）
    fn chosen_devices(&self) -> u32 {
        let chosen: BTreeSet<u32> = self.device_numbers.iter().flatten().copied().collect();
        u32::try_from(chosen.len()).unwrap_or(u32::MAX).max(1)
    }

    fn gpu_filter(&self) -> Result<CandidateFilter, String> {
        let among = match (&self.server, &self.device_numbers) {
            (_, None) => None,
            (Some(server), Some(devices)) => {
                Some(ResourceSelection::gpus(server.clone(), devices.clone()))
            }
            (None, Some(_)) => {
                return Err("device_numbers は server と一緒に指定してください".to_string());
            }
        };
        Ok(CandidateFilter::new(among, self.avoid_yieldable))
    }
}

/// 譲ってもらう予約の出力
#[derive(Debug, Serialize)]
pub struct YieldDto {
    /// 譲ってもらう予約枠のID
    pub reserved_slot_id: String,
    /// その予約者
    pub holder_email: String,
    /// 候補と重なるリソース
    pub resources: Vec<String>,
    /// 譲ってもらう時間（候補と重なる部分）
    pub start: DateTime<Utc>,
    /// 同上の終わり
    pub end: DateTime<Utc>,
}

/// 候補の出力
#[derive(Debug, Serialize)]
pub struct CandidateDto {
    /// GPU ならサーバー名、部屋なら部屋名（create_reservation の server / room に指定する）
    pub name: String,
    /// GPU のデバイス番号（create_reservation の device_numbers に指定する。部屋なら空）
    pub device_numbers: Vec<u32>,
    /// リソースの説明
    pub resources: Vec<String>,
    /// 開始
    pub start: DateTime<Utc>,
    /// 終了
    pub end: DateTime<Utc>,
    /// GPU が NVLink で互いにつながっているか
    pub nvlink_connected: bool,
    /// 予約すると時間を譲ってもらう、譲渡可の予約（空なら譲ってもらわない）
    pub yields: Vec<YieldDto>,
}

impl From<&Candidate> for CandidateDto {
    fn from(candidate: &Candidate) -> Self {
        let device_numbers = candidate
            .resources()
            .iter()
            .filter_map(|r| match r {
                Resource::Gpu(gpu) => Some(gpu.device_number()),
                Resource::Room { .. } => None,
            })
            .collect();
        Self {
            name: candidate.server().to_string(),
            device_numbers,
            resources: candidate
                .resources()
                .iter()
                .map(ToString::to_string)
                .collect(),
            start: candidate.period().start(),
            end: candidate.period().end(),
            nvlink_connected: candidate.is_nvlink_connected(),
            yields: candidate
                .yields()
                .iter()
                .map(|y| YieldDto {
                    reserved_slot_id: y.slot_id().as_str().to_string(),
                    holder_email: y.holder_email().as_str().to_string(),
                    resources: y.resources().iter().map(ToString::to_string).collect(),
                    start: y.overlap().start(),
                    end: y.overlap().end(),
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn params(json: &str) -> FindCandidatesParams {
        serde_json::from_str(json).unwrap()
    }

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 8, 3, 0, 0, 0).unwrap()
    }

    #[test]
    fn a_gpu_search_defaults_to_one_gpu_preferring_nvlink_over_two_weeks() {
        let Ok(FindRequest::Gpus(requirement, filter, length, starts)) =
            params(r#"{"resource_type":"gpu","length_minutes":120}"#).request(now())
        else {
            panic!("GPU を探す");
        };
        assert_eq!(
            requirement.amount(),
            GpuAmount::Count(NonZeroU32::new(1).unwrap())
        );
        assert_eq!(requirement.nvlink(), NvlinkPreference::Prefer);
        assert_eq!(filter, CandidateFilter::default());
        assert_eq!(length, Duration::hours(2));
        assert_eq!(starts.end() - starts.start(), Duration::days(14));
    }

    #[test]
    fn chosen_devices_are_all_wanted_unless_a_count_is_given() {
        let amount = |json: &str| match params(json).request(now()) {
            Ok(FindRequest::Gpus(requirement, ..)) => requirement.amount(),
            _ => panic!("GPU を探す"),
        };
        let count = |n| GpuAmount::Count(NonZeroU32::new(n).unwrap());

        assert_eq!(
            amount(
                r#"{"resource_type":"gpu","length_minutes":60,"server":"Thalys","device_numbers":[0,1,2]}"#
            ),
            count(3)
        );
        assert_eq!(
            amount(
                r#"{"resource_type":"gpu","length_minutes":60,"server":"Thalys","device_numbers":[0,1,2],"gpus":2}"#
            ),
            count(2)
        );
    }

    #[test]
    fn rooms_can_be_found_by_people_or_name() {
        let Ok(FindRequest::Rooms(filter, _, _)) = params(
            r#"{"resource_type":"room","length_minutes":60,"people":4,"avoid_yieldable":true}"#,
        )
        .request(now()) else {
            panic!("部屋を探す");
        };
        assert_eq!(
            filter,
            CandidateFilter::new(None, true).with_people(Some(4))
        );
    }

    #[test]
    fn contradictory_or_out_of_range_arguments_are_refused() {
        for json in [
            r#"{"resource_type":"gpu","length_minutes":60,"gpus":2,"vram_gb":160}"#,
            r#"{"resource_type":"gpu","length_minutes":0}"#,
            r#"{"resource_type":"gpu","length_minutes":60,"device_numbers":[0]}"#,
            r#"{"resource_type":"desk","length_minutes":60}"#,
            r#"{"resource_type":"gpu","length_minutes":60,"earliest_start":"2026-08-03T00:00:00Z","latest_start":"2026-12-03T00:00:00Z"}"#,
        ] {
            assert!(params(json).request(now()).is_err(), "{json}");
        }
    }
}
