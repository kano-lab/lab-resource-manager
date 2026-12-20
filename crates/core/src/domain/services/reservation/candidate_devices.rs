//! 空いているデバイスから、条件を満たす組を選ぶ

use crate::domain::aggregates::reservation::value_objects::{
    Gpu, GpuAmount, GpuRequirement, NvlinkPreference, Resource, ResourceCatalog,
};

/// 空いているデバイスから、条件を満たすいちばん少ない組を選ぶ
///
/// NVLink が必須なら、NVLink の組の中（と1台だけの組）から選ぶ。考慮するだけなら、
/// まず NVLink の組の中から選び、無ければ空いているデバイス全体から選ぶ。
/// 台数が同じならデバイス番号の小さい組を選ぶ。
pub(super) fn choose_devices(
    free: &[&Gpu],
    requirement: &GpuRequirement,
    catalog: &ResourceCatalog,
) -> Option<Vec<Resource>> {
    let best = |pools: Vec<Vec<&Gpu>>| {
        pools
            .into_iter()
            .filter_map(|pool| pick_from(pool, requirement, catalog))
            .filter(|resources| requirement.is_met_by(resources, catalog))
            .min_by_key(|resources| (resources.len(), device_numbers(resources)))
    };
    let linked = linked_pools(free, catalog);
    match requirement.nvlink() {
        NvlinkPreference::Require => {
            let singles = free.iter().map(|gpu| vec![*gpu]);
            best(linked.into_iter().chain(singles).collect())
        }
        _ => best(linked).or_else(|| best(vec![free.to_vec()])),
    }
}

/// NVLink の組ごとの、空いているデバイス
fn linked_pools<'a>(free: &[&'a Gpu], catalog: &ResourceCatalog) -> Vec<Vec<&'a Gpu>> {
    catalog
        .nvlink_groups()
        .iter()
        .map(|group| {
            free.iter()
                .copied()
                .filter(|gpu| group.contains_all(gpu.server(), &[gpu.device_number()]))
                .collect()
        })
        .collect()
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

pub(super) fn device_numbers(resources: &[Resource]) -> Vec<u32> {
    resources
        .iter()
        .filter_map(|resource| match resource {
            Resource::Gpu(gpu) => Some(gpu.device_number()),
            Resource::Room { .. } => None,
        })
        .collect()
}
