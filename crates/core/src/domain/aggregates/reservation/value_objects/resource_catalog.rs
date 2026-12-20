//! 予約できるリソースの一覧と、利用者の指定からの解決

use super::gpu_capacity::{GpuMemory, NvlinkGroup};
use super::resource::{Gpu, Resource};
use std::collections::BTreeMap;
use std::fmt;
use std::num::NonZeroU32;

/// 予約できるリソースの一覧
///
/// 何が予約できるかは研究室ごとの知識であり、利用者が名前と番号で指したリソースは
/// この一覧に照らして初めて予約の対象になる。GPUの型番のように利用者が指さない情報も、
/// この一覧が正本となる。GPUのメモリ量とNVLinkのつながりも、分かるものはここに持つ。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResourceCatalog {
    resources: Vec<Resource>,
    gpu_memory: BTreeMap<(String, u32), GpuMemory>,
    nvlink_groups: Vec<NvlinkGroup>,
    room_capacity: BTreeMap<String, NonZeroU32>,
}

impl ResourceCatalog {
    /// リソースを並べた順で一覧を作る
    pub fn new(resources: impl IntoIterator<Item = Resource>) -> Self {
        Self {
            resources: resources.into_iter().collect(),
            ..Self::default()
        }
    }

    /// GPU 1台のメモリ量を加えた一覧を返す
    ///
    /// # Errors
    /// そのGPUが一覧に無い場合
    pub fn with_gpu_memory(
        mut self,
        server: &str,
        device_number: u32,
        memory: GpuMemory,
    ) -> Result<Self, ResourceSelectionError> {
        self.select_devices(server, &[device_number])?;
        self.gpu_memory
            .insert((server.to_string(), device_number), memory);
        Ok(self)
    }

    /// NVLinkでつながったGPUの組を加えた一覧を返す
    ///
    /// # Errors
    /// 組のGPUが一覧に無い場合
    pub fn with_nvlink_group(mut self, group: NvlinkGroup) -> Result<Self, ResourceSelectionError> {
        let devices: Vec<u32> = group.devices().collect();
        self.select_devices(group.server(), &devices)?;
        self.nvlink_groups.push(group);
        Ok(self)
    }

    /// 部屋の定員を加えた一覧を返す
    ///
    /// # Errors
    /// その部屋が一覧に無い場合
    pub fn with_room_capacity(
        mut self,
        room: &str,
        capacity: NonZeroU32,
    ) -> Result<Self, ResourceSelectionError> {
        self.select(&ResourceSelection::room(room))?;
        self.room_capacity.insert(room.to_string(), capacity);
        Ok(self)
    }

    /// 部屋の定員（設定に無ければ`None`）
    pub fn room_capacity(&self, room: &str) -> Option<NonZeroU32> {
        self.room_capacity.get(room).copied()
    }

    /// GPUのメモリ量（設定に無ければ`None`）
    pub fn gpu_memory(&self, gpu: &Gpu) -> Option<GpuMemory> {
        self.gpu_memory
            .get(&(gpu.server().to_string(), gpu.device_number()))
            .copied()
    }

    /// NVLinkでつながったGPUの組（加えた順）
    pub fn nvlink_groups(&self) -> &[NvlinkGroup] {
        &self.nvlink_groups
    }

    /// サーバーのデバイスが、どれもNVLinkで互いにつながっているか
    ///
    /// 1台以下なら、つなぐ相手がいないので常につながっているとみなす。
    pub fn are_nvlink_connected(&self, server: &str, device_numbers: &[u32]) -> bool {
        device_numbers.len() <= 1
            || self
                .nvlink_groups
                .iter()
                .any(|group| group.contains_all(server, device_numbers))
    }

    /// 予約できるすべてのリソース（作ったときの順）
    pub fn resources(&self) -> &[Resource] {
        &self.resources
    }

    /// 指定が指すリソースを一覧から引く
    ///
    /// # Errors
    /// 指定されたサーバー、デバイス、部屋が一覧に無い場合や、デバイスを1つも指していない場合
    pub fn select(
        &self,
        selection: &ResourceSelection,
    ) -> Result<Vec<Resource>, ResourceSelectionError> {
        match selection {
            ResourceSelection::WholeServer { server } => {
                let devices = self.devices_of(server);
                if devices.is_empty() {
                    return Err(ResourceSelectionError::UnknownServer(server.clone()));
                }
                Ok(devices.into_iter().cloned().collect())
            }
            ResourceSelection::Devices {
                server,
                device_numbers,
            } => self.select_devices(server, device_numbers),
            ResourceSelection::Room { name } => self
                .resources
                .iter()
                .find(|resource| matches!(resource, Resource::Room { name: candidate } if candidate == name))
                .map(|room| vec![room.clone()])
                .ok_or_else(|| ResourceSelectionError::UnknownRoom(name.clone())),
        }
    }

    /// いくつかの指定のどれかが指すリソースを、一覧の順に重複なく引く
    ///
    /// # Errors
    /// どれかの指定が一覧に無いものを指している場合
    pub fn select_any(
        &self,
        selections: &[ResourceSelection],
    ) -> Result<Vec<Resource>, ResourceSelectionError> {
        let mut selected = Vec::new();
        for selection in selections {
            selected.extend(self.select(selection)?);
        }

        Ok(self
            .resources
            .iter()
            .filter(|resource| selected.contains(resource))
            .cloned()
            .collect())
    }

    fn devices_of(&self, server: &str) -> Vec<&Resource> {
        self.resources
            .iter()
            .filter(|resource| matches!(resource, Resource::Gpu(gpu) if gpu.server() == server))
            .collect()
    }

    fn select_devices(
        &self,
        server: &str,
        device_numbers: &[u32],
    ) -> Result<Vec<Resource>, ResourceSelectionError> {
        if device_numbers.is_empty() {
            return Err(ResourceSelectionError::NoDeviceSelected(server.to_string()));
        }
        let devices = self.devices_of(server);
        if devices.is_empty() {
            return Err(ResourceSelectionError::UnknownServer(server.to_string()));
        }

        device_numbers
            .iter()
            .map(|&device_number| {
                devices
                    .iter()
                    .find(|resource| {
                        matches!(resource, Resource::Gpu(gpu) if gpu.device_number() == device_number)
                    })
                    .map(|&device| device.clone())
                    .ok_or_else(|| ResourceSelectionError::UnknownDevice {
                        server: server.to_string(),
                        device_number,
                    })
            })
            .collect()
    }
}

/// 利用者がリソースを指す言い方
///
/// 1つの指定が指すのは、1台のサーバーのGPUか、1つの部屋である。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ResourceSelection {
    /// サーバーのすべてのGPU
    WholeServer {
        /// サーバー名
        server: String,
    },
    /// サーバーの、番号で指したGPU
    Devices {
        /// サーバー名
        server: String,
        /// デバイス番号（1つ以上）
        device_numbers: Vec<u32>,
    },
    /// 部屋
    Room {
        /// 部屋名
        name: String,
    },
}

impl ResourceSelection {
    /// サーバーのGPUを指す。番号が無ければそのサーバーのすべてのGPUを指す
    ///
    /// 「番号を選ばなければ全部」という入力欄から作るためのもの。
    pub fn gpus(server: impl Into<String>, device_numbers: Vec<u32>) -> Self {
        let server = server.into();
        if device_numbers.is_empty() {
            Self::WholeServer { server }
        } else {
            Self::Devices {
                server,
                device_numbers,
            }
        }
    }

    /// 部屋を指す
    pub fn room(name: impl Into<String>) -> Self {
        Self::Room { name: name.into() }
    }
}

/// 指定が予約できるリソースを指していない
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ResourceSelectionError {
    /// GPUを持つサーバーとして一覧に無い
    UnknownServer(String),
    /// サーバーにそのデバイス番号のGPUが無い
    UnknownDevice {
        /// サーバー名
        server: String,
        /// デバイス番号
        device_number: u32,
    },
    /// 部屋として一覧に無い
    UnknownRoom(String),
    /// デバイスを番号で指すはずが、1つも指していない
    NoDeviceSelected(String),
}

impl fmt::Display for ResourceSelectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownServer(server) => write!(f, "サーバー {server} が見つかりません"),
            Self::UnknownDevice {
                server,
                device_number,
            } => write!(
                f,
                "サーバー {server} にデバイス {device_number} が見つかりません"
            ),
            Self::UnknownRoom(name) => write!(f, "部屋 {name} が見つかりません"),
            Self::NoDeviceSelected(server) => {
                write!(f, "サーバー {server} のデバイスが指定されていません")
            }
        }
    }
}

impl std::error::Error for ResourceSelectionError {}

#[cfg(test)]
#[path = "resource_catalog_tests.rs"]
mod tests;
