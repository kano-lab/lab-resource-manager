use super::*;
use crate::domain::aggregates::reservation::value_objects::{
    GpuAmount, GpuRequirement, Resource, Sharing,
};
use crate::domain::common::{EmailAddress, TimePeriod};
use crate::domain::services::reservation::find_candidates;
use crate::infrastructure::config::resource_config::{
    DeviceConfig, NvlinkConfig, RoomConfig, ServerConfig,
};
use std::collections::HashMap;
use std::num::NonZeroU32;

fn config() -> ResourceConfig {
    ResourceConfig {
        servers: vec![ServerConfig {
            name: "Thalys".to_string(),
            devices: (0..2)
                .map(|id| DeviceConfig {
                    id,
                    model: "A100".to_string(),
                    memory_gb: Some(80),
                })
                .collect(),
            notifications: Vec::new(),
            nvlink: vec![NvlinkConfig {
                devices: vec![0, 1],
            }],
        }],
        rooms: vec![RoomConfig {
            name: "モニター部屋".to_string(),
            notifications: Vec::new(),
            capacity: Some(5),
        }],
    }
}

fn now() -> DateTime<Utc> {
    chrono::TimeZone::with_ymd_and_hms(&Utc, 2026, 8, 3, 1, 0, 0).unwrap()
}

fn none() -> Found {
    Found::Candidates(Vec::new(), HashMap::new())
}

fn json(view: &SlackView) -> String {
    serde_json::to_string(view).unwrap()
}

fn modal(view: &SlackView) -> &SlackModalView {
    match view {
        SlackView::Modal(modal) => modal,
        _ => panic!("モーダル"),
    }
}

#[test]
fn the_gpu_screen_lays_out_its_conditions_and_has_a_search_button() {
    let form = FindForm::default();
    let view = build(&form, &none(), &config(), now());

    let text = json(&view);
    for label in [
        "予約対象",
        "サーバー",
        "必要な GPU",
        "予約開始日時",
        "利用時間",
    ] {
        assert!(text.contains(&format!("*{label}*")), "{label}: {text}");
    }
    assert!(text.contains("\"type\":\"layout\""), "{text}");
    assert!(!text.contains("overflow"), "「⋯」は使わない: {text}");
    assert!(
        modal(&view).submit.is_some(),
        "台数の欄があるので送信ボタンが要る"
    );
    assert_eq!(
        FindForm::from_metadata(modal(&view).private_metadata.as_deref()),
        form
    );
}

#[test]
fn the_room_screen_asks_for_people_unless_a_room_is_picked() {
    let by_people = FindForm {
        kind: Kind::Room,
        ..FindForm::default()
    };
    let text = json(&build(&by_people, &none(), &config(), now()));
    assert!(
        text.contains("*利用人数*") && text.contains("モニター部屋"),
        "{text}"
    );
    assert!(!text.contains("*サーバー*"), "{text}");

    let picked = FindForm {
        room: Some("モニター部屋".to_string()),
        ..by_people
    };
    let view = build(&picked, &none(), &config(), now());
    assert!(!json(&view).contains("*利用人数*"));
    assert!(
        modal(&view).submit.is_none(),
        "入力欄が無ければ送信ボタンも無い"
    );
}

#[test]
fn details_show_nvlink_yieldable_and_device_choice() {
    let open = FindForm {
        details_open: true,
        server: Some("Thalys".to_string()),
        ..FindForm::default()
    };

    let text = json(&build(&open, &none(), &config(), now()));

    for label in ["NVLink", "譲渡可の予約", "GPU を選ぶ"] {
        assert!(text.contains(&format!("*{label}*")), "{label}: {text}");
    }
    assert!(text.contains(ACTION_FIND_DEVICES), "{text}");
    assert!(text.contains("▾ 詳細設定"), "{text}");
}

#[test]
fn date_and_time_selects_appear_only_when_asked_for() {
    let plain = json(&build(&FindForm::default(), &none(), &config(), now()));
    assert!(!plain.contains(ACTION_FIND_AT_DAY));

    let at = FindForm {
        when: When::At,
        length_minutes: None,
        ..FindForm::default()
    };
    let text = json(&build(&at, &none(), &config(), now()));
    assert!(text.contains(ACTION_FIND_AT_DAY) && text.contains(ACTION_FIND_UNTIL_TIME));
}

#[test]
fn candidates_name_who_yields_and_say_nvlink() {
    let gpu = |d| {
        Resource::Gpu(
            crate::domain::aggregates::reservation::value_objects::Gpu::new(
                "Thalys".to_string(),
                d,
                "A100".to_string(),
            ),
        )
    };
    let slot = crate::testing::reserved_slot_of_new_one_time_reservation(
        EmailAddress::new("tanaka@example.com".to_string()).unwrap(),
        TimePeriod::new(now(), now() + chrono::Duration::hours(3)).unwrap(),
        vec![gpu(1)],
        None,
    )
    .unwrap()
    .with_sharing(Sharing::Yieldable);
    let two = GpuRequirement::new(None, GpuAmount::Count(NonZeroU32::new(2).unwrap()), false);
    let candidates = find_candidates(
        &two,
        chrono::Duration::hours(1),
        &TimePeriod::new(now(), now() + chrono::Duration::minutes(1)).unwrap(),
        &config().catalog().unwrap(),
        &[slot],
    );
    let mentions = HashMap::from([("tanaka@example.com".to_string(), "<@UTANAKA>".to_string())]);

    let text = json(&build(
        &FindForm::default(),
        &Found::Candidates(candidates, mentions),
        &config(),
        now(),
    ));

    assert!(text.contains("譲ってもらう"), "{text}");
    assert!(text.contains("<@UTANAKA> さん"), "{text}");
    assert!(text.contains("NVLink"), "{text}");
    assert!(text.contains("計160GB"), "{text}");
}

/// 画面の中から、アクションIDが`action_id`の要素を持つブロックを探す
fn block_with(value: &Value, action_id: &str) -> Option<Value> {
    let holds = |v: &Value| v["action_id"] == action_id;
    if holds(&value["element"])
        || value["elements"]
            .as_array()
            .is_some_and(|elements| elements.iter().any(holds))
    {
        return Some(value.clone());
    }
    match value {
        Value::Array(items) => items.iter().find_map(|v| block_with(v, action_id)),
        Value::Object(map) => map.values().find_map(|v| block_with(v, action_id)),
        _ => None,
    }
}

fn screen(form: &FindForm) -> Value {
    serde_json::to_value(build(form, &none(), &config(), now())).unwrap()
}

#[test]
fn a_typed_count_is_reported_as_it_is_typed() {
    let count = block_with(&screen(&FindForm::default()), ACTION_FIND_COUNT).unwrap();

    let triggers = &count["element"]["dispatch_action_config"]["trigger_actions_on"];
    assert!(
        triggers
            .as_array()
            .unwrap()
            .contains(&json!("on_character_entered")),
        "{count}"
    );
}

#[test]
fn searching_by_memory_empties_the_count_and_does_not_require_it() {
    let by_count = screen(&FindForm::default());
    let by_memory = screen(&FindForm {
        amount: Amount::MemoryGb(160),
        ..FindForm::default()
    });

    let count = block_with(&by_memory, ACTION_FIND_COUNT).unwrap();
    assert_eq!(count["optional"], json!(true));
    assert!(count["element"].get("initial_value").is_none(), "{count}");
    for action in [ACTION_FIND_COUNT, ACTION_FIND_MEMORY] {
        assert_ne!(
            block_with(&by_count, action).unwrap()["block_id"],
            block_with(&by_memory, action).unwrap()["block_id"],
            "block_id が同じだと、Slack が前の値を残す"
        );
    }
}

#[test]
fn picked_devices_replace_the_count_and_memory_inputs() {
    let form = FindForm {
        server: Some("Thalys".to_string()),
        devices: vec![0, 1],
        details_open: true,
        ..FindForm::default()
    };

    let view = screen(&form);

    assert!(view.to_string().contains("2台をすべて使います"), "{view}");
    assert!(block_with(&view, ACTION_FIND_COUNT).is_none());
    assert!(block_with(&view, ACTION_FIND_MEMORY).is_none());
    assert!(view.get("submit").is_none(), "入力欄が無い");
}
