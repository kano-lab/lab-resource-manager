//! MCPツールの入出力DTO
//!
//! ドメインエンティティはserde非依存のため、JSON出力専用のDTOをここに定義する。

use crate::domain::aggregates::reservation::value_objects::{Resource, ResourceSelection};
use crate::domain::aggregates::reservation::{
    RecurrenceEnd, RecurrenceFrequency, RecurrenceRule, Reservation, Schedule,
};
use crate::domain::common::TimePeriod;
use crate::domain::read_models::ReservedSlotView;
use crate::domain::services::reservation::availability::ResourceAvailability;
use crate::infrastructure::config::ResourceConfig;
use crate::interface::mcp::sharing_dto::SharingDto;
use chrono::{DateTime, Utc, Weekday};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// 予約の種類の出力用表現
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReservationKindDto {
    /// 単発予約
    OneTime,
    /// 定期予約
    Recurring,
}

impl ReservationKindDto {
    /// 予約枠が属する予約の種類
    fn of(slot: &ReservedSlotView) -> Self {
        if slot.belongs_to_recurring_reservation() {
            Self::Recurring
        } else {
            Self::OneTime
        }
    }
}

/// 予約枠の出力用DTO
#[derive(Debug, Serialize)]
pub struct ReservedSlotDto {
    /// 予約枠ID（`get_reserved_slot`・`update_reserved_slot`・`end_reserved_slot_early`・`cancel_reserved_slot`に指定できる）
    pub id: String,
    /// この予約枠が属する予約のID（`get_reservation`・`cancel_reservation`に指定できる）
    ///
    /// 単発予約では予約枠IDと同じ値になる。同じ値を持つ予約枠は、同じ定期予約に属する。
    pub reservation_id: String,
    /// この予約枠が属する予約の種類
    pub reservation_kind: ReservationKindDto,
    pub holder_email: String,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub resources: Vec<String>,
    pub notes: Option<String>,
    /// 他の人が重ねてよいか
    pub sharing: SharingDto,
}

impl From<&ReservedSlotView> for ReservedSlotDto {
    fn from(slot: &ReservedSlotView) -> Self {
        Self {
            id: slot.id().as_str().to_string(),
            reservation_id: slot.reservation_id().as_str().to_string(),
            reservation_kind: ReservationKindDto::of(slot),
            holder_email: slot.holder_email().as_str().to_string(),
            start: slot.time_period().start(),
            end: slot.time_period().end(),
            resources: slot.resources().iter().map(|r| r.to_string()).collect(),
            notes: slot.notes().cloned(),
            sharing: slot.sharing().into(),
        }
    }
}

/// 予約枠IDだけを受け取るツールの引数
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReservedSlotIdParams {
    /// 予約枠ID
    pub id: String,
}

/// 予約IDだけを受け取るツールの引数
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReservationIdParams {
    /// 予約ID（予約枠の`reservation_id`）
    pub id: String,
}

/// 繰り返しの規則の出力用DTO
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct RecurrenceDto {
    /// 繰り返しの単位（"daily"・"weekly"・"monthly"・"yearly"）
    pub frequency: &'static str,
    /// 何単位ごとに繰り返すか
    pub interval: u32,
    /// 繰り返す曜日（"mon"〜"sun"、指定がなければ空）
    pub weekdays: Vec<&'static str>,
    /// この時刻まで繰り返す（終わりが回数で決まる、または決まっていない場合は`null`）
    pub until: Option<DateTime<Utc>>,
    /// この回数まで繰り返す（終わりが時刻で決まる、または決まっていない場合は`null`）
    pub count: Option<u32>,
    /// iCalendarの繰り返し指定（RRULEなど）。回の数え方の正本
    pub rules: Vec<String>,
}

impl From<&RecurrenceRule> for RecurrenceDto {
    fn from(rule: &RecurrenceRule) -> Self {
        let (until, count) = match rule.end() {
            RecurrenceEnd::Never => (None, None),
            RecurrenceEnd::Until(until) => (Some(until), None),
            RecurrenceEnd::AfterOccurrences(count) => (None, Some(count)),
        };
        Self {
            frequency: match rule.frequency() {
                RecurrenceFrequency::Daily => "daily",
                RecurrenceFrequency::Weekly => "weekly",
                RecurrenceFrequency::Monthly => "monthly",
                RecurrenceFrequency::Yearly => "yearly",
            },
            interval: rule.interval(),
            weekdays: rule.weekdays().iter().map(weekday_name).collect(),
            until,
            count,
            rules: rule.lines().to_vec(),
        }
    }
}

fn weekday_name(weekday: &Weekday) -> &'static str {
    match weekday {
        Weekday::Mon => "mon",
        Weekday::Tue => "tue",
        Weekday::Wed => "wed",
        Weekday::Thu => "thu",
        Weekday::Fri => "fri",
        Weekday::Sat => "sat",
        Weekday::Sun => "sun",
    }
}

/// 予約の出力用DTO
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReservationDto {
    /// 単発予約
    OneTime {
        id: String,
        holder_email: String,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        resources: Vec<String>,
        notes: Option<String>,
    },
    /// 定期予約
    Recurring {
        id: String,
        holder_email: String,
        resources: Vec<String>,
        notes: Option<String>,
        /// 初回の予約枠の期間（各予約枠の長さはこれに従う）
        first_slot: PeriodDto,
        /// 繰り返しの規則
        recurrence: RecurrenceDto,
        /// 繰り返しを数える時間帯（IANA名。「毎週月曜10時」はこの時間帯の10時）
        time_zone: String,
    },
}

impl From<&Reservation> for ReservationDto {
    fn from(reservation: &Reservation) -> Self {
        let id = reservation.id().as_str().to_string();
        let holder_email = reservation.holder_email().as_str().to_string();
        let resources = reservation
            .resources()
            .iter()
            .map(|r| r.to_string())
            .collect();
        let notes = reservation.notes().cloned();
        match reservation.schedule() {
            Schedule::OneTime(time_period) => Self::OneTime {
                id,
                holder_email,
                start: time_period.start(),
                end: time_period.end(),
                resources,
                notes,
            },
            Schedule::Recurring(recurring) => Self::Recurring {
                id,
                holder_email,
                resources,
                notes,
                first_slot: PeriodDto::from(recurring.first()),
                recurrence: RecurrenceDto::from(recurring.rule()),
                time_zone: recurring.time_zone().name().to_string(),
            },
        }
    }
}

/// `create_reservation`の引数
#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateReservationParams {
    /// リソース種別（"gpu" または "room"）
    pub resource_type: String,
    /// GPU予約時のサーバー名
    #[serde(default)]
    pub server: Option<String>,
    /// GPU予約時のデバイス番号（省略時はサーバーの全デバイス）
    #[serde(default)]
    pub device_numbers: Option<Vec<u32>>,
    /// 部屋予約時の部屋名
    #[serde(default)]
    pub room: Option<String>,
    /// 開始時刻（UTC）
    pub start: DateTime<Utc>,
    /// 終了時刻（UTC）
    pub end: DateTime<Utc>,
    /// 備考
    #[serde(default)]
    pub notes: Option<String>,
    /// 他の人が重ねてよいか（省略時は exclusive）
    #[serde(default)]
    pub sharing: SharingDto,
}

/// `update_reserved_slot`の引数
#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateReservedSlotParams {
    /// 予約枠ID
    pub id: String,
    /// 新しい開始時刻（endと同時に指定、省略時は時間変更なし）
    #[serde(default)]
    pub start: Option<DateTime<Utc>>,
    /// 新しい終了時刻（startと同時に指定、省略時は時間変更なし）
    #[serde(default)]
    pub end: Option<DateTime<Utc>>,
    /// 新しい備考
    #[serde(default)]
    pub notes: Option<String>,
}

/// `list_resources`の出力：予約できるリソースの一覧
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ResourceCatalogDto {
    /// GPUサーバー（`create_reservation`の`server`と`device_numbers`に指定できる値）
    pub servers: Vec<ServerDto>,
    /// 部屋（`create_reservation`の`room`に指定できる値）
    pub rooms: Vec<String>,
}

/// GPUサーバーと、その予約できるデバイス
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ServerDto {
    pub name: String,
    pub devices: Vec<DeviceDto>,
}

/// GPUデバイス
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct DeviceDto {
    pub device_number: u32,
    pub model: String,
}

impl From<&ResourceConfig> for ResourceCatalogDto {
    fn from(config: &ResourceConfig) -> Self {
        Self {
            servers: config
                .servers
                .iter()
                .map(|server| ServerDto {
                    name: server.name.clone(),
                    devices: server
                        .devices
                        .iter()
                        .map(|device| DeviceDto {
                            device_number: device.id,
                            model: device.model.clone(),
                        })
                        .collect(),
                })
                .collect(),
            rooms: config.rooms.iter().map(|room| room.name.clone()).collect(),
        }
    }
}

/// `check_availability`の引数
#[derive(Debug, Deserialize, JsonSchema)]
pub struct CheckAvailabilityParams {
    /// 調べる期間の開始時刻（UTC）
    pub start: DateTime<Utc>,
    /// 調べる期間の終了時刻（UTC）
    pub end: DateTime<Utc>,
    /// このGPUサーバーに絞る（roomとともに省略すると全リソースが対象）
    #[serde(default)]
    pub server: Option<String>,
    /// この部屋に絞る（serverとともに省略すると全リソースが対象）
    #[serde(default)]
    pub room: Option<String>,
}

impl CheckAvailabilityParams {
    /// 絞り込みの指定。空なら予約できるすべてのリソースを調べる
    pub fn selections(&self) -> Vec<ResourceSelection> {
        let server = self
            .server
            .as_ref()
            .map(|server| ResourceSelection::gpus(server.clone(), vec![]));
        let room = self.room.as_ref().map(ResourceSelection::room);

        server.into_iter().chain(room).collect()
    }
}

impl CreateReservationParams {
    /// 予約するリソースの指定
    ///
    /// GPUはデバイス番号を省略するとサーバーのすべてのデバイスを指す。
    ///
    /// # Errors
    /// `resource_type`に合う名前が無い場合や、`resource_type`が不明な場合
    pub fn selection(&self) -> Result<ResourceSelection, String> {
        match self.resource_type.as_str() {
            "gpu" => {
                let server = self
                    .server
                    .clone()
                    .ok_or("GPU予約にはserverの指定が必要です")?;
                Ok(ResourceSelection::gpus(
                    server,
                    self.device_numbers.clone().unwrap_or_default(),
                ))
            }
            "room" => {
                let room = self
                    .room
                    .clone()
                    .ok_or("部屋予約にはroomの指定が必要です")?;
                Ok(ResourceSelection::room(room))
            }
            other => Err(format!("不明なresource_type: {}", other)),
        }
    }
}

/// 期間（開始・終了）の出力用DTO
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct PeriodDto {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

impl From<&TimePeriod> for PeriodDto {
    fn from(period: &TimePeriod) -> Self {
        Self {
            start: period.start(),
            end: period.end(),
        }
    }
}

/// 予約枠で埋まっている区間の出力用DTO
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct BusyPeriodDto {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    /// 押さえている予約枠のID
    pub reserved_slot_id: String,
    /// 押さえている予約枠の予約者
    pub holder_email: String,
}

/// あるリソースの、調べた期間における空きの出力用DTO
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ResourceAvailabilityDto {
    /// リソースの表示名
    pub resource: String,
    /// GPUの場合のサーバー名（`create_reservation`の`server`に指定できる）
    pub server: Option<String>,
    /// GPUの場合のデバイス番号（`create_reservation`の`device_numbers`に指定できる）
    pub device_number: Option<u32>,
    /// 部屋の場合の部屋名（`create_reservation`の`room`に指定できる）
    pub room: Option<String>,
    /// 調べた期間の全体が空いているか
    pub entirely_free: bool,
    /// 空いている区間（開始順）
    pub free_periods: Vec<PeriodDto>,
    /// 予約枠で埋まっている区間（開始順）。期間の外にはみ出す予約枠は期間内の部分だけを示す
    pub busy_periods: Vec<BusyPeriodDto>,
}

impl From<&ResourceAvailability> for ResourceAvailabilityDto {
    fn from(availability: &ResourceAvailability) -> Self {
        let (server, device_number, room) = match availability.resource() {
            Resource::Gpu(gpu) => (
                Some(gpu.server().to_string()),
                Some(gpu.device_number()),
                None,
            ),
            Resource::Room { name } => (None, None, Some(name.clone())),
        };

        Self {
            resource: availability.resource().to_string(),
            server,
            device_number,
            room,
            entirely_free: availability.is_entirely_free(),
            free_periods: availability
                .free_periods()
                .iter()
                .map(PeriodDto::from)
                .collect(),
            busy_periods: availability
                .busy_periods()
                .iter()
                .map(|busy| BusyPeriodDto {
                    start: busy.period().start(),
                    end: busy.period().end(),
                    reserved_slot_id: busy.slot_id().as_str().to_string(),
                    holder_email: busy.holder_email().as_str().to_string(),
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::aggregates::reservation::value_objects::Gpu;
    use crate::domain::common::EmailAddress;
    use crate::domain::services::reservation::availability;
    use crate::infrastructure::config::{DeviceConfig, RoomConfig, ServerConfig};
    use chrono::{Duration, TimeZone};

    fn config() -> ResourceConfig {
        let server = |name: &str, devices: &[u32]| ServerConfig {
            name: name.to_string(),
            devices: devices
                .iter()
                .map(|id| DeviceConfig {
                    id: *id,
                    model: "A100".to_string(),
                    memory_gb: None,
                })
                .collect(),
            notifications: vec![],
            nvlink: Vec::new(),
        };
        ResourceConfig {
            servers: vec![server("Thalys", &[0, 1]), server("Freccia", &[0])],
            rooms: vec![RoomConfig {
                name: "会議室A".to_string(),
                notifications: vec![],
                capacity: None,
            }],
        }
    }

    #[test]
    fn the_catalog_lists_what_can_be_named_when_reserving() {
        let catalog = ResourceCatalogDto::from(&config());

        assert_eq!(
            catalog
                .servers
                .iter()
                .map(|server| (
                    server.name.as_str(),
                    server
                        .devices
                        .iter()
                        .map(|device| device.device_number)
                        .collect::<Vec<_>>()
                ))
                .collect::<Vec<_>>(),
            vec![("Thalys", vec![0, 1]), ("Freccia", vec![0])]
        );
        assert_eq!(catalog.rooms, vec!["会議室A".to_string()]);
    }

    fn availability_params(server: Option<&str>, room: Option<&str>) -> CheckAvailabilityParams {
        CheckAvailabilityParams {
            start: Utc::now(),
            end: Utc::now(),
            server: server.map(str::to_string),
            room: room.map(str::to_string),
        }
    }

    fn reservation_params(
        resource_type: &str,
        server: Option<&str>,
        device_numbers: Option<Vec<u32>>,
        room: Option<&str>,
    ) -> CreateReservationParams {
        CreateReservationParams {
            resource_type: resource_type.to_string(),
            server: server.map(str::to_string),
            device_numbers,
            room: room.map(str::to_string),
            start: Utc::now(),
            end: Utc::now(),
            notes: None,
            sharing: SharingDto::default(),
        }
    }

    #[test]
    fn without_a_filter_nothing_narrows_the_check() {
        assert!(availability_params(None, None).selections().is_empty());
    }

    #[test]
    fn a_server_and_a_room_can_be_checked_together() {
        assert_eq!(
            availability_params(Some("Freccia"), Some("会議室A")).selections(),
            vec![
                ResourceSelection::gpus("Freccia", vec![]),
                ResourceSelection::room("会議室A"),
            ]
        );
    }

    #[test]
    fn a_gpu_reservation_without_device_numbers_takes_the_whole_server() {
        assert_eq!(
            reservation_params("gpu", Some("Thalys"), None, None).selection(),
            Ok(ResourceSelection::gpus("Thalys", vec![]))
        );
        assert_eq!(
            reservation_params("gpu", Some("Thalys"), Some(vec![1]), None).selection(),
            Ok(ResourceSelection::gpus("Thalys", vec![1]))
        );
    }

    #[test]
    fn a_reservation_must_name_what_its_type_needs() {
        assert!(
            reservation_params("gpu", None, None, Some("会議室A"))
                .selection()
                .is_err()
        );
        assert!(
            reservation_params("room", Some("Thalys"), None, None)
                .selection()
                .is_err()
        );
        assert!(
            reservation_params("printer", None, None, None)
                .selection()
                .is_err()
        );
    }

    #[test]
    fn availability_shows_who_holds_the_resource_and_when_it_is_free() {
        let start = Utc.with_ymd_and_hms(2026, 11, 12, 0, 0, 0).unwrap();
        let window = TimePeriod::new(start, start + Duration::hours(6)).unwrap();
        let gpu = Resource::Gpu(Gpu::new("Thalys".to_string(), 0, "A100".to_string()));
        let slot = crate::testing::reserved_slot_of_new_one_time_reservation(
            EmailAddress::new("holder@example.com".to_string()).unwrap(),
            TimePeriod::new(start + Duration::hours(1), start + Duration::hours(2)).unwrap(),
            vec![gpu.clone()],
            None,
        )
        .unwrap();

        let calculated = availability::calculate(&[gpu], &window, std::slice::from_ref(&slot));
        let dto = ResourceAvailabilityDto::from(&calculated[0]);

        assert_eq!(dto.server.as_deref(), Some("Thalys"));
        assert_eq!(dto.device_number, Some(0));
        assert_eq!(dto.room, None);
        assert!(!dto.entirely_free);
        assert_eq!(
            dto.busy_periods,
            vec![BusyPeriodDto {
                start: start + Duration::hours(1),
                end: start + Duration::hours(2),
                reserved_slot_id: slot.id().as_str().to_string(),
                holder_email: "holder@example.com".to_string(),
            }]
        );
        assert_eq!(
            dto.free_periods,
            vec![
                PeriodDto {
                    start,
                    end: start + Duration::hours(1)
                },
                PeriodDto {
                    start: start + Duration::hours(2),
                    end: start + Duration::hours(6)
                },
            ]
        );
    }

    /// 毎週月曜10時（東京）から2時間の定期予約
    fn weekly_reservation() -> Reservation {
        use crate::domain::aggregates::reservation::{RecurringSchedule, ReservationId};
        let first_start = chrono_tz::Asia::Tokyo
            .with_ymd_and_hms(2026, 11, 16, 10, 0, 0)
            .unwrap()
            .with_timezone(&Utc);
        Reservation::reconstruct(
            ReservationId::from_string("weekly".to_string()),
            EmailAddress::new("holder@example.com".to_string()).unwrap(),
            vec![Resource::Gpu(Gpu::new(
                "Thalys".to_string(),
                0,
                "A100".to_string(),
            ))],
            None,
            Schedule::Recurring(RecurringSchedule::new(
                TimePeriod::new(first_start, first_start + Duration::hours(2)).unwrap(),
                RecurrenceRule::parse(vec!["RRULE:FREQ=WEEKLY;BYDAY=MO".to_string()]).unwrap(),
                chrono_tz::Asia::Tokyo,
                Default::default(),
            )),
            None,
        )
        .unwrap()
    }

    #[test]
    fn a_slot_of_a_recurring_reservation_names_the_reservation_it_belongs_to() {
        let reservation = weekly_reservation();
        let window = TimePeriod::new(
            Utc.with_ymd_and_hms(2026, 11, 20, 0, 0, 0).unwrap(),
            Utc.with_ymd_and_hms(2026, 11, 25, 0, 0, 0).unwrap(),
        )
        .unwrap();
        let slot = &reservation.slots_in(&window)[0];

        let dto = ReservedSlotDto::from(&ReservedSlotView::of(&reservation, slot));

        assert_eq!(dto.id, "weekly_20261123T010000Z");
        assert_eq!(dto.reservation_id, "weekly");
        assert_eq!(dto.reservation_kind, ReservationKindDto::Recurring);
    }

    #[test]
    fn a_recurring_reservation_is_returned_with_its_rule_and_time_zone() {
        let json = serde_json::to_value(ReservationDto::from(&weekly_reservation())).unwrap();

        assert_eq!(json["kind"], "recurring");
        assert_eq!(json["id"], "weekly");
        assert_eq!(json["recurrence"]["frequency"], "weekly");
        assert_eq!(json["recurrence"]["weekdays"], serde_json::json!(["mon"]));
        assert_eq!(
            json["recurrence"]["rules"],
            serde_json::json!(["RRULE:FREQ=WEEKLY;BYDAY=MO"])
        );
        assert_eq!(json["time_zone"], "Asia/Tokyo");
        assert_eq!(json["first_slot"]["start"], "2026-11-16T01:00:00Z");
    }
}
