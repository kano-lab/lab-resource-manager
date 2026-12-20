//! GPUのメモリ量とNVLinkのつながり
//!
//! どちらも予約そのものではなく、予約できるGPUの性質である。予約の条件
//! （何台、メモリの合計いくら、NVLinkが要るか）を満たすGPUを探すときに使う。

use std::collections::BTreeSet;
use std::fmt;
use std::num::NonZeroU32;

/// GPU 1台のメモリ量（GB）
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GpuMemory(NonZeroU32);

impl GpuMemory {
    /// GB単位の量から作る。0なら`None`
    pub fn from_gb(gb: u32) -> Option<Self> {
        NonZeroU32::new(gb).map(Self)
    }

    /// GB単位の量
    pub fn gb(self) -> u32 {
        self.0.get()
    }
}

impl fmt::Display for GpuMemory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}GB", self.gb())
    }
}

/// 1台のサーバーの中で、NVLinkで互いにつながったGPUの組
///
/// 組の中のどの2台もつながっている。2台ずつの組（0-1、2-3）も、
/// 全台がつながった組（NVSwitch）も、この形で書ける。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NvlinkGroup {
    server: String,
    devices: BTreeSet<u32>,
}

impl NvlinkGroup {
    /// サーバーとデバイス番号から作る。つながりは2台以上で意味を持つので、それ未満なら`None`
    pub fn new(server: impl Into<String>, devices: impl IntoIterator<Item = u32>) -> Option<Self> {
        let devices: BTreeSet<u32> = devices.into_iter().collect();
        if devices.len() < 2 {
            return None;
        }
        Some(Self {
            server: server.into(),
            devices,
        })
    }

    /// サーバー名
    pub fn server(&self) -> &str {
        &self.server
    }

    /// 組に入るデバイス番号（小さい順）
    pub fn devices(&self) -> impl Iterator<Item = u32> + '_ {
        self.devices.iter().copied()
    }

    /// サーバーのデバイスがすべてこの組に入っているか
    pub fn contains_all(&self, server: &str, devices: &[u32]) -> bool {
        self.server == server && devices.iter().all(|device| self.devices.contains(device))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_must_be_positive() {
        assert_eq!(GpuMemory::from_gb(0), None);
        assert_eq!(GpuMemory::from_gb(80).map(GpuMemory::gb), Some(80));
        assert_eq!(GpuMemory::from_gb(80).unwrap().to_string(), "80GB");
    }

    #[test]
    fn a_group_needs_two_devices_and_ignores_repeats() {
        assert_eq!(NvlinkGroup::new("Thalys", [0]), None);
        assert_eq!(NvlinkGroup::new("Thalys", [0, 0]), None);

        let group = NvlinkGroup::new("Thalys", [1, 0, 1]).unwrap();
        assert_eq!(group.devices().collect::<Vec<_>>(), vec![0, 1]);
    }

    #[test]
    fn contains_all_checks_the_server_and_every_device() {
        let group = NvlinkGroup::new("Thalys", [0, 1]).unwrap();

        assert!(group.contains_all("Thalys", &[1, 0]));
        assert!(!group.contains_all("Thalys", &[0, 2]));
        assert!(!group.contains_all("Freccia", &[0, 1]));
    }
}
