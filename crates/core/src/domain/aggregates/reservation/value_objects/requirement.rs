//! 予約が求めた条件
//!
//! 予約者は「Thalys の GPU を2台」「メモリの合計 160GB、NVLink つき」のように、
//! 特定のデバイスではなく条件で GPU を求めることがある。予約が押さえるのは条件を満たした
//! 具体的なデバイスだが、条件そのものも予約に残す。予約を譲ったあとに同じ条件で探し直したり、
//! 次に同じ条件で予約したりするためである。

use super::gpu_capacity::GpuMemory;
use super::resource::{Gpu, Resource};
use super::resource_catalog::ResourceCatalog;
use std::fmt;
use std::num::NonZeroU32;

/// どれだけの GPU を求めるか
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum GpuAmount {
    /// 台数
    Count(NonZeroU32),
    /// メモリの合計
    TotalMemory(GpuMemory),
}

impl fmt::Display for GpuAmount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Count(count) => write!(f, "GPU {count}台"),
            Self::TotalMemory(memory) => write!(f, "GPUメモリ合計 {memory}"),
        }
    }
}

/// NVLink でつながった GPU をどう扱うか
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NvlinkPreference {
    /// つながった組があれば先に選ぶ。無ければつながっていない組でもよい
    #[default]
    Prefer,
    /// つながった組だけを選ぶ
    Require,
}

/// 予約が求めた GPU の条件
///
/// 条件を満たす GPU は、いつも1台のサーバーの中から選ぶ。複数の GPU を使う仕事は
/// 1台のサーバーの中で動くためである。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GpuRequirement {
    server: Option<String>,
    amount: GpuAmount,
    nvlink: NvlinkPreference,
}

impl GpuRequirement {
    /// 条件を作る
    ///
    /// # Arguments
    /// * `server` - サーバーを決めているならその名前。どのサーバーでもよければ`None`
    /// * `amount` - 台数かメモリの合計
    /// * `needs_nvlink` - 選んだ GPU がすべて NVLink で互いにつながっている必要があるか。
    ///   偽なら、つながった組を先に選ぶだけにする（[`NvlinkPreference::Prefer`]）
    pub fn new(server: Option<String>, amount: GpuAmount, needs_nvlink: bool) -> Self {
        let nvlink = if needs_nvlink {
            NvlinkPreference::Require
        } else {
            NvlinkPreference::Prefer
        };
        Self {
            server,
            amount,
            nvlink,
        }
    }

    /// NVLink の扱いを決めた条件を返す
    pub fn with_nvlink(self, nvlink: NvlinkPreference) -> Self {
        Self { nvlink, ..self }
    }

    /// NVLink の扱い
    pub fn nvlink(&self) -> NvlinkPreference {
        self.nvlink
    }

    /// 決めているサーバー（どのサーバーでもよければ`None`）
    pub fn server(&self) -> Option<&str> {
        self.server.as_deref()
    }

    /// 台数かメモリの合計
    pub fn amount(&self) -> GpuAmount {
        self.amount
    }

    /// NVLink でつながった GPU が要るか（[`NvlinkPreference::Require`]）
    pub fn needs_nvlink(&self) -> bool {
        self.nvlink == NvlinkPreference::Require
    }

    /// リソースがこの条件を満たすか
    ///
    /// すべて同じサーバーの GPU で、サーバーの指定・量・NVLink の条件を満たすとき真。
    /// メモリ量が一覧に無い GPU は、メモリの合計に数えない。
    pub fn is_met_by(&self, resources: &[Resource], catalog: &ResourceCatalog) -> bool {
        let Some(gpus) = gpus_on_one_server(resources) else {
            return false;
        };
        let server = gpus[0].server();
        if self
            .server
            .as_deref()
            .is_some_and(|wanted| wanted != server)
        {
            return false;
        }
        let device_numbers: Vec<u32> = gpus.iter().map(|gpu| gpu.device_number()).collect();
        if self.needs_nvlink() && !catalog.are_nvlink_connected(server, &device_numbers) {
            return false;
        }
        match self.amount {
            GpuAmount::Count(count) => gpus.len() >= count.get() as usize,
            GpuAmount::TotalMemory(memory) => {
                total_memory_gb(&gpus, catalog) >= u64::from(memory.gb())
            }
        }
    }
}

impl fmt::Display for GpuRequirement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.amount)?;
        if let Some(server) = &self.server {
            write!(f, "（{server}）")?;
        }
        if self.needs_nvlink() {
            write!(f, "、NVLink 必須")?;
        }
        Ok(())
    }
}

/// すべてが同じサーバーの GPU なら、その GPU を返す
fn gpus_on_one_server(resources: &[Resource]) -> Option<Vec<&Gpu>> {
    let gpus: Vec<&Gpu> = resources
        .iter()
        .map(|resource| match resource {
            Resource::Gpu(gpu) => Some(gpu),
            Resource::Room { .. } => None,
        })
        .collect::<Option<_>>()?;
    let first = gpus.first()?;
    gpus.iter()
        .all(|gpu| gpu.server() == first.server())
        .then_some(gpus)
}

fn total_memory_gb(gpus: &[&Gpu], catalog: &ResourceCatalog) -> u64 {
    gpus.iter()
        .filter_map(|gpu| catalog.gpu_memory(gpu))
        .map(|memory| u64::from(memory.gb()))
        .sum()
}

#[cfg(test)]
#[path = "requirement_tests.rs"]
mod tests;
