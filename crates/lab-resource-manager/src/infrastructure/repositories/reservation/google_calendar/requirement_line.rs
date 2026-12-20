//! 予約が求めた条件を、イベントの説明に書く1行
//!
//! 条件はアプリが管理する欄に `条件: gpus=2; server=Thalys; nvlink` の形で書く。
//! カレンダーを開いた人にも読めて、アプリが読み戻せる形にしている。

use crate::domain::aggregates::reservation::value_objects::{GpuAmount, GpuMemory, GpuRequirement};
use std::num::NonZeroU32;

/// 条件の行の接頭辞
pub(super) const REQUIREMENT_LINE_PREFIX: &str = "条件: ";

const COUNT_KEY: &str = "gpus";
const MEMORY_KEY: &str = "memory_gb";
const SERVER_KEY: &str = "server";
const NVLINK_FLAG: &str = "nvlink";
const SEPARATOR: &str = "; ";

/// 条件を1行に書く（接頭辞を含む）。書き方を決めていない量なら`None`
pub(super) fn encode(requirement: &GpuRequirement) -> Option<String> {
    let amount = match requirement.amount() {
        GpuAmount::Count(count) => format!("{COUNT_KEY}={count}"),
        GpuAmount::TotalMemory(memory) => format!("{MEMORY_KEY}={}", memory.gb()),
        _ => return None,
    };
    let mut parts = vec![amount];
    if let Some(server) = requirement.server() {
        parts.push(format!("{SERVER_KEY}={server}"));
    }
    if requirement.needs_nvlink() {
        parts.push(NVLINK_FLAG.to_string());
    }
    Some(format!(
        "{REQUIREMENT_LINE_PREFIX}{}",
        parts.join(SEPARATOR)
    ))
}

/// 接頭辞を除いた行を条件として読む。読めなければ`None`
pub(super) fn decode(body: &str) -> Option<GpuRequirement> {
    let mut amount = None;
    let mut server = None;
    let mut needs_nvlink = false;
    for part in body
        .split(';')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        match part.split_once('=') {
            Some((COUNT_KEY, value)) => {
                amount = Some(GpuAmount::Count(value.trim().parse::<NonZeroU32>().ok()?));
            }
            Some((MEMORY_KEY, value)) => {
                let memory = GpuMemory::from_gb(value.trim().parse().ok()?)?;
                amount = Some(GpuAmount::TotalMemory(memory));
            }
            Some((SERVER_KEY, value)) if !value.trim().is_empty() => {
                server = Some(value.trim().to_string());
            }
            None if part == NVLINK_FLAG => needs_nvlink = true,
            _ => return None,
        }
    }
    Some(GpuRequirement::new(server, amount?, needs_nvlink))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(n: u32) -> GpuAmount {
        GpuAmount::Count(NonZeroU32::new(n).unwrap())
    }

    fn round_trip(requirement: &GpuRequirement) -> Option<GpuRequirement> {
        let line = encode(requirement)?;
        decode(line.strip_prefix(REQUIREMENT_LINE_PREFIX)?)
    }

    #[test]
    fn every_requirement_reads_back_as_written() {
        let requirements = [
            GpuRequirement::new(None, count(2), false),
            GpuRequirement::new(Some("Thalys".to_string()), count(1), true),
            GpuRequirement::new(
                None,
                GpuAmount::TotalMemory(GpuMemory::from_gb(160).unwrap()),
                true,
            ),
        ];

        for requirement in requirements {
            assert_eq!(round_trip(&requirement), Some(requirement.clone()));
        }
    }

    #[test]
    fn the_line_is_readable_on_the_calendar() {
        let requirement = GpuRequirement::new(Some("Thalys".to_string()), count(2), true);

        assert_eq!(
            encode(&requirement).as_deref(),
            Some("条件: gpus=2; server=Thalys; nvlink")
        );
    }

    #[test]
    fn anything_unexpected_is_not_a_requirement() {
        for body in [
            "",
            "server=Thalys",
            "gpus=0",
            "gpus=two",
            "memory_gb=0",
            "gpus=2; colour=red",
            "急ぎ",
        ] {
            assert_eq!(decode(body), None, "{body:?}");
        }
    }
}
