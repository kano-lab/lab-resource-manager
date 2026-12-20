//! 条件を満たす予約の候補を探す
//!
//! 予約者が「GPU 2台を3時間」のように条件と長さで GPU を求めたとき、サーバーごとに、
//! 条件を満たすデバイスがその長さのあいだ空いている、いちばん早い時間を探す。
//!
//! # 空きの意味
//! [`super::availability`]と同じく、重なる予約枠が無いことを空きとする。

use crate::domain::aggregates::reservation::value_objects::{
    Gpu, GpuRequirement, Resource, ResourceCatalog,
};
use crate::domain::common::TimePeriod;
use crate::domain::read_models::ReservedSlotView;
use candidate::yielding_slots;
pub use candidate::{Candidate, SearchOptions, YieldingSlot};
use candidate_devices::choose_devices;
use chrono::{DateTime, Duration, Utc};
use std::collections::BTreeSet;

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
    find_candidates_with(
        requirement,
        length,
        starts,
        catalog,
        slots,
        &SearchOptions::default(),
    )
}

/// 探し方を決めて、サーバーごとにいちばん早く始められる候補を探す
///
/// 引数は[`find_candidates`]に加えて、探し方（[`SearchOptions`]）。
pub fn find_candidates_with(
    requirement: &GpuRequirement,
    length: Duration,
    starts: &TimePeriod,
    catalog: &ResourceCatalog,
    slots: &[ReservedSlotView],
    options: &SearchOptions,
) -> Vec<Candidate> {
    search(requirement, length, starts, catalog, slots, options)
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
    let options = SearchOptions {
        among: Some(devices),
        ..SearchOptions::default()
    };
    search(requirement, length, starts, catalog, slots, &options)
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
    find_room_candidates_with(length, starts, catalog, slots, &SearchOptions::default())
}

/// 探し方を決めて、部屋ごとにいちばん早く始められる候補を探す
///
/// `options.among`を渡すと、その部屋だけから探す。
pub fn find_room_candidates_with(
    length: Duration,
    starts: &TimePeriod,
    catalog: &ResourceCatalog,
    slots: &[ReservedSlotView],
    options: &SearchOptions,
) -> Vec<Candidate> {
    if length <= Duration::zero() {
        return Vec::new();
    }
    let mut candidates: Vec<Candidate> = catalog
        .resources()
        .iter()
        .filter(|resource| matches!(resource, Resource::Room { .. }))
        .filter(|room| options.among.is_none_or(|among| among.contains(room)))
        .filter(|room| fits(room, options.people, catalog))
        .filter_map(|room| {
            earliest_room(
                room,
                length,
                starts,
                catalog,
                slots,
                options.avoid_yieldable,
            )
        })
        .collect();
    candidates.sort_by_key(|candidate| candidate.period().start());
    candidates
}

fn search(
    requirement: &GpuRequirement,
    length: Duration,
    starts: &TimePeriod,
    catalog: &ResourceCatalog,
    slots: &[ReservedSlotView],
    options: &SearchOptions,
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
        allowed: options.among,
        avoid_yieldable: options.avoid_yieldable,
    };
    let mut candidates: Vec<Candidate> = servers_in(catalog, requirement)
        .into_iter()
        .filter_map(|server| search.earliest_on(&server))
        .collect();
    candidates.sort_by_key(|candidate| candidate.period().start());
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
    avoid_yieldable: bool,
}

fn earliest_room(
    room: &Resource,
    length: Duration,
    starts: &TimePeriod,
    catalog: &ResourceCatalog,
    slots: &[ReservedSlotView],
    avoid_yieldable: bool,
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
            if avoid_yieldable && !is_free(&yieldable, start, end) {
                return None;
            }
            let period = TimePeriod::new(start, end).ok()?;
            let resources = vec![room.clone()];
            let yields = yielding_slots(&resources, &period, slots);
            Some(Candidate::new(resources, period, yields, catalog))
        })
}

/// 部屋が利用人数を収められるか（定員が分からない部屋は収められるものとする）
fn fits(room: &Resource, people: Option<u32>, catalog: &ResourceCatalog) -> bool {
    let (Some(people), Resource::Room { name }) = (people, room) else {
        return true;
    };
    catalog
        .room_capacity(name)
        .is_none_or(|capacity| capacity.get() >= people)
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
            avoid_yieldable,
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
                    return Some(Candidate::new(resources, period, Vec::new(), catalog));
                }
                // 譲ってもらって空くGPUが無ければ、選び直しても同じ
                let free_if_yielded = free_of(true);
                if avoid_yieldable || free_if_yielded.len() == free.len() {
                    return None;
                }
                let resources = choose_devices(&free_if_yielded, requirement, catalog)?;
                let yields = yielding_slots(&resources, &period, slots);
                Some(Candidate::new(resources, period, yields, catalog))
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

#[path = "candidate.rs"]
mod candidate;
#[path = "candidate_devices.rs"]
mod candidate_devices;

#[cfg(test)]
#[path = "candidate_search_tests.rs"]
mod tests;
