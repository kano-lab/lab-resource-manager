//! 条件を満たす予約の候補を探す
//!
//! 予約者が「GPU 2台を3時間」のように条件と長さで GPU を求めたとき、サーバーごとに、
//! 条件を満たすデバイスがその長さのあいだ空いている、いちばん早い時間を探す。
//!
//! # 空きの意味
//! [`super::availability`]と同じく、重なる予約枠が無いことを空きとする。

use crate::domain::aggregates::reservation::value_objects::{
    Gpu, GpuAmount, GpuRequirement, Resource, ResourceCatalog,
};
use crate::domain::common::TimePeriod;
use crate::domain::read_models::ReservedSlotView;
use chrono::{DateTime, Duration, Utc};
use std::collections::BTreeSet;

/// 予約の候補: 1台のサーバーの、条件を満たすデバイスと期間
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    resources: Vec<Resource>,
    period: TimePeriod,
    takes_yieldable: bool,
}

impl Candidate {
    /// 押さえるデバイス（デバイス番号の順）
    pub fn resources(&self) -> &[Resource] {
        &self.resources
    }

    /// 押さえる期間
    pub fn period(&self) -> &TimePeriod {
        &self.period
    }

    /// 譲ってよい予約から時間を譲ってもらう候補か
    ///
    /// 予約すると、重なった譲ってよい予約は時間を譲る。同じ開始時刻なら、
    /// 譲ってもらわずに済む組を先に選ぶ。
    pub fn takes_yieldable(&self) -> bool {
        self.takes_yieldable
    }

    /// デバイスのあるサーバー
    pub fn server(&self) -> &str {
        match &self.resources[0] {
            Resource::Gpu(gpu) => gpu.server(),
            Resource::Room { name } => name,
        }
    }
}

/// サーバーごとに、いちばん早く始められる候補を探す
///
/// # 引数
/// * `requirement` - 求める条件
/// * `length` - 使う長さ
/// * `starts` - 始めてよい時刻の範囲。候補の開始時刻はこの中に収まる
/// * `catalog` - 予約できるリソースの一覧
/// * `slots` - `starts`の始まりから、終わりに`length`を足した時刻までに重なる予約枠
///
/// # 戻り値
/// 開始の早い順（同じなら一覧の順）。条件を満たせないサーバーは含まない。
/// `length`が正でなければ空。
pub fn find_candidates(
    requirement: &GpuRequirement,
    length: Duration,
    starts: &TimePeriod,
    catalog: &ResourceCatalog,
    slots: &[ReservedSlotView],
) -> Vec<Candidate> {
    search(requirement, length, starts, catalog, slots, None)
}

/// 決めたGPUの中から、いちばん早く始められる候補を探す
///
/// 利用者がGPUを個別に選んだときに使う。引数は[`find_candidates`]に加えて、
/// 選んでよいGPU（`devices`）。条件はこの中で満たす。
pub fn find_candidates_among(
    requirement: &GpuRequirement,
    length: Duration,
    starts: &TimePeriod,
    catalog: &ResourceCatalog,
    slots: &[ReservedSlotView],
    devices: &[Resource],
) -> Vec<Candidate> {
    search(requirement, length, starts, catalog, slots, Some(devices))
}

/// 部屋ごとに、いちばん早く始められる候補を探す
///
/// 引数と戻り値は[`find_candidates`]と同じ（条件を除く）。
pub fn find_room_candidates(
    length: Duration,
    starts: &TimePeriod,
    catalog: &ResourceCatalog,
    slots: &[ReservedSlotView],
) -> Vec<Candidate> {
    if length <= Duration::zero() {
        return Vec::new();
    }
    let mut candidates: Vec<Candidate> = catalog
        .resources()
        .iter()
        .filter(|resource| matches!(resource, Resource::Room { .. }))
        .filter_map(|room| earliest_room(room, length, starts, slots))
        .collect();
    candidates.sort_by_key(|candidate| candidate.period.start());
    candidates
}

fn search(
    requirement: &GpuRequirement,
    length: Duration,
    starts: &TimePeriod,
    catalog: &ResourceCatalog,
    slots: &[ReservedSlotView],
    allowed: Option<&[Resource]>,
) -> Vec<Candidate> {
    if length <= Duration::zero() {
        return Vec::new();
    }
    let search = Search {
        requirement,
        length,
        starts,
        catalog,
        slots,
        allowed,
    };
    let mut candidates: Vec<Candidate> = servers_in(catalog, requirement)
        .into_iter()
        .filter_map(|server| search.earliest_on(&server))
        .collect();
    candidates.sort_by_key(|candidate| candidate.period.start());
    candidates
}

/// 1つの検索の入力
struct Search<'a> {
    requirement: &'a GpuRequirement,
    length: Duration,
    starts: &'a TimePeriod,
    catalog: &'a ResourceCatalog,
    slots: &'a [ReservedSlotView],
    allowed: Option<&'a [Resource]>,
}

fn earliest_room(
    room: &Resource,
    length: Duration,
    starts: &TimePeriod,
    slots: &[ReservedSlotView],
) -> Option<Candidate> {
    let firm = periods_of(room, slots, false);
    let yieldable = periods_of(room, slots, true);
    start_times(starts, &[&firm, &yieldable])
        .into_iter()
        .find_map(|start| {
            let end = start + length;
            if !is_free(&firm, start, end) {
                return None;
            }
            Some(Candidate {
                resources: vec![room.clone()],
                period: TimePeriod::new(start, end).ok()?,
                takes_yieldable: !is_free(&yieldable, start, end),
            })
        })
}

/// 条件の対象になるサーバー（一覧の順）
fn servers_in(catalog: &ResourceCatalog, requirement: &GpuRequirement) -> Vec<String> {
    let mut servers: Vec<String> = Vec::new();
    for resource in catalog.resources() {
        if let Resource::Gpu(gpu) = resource
            && requirement
                .server()
                .is_none_or(|wanted| wanted == gpu.server())
            && !servers.iter().any(|server| server == gpu.server())
        {
            servers.push(gpu.server().to_string());
        }
    }
    servers
}

/// 1台のサーバーで、いちばん早い候補を探す
///
/// 空きが変わるのは予約枠が終わる時刻だけなので、`starts`の始まりと、その中で
/// 予約枠が終わる時刻だけを開始時刻として試す。
impl Search<'_> {
    fn earliest_on(&self, server: &str) -> Option<Candidate> {
        let Search {
            requirement,
            length,
            starts,
            catalog,
            slots,
            allowed,
        } = *self;
        let gpus: Vec<&Gpu> = gpus_of(catalog, server)
            .into_iter()
            .filter(|gpu| {
                allowed.is_none_or(|allowed| {
                    allowed
                        .iter()
                        .any(|resource| matches!(resource, Resource::Gpu(g) if g == *gpu))
                })
            })
            .collect();
        let firm: Vec<Periods> = gpus
            .iter()
            .map(|gpu| periods_of(&Resource::Gpu((*gpu).clone()), slots, false))
            .collect();
        let yieldable: Vec<Periods> = gpus
            .iter()
            .map(|gpu| periods_of(&Resource::Gpu((*gpu).clone()), slots, true))
            .collect();
        let all_busy: Vec<&Periods> = firm.iter().chain(&yieldable).collect();
        start_times(starts, &all_busy)
            .into_iter()
            .find_map(|start| {
                let end = start + length;
                let period = TimePeriod::new(start, end).ok()?;
                let free_of = |include_yieldable: bool| -> Vec<&Gpu> {
                    gpus.iter()
                        .enumerate()
                        .filter(|(i, _)| is_free(&firm[*i], start, end))
                        .filter(|(i, _)| include_yieldable || is_free(&yieldable[*i], start, end))
                        .map(|(_, gpu)| *gpu)
                        .collect()
                };
                let free = free_of(false);
                if let Some(resources) = choose_devices(&free, requirement, catalog) {
                    return Some(Candidate {
                        resources,
                        period,
                        takes_yieldable: false,
                    });
                }
                // 譲ってもらって空くGPUが無ければ、選び直しても同じ
                let free_if_yielded = free_of(true);
                if free_if_yielded.len() == free.len() {
                    return None;
                }
                let resources = choose_devices(&free_if_yielded, requirement, catalog)?;
                Some(Candidate {
                    resources,
                    period,
                    takes_yieldable: true,
                })
            })
    }
}

/// 予約枠の期間（開始, 終了）の並び
type Periods = Vec<(DateTime<Utc>, DateTime<Utc>)>;

fn gpus_of<'a>(catalog: &'a ResourceCatalog, server: &str) -> Vec<&'a Gpu> {
    catalog
        .resources()
        .iter()
        .filter_map(|resource| match resource {
            Resource::Gpu(gpu) if gpu.server() == server => Some(gpu),
            _ => None,
        })
        .collect()
}

/// リソースを押さえている予約枠の期間（開始の早い順）
///
/// `yieldable`が真なら譲ってよい予約枠だけ、偽ならそれ以外だけを集める。
fn periods_of(resource: &Resource, slots: &[ReservedSlotView], yieldable: bool) -> Periods {
    let mut periods: Periods = slots
        .iter()
        .filter(|slot| slot.sharing().yields_to_others() == yieldable)
        .filter(|slot| {
            slot.resources()
                .iter()
                .any(|reserved| reserved.conflicts_with(resource))
        })
        .map(|slot| (slot.time_period().start(), slot.time_period().end()))
        .collect();
    periods.sort_unstable();
    periods
}

/// `start`から`end`まで、どの期間とも重ならないか
fn is_free(
    periods: &[(DateTime<Utc>, DateTime<Utc>)],
    start: DateTime<Utc>,
    end: DateTime<Utc>,
) -> bool {
    // 開始の早い順なので、`end`より前に始まる期間だけを見ればよい
    let candidates = periods.partition_point(|(busy_start, _)| *busy_start < end);
    !periods[..candidates]
        .iter()
        .any(|(_, busy_end)| *busy_end > start)
}

fn start_times(starts: &TimePeriod, busy: &[&Periods]) -> Vec<DateTime<Utc>> {
    let ends = busy
        .iter()
        .copied()
        .flatten()
        .map(|(_, end)| *end)
        .filter(|end| *end > starts.start() && *end <= starts.end());
    std::iter::once(starts.start())
        .chain(ends)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// 空いているデバイスから、条件を満たすいちばん少ない組を選ぶ
///
/// NVLink が要るときは、NVLink の組の中（と1台だけの組）から選ぶ。台数が同じなら
/// デバイス番号の小さい組を選ぶ。
fn choose_devices(
    free: &[&Gpu],
    requirement: &GpuRequirement,
    catalog: &ResourceCatalog,
) -> Option<Vec<Resource>> {
    pools(free, requirement, catalog)
        .into_iter()
        .filter_map(|pool| pick_from(pool, requirement, catalog))
        .filter(|resources| requirement.is_met_by(resources, catalog))
        .min_by_key(|resources| (resources.len(), device_numbers(resources)))
}

/// 選ぶ元にするデバイスの集まり
fn pools<'a>(
    free: &[&'a Gpu],
    requirement: &GpuRequirement,
    catalog: &ResourceCatalog,
) -> Vec<Vec<&'a Gpu>> {
    if !requirement.needs_nvlink() {
        return vec![free.to_vec()];
    }
    let linked = catalog.nvlink_groups().iter().map(|group| {
        free.iter()
            .copied()
            .filter(|gpu| group.contains_all(gpu.server(), &[gpu.device_number()]))
            .collect()
    });
    let single = free.iter().map(|gpu| vec![*gpu]);
    linked.chain(single).collect()
}

/// 集まりから、条件の量を満たす最小の組を取る
fn pick_from(
    mut pool: Vec<&Gpu>,
    requirement: &GpuRequirement,
    catalog: &ResourceCatalog,
) -> Option<Vec<Resource>> {
    pool.sort_by_key(|gpu| gpu.device_number());
    let picked: Vec<&Gpu> = match requirement.amount() {
        GpuAmount::Count(count) => pool.into_iter().take(count.get() as usize).collect(),
        GpuAmount::TotalMemory(memory) => {
            // メモリの大きい順に足し、合計に届いたところで止める（台数が最も少なくなる）
            pool.sort_by_key(|gpu| std::cmp::Reverse(catalog.gpu_memory(gpu)));
            let wanted = u64::from(memory.gb());
            let mut total = 0u64;
            let mut picked: Vec<&Gpu> = pool
                .into_iter()
                .take_while(|gpu| {
                    let needs_more = total < wanted;
                    total += catalog.gpu_memory(gpu).map_or(0, |m| u64::from(m.gb()));
                    needs_more
                })
                .collect();
            picked.sort_by_key(|gpu| gpu.device_number());
            picked
        }
    };
    if picked.is_empty() {
        return None;
    }
    Some(
        picked
            .into_iter()
            .map(|gpu| Resource::Gpu(gpu.clone()))
            .collect(),
    )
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

#[cfg(test)]
#[path = "candidate_search_tests.rs"]
mod tests;
