use crate::domain::aggregates::reservation::value_objects::{
    Gpu, GpuMemory, NvlinkGroup, Resource, ResourceCatalog, ResourceSelectionError,
};
use crate::infrastructure::config::notification_format::{
    FormatConfig, NotificationCustomization, TemplateConfig,
};
use crate::infrastructure::config::storage_config::StorageConfig;
use serde::Deserialize;
use std::fs;
use std::num::NonZeroU32;

/// 通知設定の種類と設定値
#[derive(Debug, Deserialize, Clone, PartialEq, Eq, Hash)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum NotificationConfig {
    /// Slack通知設定
    Slack {
        /// Bot Token (xoxb-...)
        bot_token: String,
        /// チャンネルID (C01234567...)
        channel_id: String,
        /// タイムゾーン（オプション）
        #[serde(default)]
        timezone: Option<String>,
        /// メッセージテンプレート（オプション）
        #[serde(default)]
        templates: Option<TemplateConfig>,
        /// フォーマット設定（オプション）
        #[serde(default)]
        format: Option<FormatConfig>,
    },
    /// テスト/開発用モック通知設定
    Mock {
        /// タイムゾーン（オプション）
        #[serde(default)]
        timezone: Option<String>,
        /// メッセージテンプレート（オプション）
        #[serde(default)]
        templates: Option<TemplateConfig>,
        /// フォーマット設定（オプション）
        #[serde(default)]
        format: Option<FormatConfig>,
    },
}

impl NotificationConfig {
    /// タイムゾーン文字列を取得
    pub fn timezone(&self) -> Option<&str> {
        match self {
            NotificationConfig::Slack { timezone, .. } => timezone.as_deref(),
            NotificationConfig::Mock { timezone, .. } => timezone.as_deref(),
        }
    }

    /// カスタマイズ設定を取得（デフォルト値込み）
    pub fn customization(&self) -> NotificationCustomization {
        match self {
            NotificationConfig::Slack {
                templates, format, ..
            }
            | NotificationConfig::Mock {
                templates, format, ..
            } => NotificationCustomization {
                templates: templates.clone().unwrap_or_default(),
                format: format.clone().unwrap_or_default(),
            },
        }
    }
}

/// リソース全体の設定
///
/// 「何が予約できるか」を定義する設定。
/// ストレージバックエンド固有の設定（カレンダーIDなど）は分離された StorageConfig に移した。
#[derive(Debug, Deserialize, Clone)]
pub struct ResourceConfig {
    /// サーバー（GPU）の設定リスト
    pub servers: Vec<ServerConfig>,
    /// 部屋の設定リスト
    pub rooms: Vec<RoomConfig>,
}

/// サーバー（GPU）の設定
#[derive(Debug, Deserialize, Clone)]
pub struct ServerConfig {
    /// サーバー名
    pub name: String,
    /// デバイス（GPU）のリスト
    pub devices: Vec<DeviceConfig>,
    /// 通知設定のリスト
    pub notifications: Vec<NotificationConfig>,
    /// NVLinkで互いにつながったデバイスの組（オプション）
    #[serde(default)]
    pub nvlink: Vec<NvlinkConfig>,
}

/// デバイス（GPU）の設定
#[derive(Debug, Deserialize, Clone)]
pub struct DeviceConfig {
    /// デバイスID
    pub id: u32,
    /// モデル名
    pub model: String,
    /// メモリ量（GB、オプション）。メモリの合計で探すときに使う
    #[serde(default)]
    pub memory_gb: Option<u32>,
}

/// NVLinkで互いにつながったデバイスの組の設定
#[derive(Debug, Deserialize, Clone)]
pub struct NvlinkConfig {
    /// 組に入るデバイスID（2つ以上）
    pub devices: Vec<u32>,
}

/// 部屋の設定
#[derive(Debug, Deserialize, Clone)]
pub struct RoomConfig {
    /// 部屋名
    pub name: String,
    /// 通知設定のリスト
    pub notifications: Vec<NotificationConfig>,
    /// 定員（オプション）。利用人数で部屋を探すときに使う
    #[serde(default)]
    pub capacity: Option<u32>,
}

impl ResourceConfig {
    /// サーバー設定を名前で検索
    pub fn get_server(&self, name: &str) -> Option<&ServerConfig> {
        self.servers.iter().find(|s| s.name == name)
    }

    /// 予約できるリソースを全て列挙する
    ///
    /// 設定に書かれた順（サーバーはデバイス番号順、その後に部屋）で返す。
    fn all_resources(&self) -> Vec<Resource> {
        let gpus = self.servers.iter().flat_map(|server| {
            server.devices.iter().map(move |device| {
                Resource::Gpu(Gpu::new(
                    server.name.clone(),
                    device.id,
                    device.model.clone(),
                ))
            })
        });

        let rooms = self.rooms.iter().map(|room| Resource::Room {
            name: room.name.clone(),
        });

        gpus.chain(rooms).collect()
    }

    /// 予約できるリソースの一覧
    ///
    /// # Errors
    /// メモリ量やNVLinkの組が、設定に無いデバイスを指している場合
    pub fn catalog(&self) -> Result<ResourceCatalog, ResourceSelectionError> {
        let catalog = self.servers.iter().try_fold(
            ResourceCatalog::new(self.all_resources()),
            Self::add_capacity,
        )?;
        self.rooms.iter().try_fold(catalog, |catalog, room| {
            match room.capacity.and_then(NonZeroU32::new) {
                Some(capacity) => catalog.with_room_capacity(&room.name, capacity),
                None => Ok(catalog),
            }
        })
    }

    /// サーバーのデバイスのメモリ量とNVLinkの組を一覧に加える
    fn add_capacity(
        catalog: ResourceCatalog,
        server: &ServerConfig,
    ) -> Result<ResourceCatalog, ResourceSelectionError> {
        let catalog = server.devices.iter().try_fold(catalog, |catalog, device| {
            match device.memory_gb.and_then(GpuMemory::from_gb) {
                Some(memory) => catalog.with_gpu_memory(&server.name, device.id, memory),
                None => Ok(catalog),
            }
        })?;
        server.nvlink.iter().try_fold(catalog, |catalog, link| {
            match NvlinkGroup::new(server.name.clone(), link.devices.iter().copied()) {
                Some(group) => catalog.with_nvlink_group(group),
                None => Ok(catalog),
            }
        })
    }

    /// リソースに対する通知設定を取得
    pub fn get_notifications_for_resource(&self, resource: &Resource) -> Vec<NotificationConfig> {
        match resource {
            Resource::Gpu(gpu) => self
                .servers
                .iter()
                .find(|s| s.name == gpu.server())
                .map(|s| s.notifications.clone())
                .unwrap_or_default(),
            Resource::Room { name } => self
                .rooms
                .iter()
                .find(|r| r.name == *name)
                .map(|r| r.notifications.clone())
                .unwrap_or_default(),
        }
    }
}

/// リソースとストレージ設定の組み合わせ
///
/// resources.tomlから読み込まれた設定を分離するための中間構造。
#[derive(Debug, Deserialize)]
struct ConfigRoot {
    /// サーバー（GPU）の設定リスト
    #[serde(default)]
    servers: Vec<ServerConfig>,
    /// 部屋の設定リスト
    #[serde(default)]
    rooms: Vec<RoomConfig>,
    /// ストレージバックエンド設定
    #[serde(default)]
    storage: Option<StorageConfig>,
}

/// TOMLファイルからリソース設定を読み込む
///
/// `resources.toml` から ResourceConfig と StorageConfig を読み込み、タプルで返す。
///
/// # 検証
/// - すべてのサーバー名・部屋名が storage.calendars に写像を持つことを確認
/// - 欠けている場合は明確なエラーで起動を失敗させる
/// - 逆方向（calendars 側にしかないキー）は警告ログとして出力
pub fn load_config(
    path: impl AsRef<std::path::Path>,
) -> Result<(ResourceConfig, StorageConfig), Box<dyn std::error::Error>> {
    let content = fs::read_to_string(path)?;
    let root: ConfigRoot = toml::from_str(&content)?;

    let server_names: Vec<String> = root.servers.iter().map(|s| s.name.clone()).collect();
    let room_names: Vec<String> = root.rooms.iter().map(|r| r.name.clone()).collect();

    let storage_config = root.storage.ok_or("storage設定が見つかりません")?;

    // 起動時検証: すべてのリソース名がストレージマッピングに存在することを確認
    if let Err(missing) = storage_config.validate_resource_mappings(&server_names, &room_names) {
        let error_msg = format!(
            "resources.toml の以下のリソースが storage.calendars に写像を持ちません:\n  {}",
            missing.join("\n  ")
        );
        return Err(error_msg.into());
    }

    // 警告: storage.calendars に存在するが、リソース定義に存在しないキーを検出
    let unmapped = storage_config.find_unmapped_calendars(&server_names, &room_names);
    if !unmapped.is_empty() {
        tracing::warn!(
            unmapped_calendars = ?unmapped,
            "storage.calendars に定義されているが、resources.toml に存在しないリソース: {:?}",
            unmapped
        );
    }

    let resource_config = ResourceConfig {
        servers: root.servers,
        rooms: root.rooms,
    };
    validate_capacity(&resource_config)?;

    Ok((resource_config, storage_config))
}

/// メモリ量とNVLinkの組の書き方を確かめる
///
/// 0GBのメモリ量や1台だけのNVLinkの組は、一覧を作るときには黙って無視される。
/// 書き間違いに気づけるよう、起動の時点で断る。
fn validate_capacity(config: &ResourceConfig) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(room) = config.rooms.iter().find(|r| r.capacity == Some(0)) {
        return Err(format!("resources.toml: 部屋 {} の capacity が0です", room.name).into());
    }
    for server in &config.servers {
        if let Some(device) = server.devices.iter().find(|d| d.memory_gb == Some(0)) {
            return Err(format!(
                "resources.toml: サーバー {} のデバイス {} の memory_gb が0です",
                server.name, device.id
            )
            .into());
        }
        if let Some(link) = server.nvlink.iter().find(|link| {
            NvlinkGroup::new(server.name.clone(), link.devices.iter().copied()).is_none()
        }) {
            return Err(format!(
                "resources.toml: サーバー {} の nvlink の組 {:?} は2台以上のデバイスを指す必要があります",
                server.name, link.devices
            )
            .into());
        }
    }
    config
        .catalog()
        .map(|_| ())
        .map_err(|error| format!("resources.toml: {error}").into())
}

#[cfg(test)]
mod load_config_tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn create_temp_config(content: &str) -> PathBuf {
        let temp_path = PathBuf::from(format!("/tmp/lrm-test-{}.toml", uuid::Uuid::new_v4()));
        fs::write(&temp_path, content).unwrap();
        temp_path
    }

    #[test]
    fn load_config_validates_all_resources_have_mappings() {
        let config_content = r#"
[[servers]]
name = "gpu-server-1"
notifications = []

[[servers.devices]]
id = 0
model = "A100 80GB PCIe"

[storage]
type = "google_calendar"

[storage.calendars]
"gpu-server-1" = "xxx@group.calendar.google.com"
        "#;
        let path = create_temp_config(config_content);
        let result = load_config(&path);
        let _ = fs::remove_file(&path);

        assert!(result.is_ok(), "valid config should load successfully");
        let (res_config, _storage_config) = result.unwrap();
        assert_eq!(res_config.servers.len(), 1);
        assert_eq!(res_config.servers[0].name, "gpu-server-1");
    }

    #[test]
    fn load_config_fails_when_server_missing_mapping() {
        let config_content = r#"
[[servers]]
name = "gpu-server-1"
notifications = []

[[servers.devices]]
id = 0
model = "A100 80GB PCIe"

[[servers]]
name = "gpu-server-2"
notifications = []

[[servers.devices]]
id = 0
model = "A100 80GB PCIe"

[storage]
type = "google_calendar"

[storage.calendars]
"gpu-server-1" = "xxx@group.calendar.google.com"
        "#;
        let path = create_temp_config(config_content);
        let result = load_config(&path);
        let _ = fs::remove_file(&path);

        assert!(result.is_err(), "should fail when server lacks mapping");
        let err_msg = result.unwrap_err().to_string();
        assert!(
            err_msg.contains("gpu-server-2"),
            "error should mention missing server: {}",
            err_msg
        );
    }

    #[test]
    fn load_config_fails_when_room_missing_mapping() {
        let config_content = r#"
[[rooms]]
name = "Meeting Room A"
notifications = []

[[rooms]]
name = "Meeting Room B"
notifications = []

[storage]
type = "google_calendar"

[storage.calendars]
"Meeting Room A" = "xxx@group.calendar.google.com"
        "#;
        let path = create_temp_config(config_content);
        let result = load_config(&path);
        let _ = fs::remove_file(&path);

        assert!(result.is_err(), "should fail when room lacks mapping");
        let err_msg = result.unwrap_err().to_string();
        assert!(
            err_msg.contains("Meeting Room B"),
            "error should mention missing room: {}",
            err_msg
        );
    }

    const STORAGE: &str = r#"
[storage]
type = "google_calendar"

[storage.calendars]
"Thalys" = "xxx@group.calendar.google.com"
"#;

    fn load(servers: &str) -> Result<(ResourceConfig, StorageConfig), String> {
        let path = create_temp_config(&format!("{servers}\n{STORAGE}"));
        let result = load_config(&path).map_err(|error| error.to_string());
        let _ = fs::remove_file(&path);
        result
    }

    const THALYS: &str = r#"
[[servers]]
name = "Thalys"
notifications = []

[[servers.devices]]
id = 0
model = "A100"
memory_gb = 80

[[servers.devices]]
id = 1
model = "A100"
memory_gb = 80

[[servers.devices]]
id = 2
model = "A100"
"#;

    #[test]
    fn memory_and_nvlink_groups_reach_the_catalog() {
        let (config, _) =
            load(&format!("{THALYS}\n[[servers.nvlink]]\ndevices = [0, 1]\n")).unwrap();
        let catalog = config.catalog().unwrap();
        let gpu = |id| Gpu::new("Thalys".to_string(), id, "A100".to_string());

        assert_eq!(catalog.gpu_memory(&gpu(0)), GpuMemory::from_gb(80));
        assert_eq!(catalog.gpu_memory(&gpu(2)), None);
        assert!(catalog.are_nvlink_connected("Thalys", &[0, 1]));
        assert!(!catalog.are_nvlink_connected("Thalys", &[1, 2]));
    }

    #[test]
    fn an_nvlink_group_naming_an_unknown_device_stops_the_start() {
        let error = load(&format!("{THALYS}\n[[servers.nvlink]]\ndevices = [0, 7]\n")).unwrap_err();

        assert!(error.contains("デバイス 7"), "{error}");
    }

    #[test]
    fn a_one_device_nvlink_group_or_zero_memory_stops_the_start() {
        let single = load(&format!("{THALYS}\n[[servers.nvlink]]\ndevices = [0]\n")).unwrap_err();
        assert!(single.contains("2台以上"), "{single}");

        let zero = load(&THALYS.replacen("memory_gb = 80", "memory_gb = 0", 1)).unwrap_err();
        assert!(zero.contains("memory_gb が0"), "{zero}");
    }

    #[test]
    fn room_capacity_reaches_the_catalog_and_zero_stops_the_start() {
        let rooms = |capacity: &str| {
            format!("{THALYS}\n[[rooms]]\nname = \"会議室\"\nnotifications = []\n{capacity}\n")
        };
        let storage_with_room = |servers: String| {
            let path = create_temp_config(&format!(
                "{servers}\n{STORAGE}\"会議室\" = \"room@group.calendar.google.com\"\n"
            ));
            let result = load_config(&path).map_err(|error| error.to_string());
            let _ = fs::remove_file(&path);
            result
        };

        let (config, _) = storage_with_room(rooms("capacity = 5")).unwrap();
        assert_eq!(
            config
                .catalog()
                .unwrap()
                .room_capacity("会議室")
                .map(|c| c.get()),
            Some(5)
        );

        let error = storage_with_room(rooms("capacity = 0")).unwrap_err();
        assert!(error.contains("capacity が0"), "{error}");
    }
}
