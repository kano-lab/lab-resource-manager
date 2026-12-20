//! 画面を Block Kit Builder で見るための書き出し
//!
//! `PREVIEW_DIR=<出力先> cargo test -p lab-resource-manager --lib preview_dump -- --ignored`
//! で、研究室に近い作り物のデータから全画面の JSON を書き出す。リリースの前に見た目を確かめる。

use super::candidates::{CandidatePayload, Found};
use super::confirm::{self, ConfirmMetadata};
use super::form::{Amount, FindForm, Kind, When};
use super::{outcome, view};
use crate::domain::aggregates::reservation::value_objects::{
    GpuAmount, GpuRequirement, Resource, ResourceSelection, Sharing,
};
use crate::domain::common::{EmailAddress, TimePeriod};
use crate::domain::read_models::ReservedSlotView;
use crate::domain::services::reservation::{
    SearchOptions, find_candidates_with, find_room_candidates_with,
};
use crate::infrastructure::config::ResourceConfig;
use crate::infrastructure::config::resource_config::{
    DeviceConfig, NvlinkConfig, RoomConfig, ServerConfig,
};
use chrono::{DateTime, Datelike, Duration, Local, TimeZone, Timelike, Utc};
use slack_morphism::prelude::SlackView;
use std::collections::HashMap;
use std::num::NonZeroU32;

fn lab() -> ResourceConfig {
    let server = |name: &str, devices: Vec<(u32, &str, u32)>, nvlink: Vec<Vec<u32>>| ServerConfig {
        name: name.to_string(),
        devices: devices
            .into_iter()
            .map(|(id, model, gb)| DeviceConfig {
                id,
                model: model.to_string(),
                memory_gb: Some(gb),
            })
            .collect(),
        notifications: Vec::new(),
        nvlink: nvlink
            .into_iter()
            .map(|devices| NvlinkConfig { devices })
            .collect(),
    };
    let a100 = |i: u32| {
        if i == 5 || i == 6 {
            ("A100 40GB PCIe", 40)
        } else {
            ("A100 80GB PCIe", 80)
        }
    };
    ResourceConfig {
        servers: vec![
            server(
                "Thalys",
                (0..8).map(|i| (i, a100(i).0, a100(i).1)).collect(),
                vec![vec![0, 1], vec![2, 7], vec![3, 4], vec![5, 6]],
            ),
            server(
                "Freccia",
                (0..8)
                    .map(|i| (i, "RTX PRO 6000 Blackwell Max-Q", 96))
                    .collect(),
                vec![],
            ),
        ],
        rooms: vec![RoomConfig {
            name: "モニター部屋".to_string(),
            notifications: Vec::new(),
            capacity: Some(5),
        }],
    }
}

/// 書き出した時刻のちょうどの時（「今日」「明日」の表示が実際と同じになるように）
fn now() -> DateTime<Utc> {
    let local = Local::now();
    Local
        .with_ymd_and_hms(local.year(), local.month(), local.day(), local.hour(), 0, 0)
        .unwrap()
        .with_timezone(&Utc)
}

fn slots(config: &ResourceConfig) -> Vec<ReservedSlotView> {
    let catalog = config.catalog().unwrap();
    let busy = |who: &str, server: &str, devices: &[u32], from: i64, to: i64, sharing: Sharing| {
        let resources: Vec<Resource> = catalog
            .resources()
            .iter()
            .filter(|r| matches!(r, Resource::Gpu(g) if g.server() == server && devices.contains(&g.device_number())))
            .cloned()
            .collect();
        crate::testing::reserved_slot_of_new_one_time_reservation(
            EmailAddress::new(format!("{who}@example.com")).unwrap(),
            TimePeriod::new(now() + Duration::hours(from), now() + Duration::hours(to)).unwrap(),
            resources,
            None,
        )
        .unwrap()
        .with_sharing(sharing)
    };
    vec![
        busy(
            "someone",
            "Thalys",
            &[0, 1, 3, 4],
            -2,
            30,
            Sharing::Exclusive,
        ),
        busy("someone", "Thalys", &[2, 7], -1, 2, Sharing::Exclusive),
        busy(
            "someone",
            "Freccia",
            &[0, 1, 2, 3, 4, 5],
            -2,
            40,
            Sharing::Exclusive,
        ),
        busy("tanaka", "Freccia", &[6], -1, 3, Sharing::Yieldable),
        busy("sato", "Freccia", &[7], 1, 2, Sharing::Yieldable),
    ]
}

fn mentions() -> HashMap<String, String> {
    HashMap::from([
        ("tanaka@example.com".to_string(), "@田中".to_string()),
        ("sato@example.com".to_string(), "@佐藤".to_string()),
    ])
}

fn search(form: &FindForm, config: &ResourceConfig) -> Found {
    let catalog = config.catalog().unwrap();
    let starts = TimePeriod::new(now(), now() + Duration::days(14)).unwrap();
    let length = Duration::minutes(i64::from(form.length_minutes.unwrap_or(120)));
    let slots = slots(config);
    let candidates = match form.kind {
        Kind::Room => {
            let among = form
                .room
                .clone()
                .map(|r| catalog.select(&ResourceSelection::room(r)).unwrap());
            let options = SearchOptions {
                among: among.as_deref(),
                avoid_yieldable: form.avoid_yieldable,
                people: form.people,
            };
            find_room_candidates_with(length, &starts, &catalog, &slots, &options)
        }
        Kind::Gpu => {
            let amount = match form.amount {
                Amount::Gpus(n) => GpuAmount::Count(NonZeroU32::new(n).unwrap()),
                Amount::MemoryGb(gb) => GpuAmount::TotalMemory(
                    crate::domain::aggregates::reservation::value_objects::GpuMemory::from_gb(gb)
                        .unwrap(),
                ),
            };
            let requirement =
                GpuRequirement::new(form.server.clone(), amount, form.nvlink_required);
            let options = SearchOptions {
                avoid_yieldable: form.avoid_yieldable,
                ..SearchOptions::default()
            };
            find_candidates_with(&requirement, length, &starts, &catalog, &slots, &options)
        }
    };
    Found::Candidates(candidates, mentions())
}

/// 研究室に近い作り物のデータで組み立てた、すべての画面（名前と画面）
fn screens() -> Vec<(&'static str, SlackView)> {
    let mut out = Vec::new();
    let mut write = |name: &'static str, view: &SlackView| out.push((name, view.clone()));

    let config = lab();
    let steps: Vec<Duration> = [120, 480, 1440, 4320, 7200]
        .into_iter()
        .map(Duration::minutes)
        .collect();
    let base = FindForm::with_length_steps(&steps);
    let forms: Vec<(&'static str, FindForm)> = vec![
        ("01_gpu", base.clone()),
        (
            "02_gpu_two_details",
            FindForm {
                amount: Amount::Gpus(2),
                details_open: true,
                server: Some("Thalys".to_string()),
                ..base.clone()
            },
        ),
        (
            "03_gpu_two_any_server",
            FindForm {
                amount: Amount::Gpus(2),
                ..base.clone()
            },
        ),
        (
            "04_room_people",
            FindForm {
                kind: Kind::Room,
                people: Some(3),
                ..base.clone()
            },
        ),
        (
            "05_room_picked",
            FindForm {
                kind: Kind::Room,
                room: Some("モニター部屋".to_string()),
                ..base.clone()
            },
        ),
        (
            "06_date_time",
            FindForm {
                when: When::At,
                length_minutes: None,
                ..base.clone()
            },
        ),
    ];
    for (name, form) in &forms {
        let found = if form.when == When::At {
            Found::NotSearched("時刻を選んでください".to_string())
        } else {
            search(form, &config)
        };
        write(name, &view::build(form, &found, &config, now()));
    }

    let two_any = FindForm {
        amount: Amount::Gpus(2),
        ..base.clone()
    };
    let Found::Candidates(candidates, _) = search(&two_any, &config) else {
        panic!()
    };
    let taking = candidates
        .iter()
        .find(|c| c.takes_yieldable())
        .expect("譲ってもらう候補がある");
    let notes = vec![
        "卒論の実験（LLM の微調整）".to_string(),
        "学会の締切前".to_string(),
    ];
    let metadata = ConfirmMetadata::new(
        CandidatePayload::of(taking, &mentions()),
        two_any.clone(),
        notes,
    );
    write("07_confirm", &confirm::build(&metadata, &config));
    let help = confirm::apply(
        confirm::apply(metadata, "confirm_sharing_2", Some("yieldable")),
        confirm::ACTION_SHARING_HELP,
        None,
    );
    write("08_confirm_help", &confirm::build(&help, &config));
    write("09_pending", &outcome::pending());
    write(
        "10_result",
        &outcome::result(
            "✅ 予約しました\n\n💻 Thalys GPU0, 1\n📅 12/21 13:00 - 15:00\n📝 卒論の実験（LLM の微調整）",
        ),
    );
    write(
        "11_alternatives",
        &outcome::alternatives(
            "👤 @someone\n📅 今日 13:00 - 17:00\n💻 Thalys GPU0, 1",
            &two_any,
            &search(&two_any, &config),
            &config,
        ),
    );
    out
}

#[test]
#[ignore]
fn preview_dump() {
    let dir = std::env::var("PREVIEW_DIR").expect("PREVIEW_DIR に出力先を指定する");
    for (name, view) in screens() {
        let mut value = serde_json::to_value(&view).unwrap();
        value.as_object_mut().unwrap().remove("private_metadata");
        std::fs::write(
            format!("{dir}/{name}.json"),
            serde_json::to_string(&value).unwrap(),
        )
        .unwrap();
    }
}

#[test]
fn every_screen_stays_within_block_kit_limits() {
    for (name, view) in screens() {
        let value = serde_json::to_value(&view).unwrap();
        let found = crate::interface::slack::views::block_kit_limits::violations(&value);
        assert!(found.is_empty(), "{name}: {found:?}");
    }
}
