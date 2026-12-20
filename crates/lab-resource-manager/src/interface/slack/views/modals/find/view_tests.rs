use super::*;
use crate::domain::aggregates::reservation::value_objects::{Gpu, Resource};
use crate::domain::common::TimePeriod;
use crate::domain::services::reservation::{Candidate, find_candidates};
use crate::infrastructure::config::resource_config::{DeviceConfig, ServerConfig};
use crate::interface::slack::views::modals::find::candidates::CandidatePayload;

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
            nvlink: Vec::new(),
        }],
        rooms: Vec::new(),
    }
}

fn now() -> DateTime<Utc> {
    chrono::TimeZone::with_ymd_and_hms(&Utc, 2026, 8, 3, 1, 0, 0).unwrap()
}

/// 何も予約されていない Thalys で、GPU 2台を2時間
fn two_gpus() -> Vec<Candidate> {
    let requirement = crate::domain::aggregates::reservation::value_objects::GpuRequirement::new(
        None,
        crate::domain::aggregates::reservation::value_objects::GpuAmount::Count(
            std::num::NonZeroU32::new(2).unwrap(),
        ),
        false,
    );
    let catalog = config().catalog().unwrap();
    find_candidates(
        &requirement,
        Duration::hours(2),
        &TimePeriod::new(now(), now() + Duration::days(1)).unwrap(),
        &catalog,
        &[],
    )
}

fn json(view: &SlackView) -> String {
    serde_json::to_string(view).unwrap()
}

#[test]
fn the_form_travels_with_the_view_and_candidates_carry_what_to_reserve() {
    let form = FindForm {
        amount: Amount::Gpus(2),
        ..FindForm::default()
    };
    let view = build(&form, &Found::Candidates(two_gpus()), &config(), now());

    let SlackView::Modal(modal) = &view else {
        panic!("モーダル");
    };
    assert_eq!(
        FindForm::from_metadata(modal.private_metadata.as_deref()),
        form
    );
    assert!(modal.submit.is_none(), "送信ボタンは要らない");
    let text = json(&view);
    assert!(text.contains("find_reserve_0"), "{text}");
    assert!(text.contains("（計160GB）"), "{text}");
    let payload = CandidatePayload::of(&two_gpus()[0]);
    assert_eq!(payload.devices, vec![0, 1]);
    assert!(!payload.room);
}

#[test]
fn date_and_time_selects_appear_only_when_asked_for() {
    let plain = json(&build(
        &FindForm::default(),
        &Found::Candidates(Vec::new()),
        &config(),
        now(),
    ));
    assert!(!plain.contains(ACTION_FIND_AT_DAY));
    assert!(!plain.contains(ACTION_FIND_UNTIL_DAY));

    let at = FindForm {
        when: When::At,
        length_minutes: None,
        ..FindForm::default()
    };
    let text = json(&build(
        &at,
        &Found::Candidates(Vec::new()),
        &config(),
        now(),
    ));
    assert!(text.contains(ACTION_FIND_AT_DAY) && text.contains(ACTION_FIND_AT_TIME));
    assert!(text.contains(ACTION_FIND_UNTIL_DAY) && text.contains(ACTION_FIND_UNTIL_TIME));
}

#[test]
fn details_show_servers_devices_and_nvlink_once_opened() {
    let closed = json(&build(
        &FindForm::default(),
        &Found::Candidates(Vec::new()),
        &config(),
        now(),
    ));
    assert!(!closed.contains(ACTION_FIND_SERVER));

    let open = FindForm {
        details_open: true,
        server: Some("Thalys".to_string()),
        ..FindForm::default()
    };
    let text = json(&build(
        &open,
        &Found::Candidates(Vec::new()),
        &config(),
        now(),
    ));
    assert!(text.contains(ACTION_FIND_SERVER), "{text}");
    assert!(text.contains(ACTION_FIND_DEVICES), "{text}");
    assert!(text.contains(ACTION_FIND_NVLINK), "{text}");
}

#[test]
fn a_reason_or_an_empty_result_is_said_in_words() {
    let reason = json(&build(
        &FindForm::default(),
        &Found::NotSearched("時刻を選んでください".to_string()),
        &config(),
        now(),
    ));
    assert!(reason.contains("時刻を選んでください"));

    let none = json(&build(
        &FindForm::default(),
        &Found::Candidates(Vec::new()),
        &config(),
        now(),
    ));
    assert!(none.contains("見つかりませんでした"));
}

#[test]
fn a_yieldable_candidate_says_so_on_its_button() {
    let gpu = Resource::Gpu(Gpu::new("Thalys".to_string(), 0, "A100".to_string()));
    let slot = crate::testing::reserved_slot_of_new_one_time_reservation(
        crate::domain::common::EmailAddress::new("someone@example.com".to_string()).unwrap(),
        TimePeriod::new(now(), now() + Duration::hours(5)).unwrap(),
        vec![gpu.clone()],
        None,
    )
    .unwrap()
    .with_sharing(crate::domain::aggregates::reservation::value_objects::Sharing::Yieldable);
    let one = crate::domain::aggregates::reservation::value_objects::GpuRequirement::new(
        None,
        crate::domain::aggregates::reservation::value_objects::GpuAmount::Count(
            std::num::NonZeroU32::new(2).unwrap(),
        ),
        false,
    );
    let candidates = find_candidates(
        &one,
        Duration::hours(1),
        &TimePeriod::new(now(), now() + Duration::minutes(1)).unwrap(),
        &config().catalog().unwrap(),
        &[slot],
    );

    let text = json(&build(
        &FindForm::default(),
        &Found::Candidates(candidates),
        &config(),
        now(),
    ));

    assert!(text.contains("譲ってもらう"), "{text}");
}

#[test]
fn length_choices_come_from_the_suggested_steps() {
    let form = FindForm::with_length_steps(&[
        Duration::minutes(30),
        Duration::hours(3),
        Duration::days(2),
    ]);

    let text = json(&build(
        &form,
        &Found::Candidates(Vec::new()),
        &config(),
        now(),
    ));

    assert_eq!(form.length_minutes, Some(180), "真ん中を選んでおく");
    assert!(
        text.contains("\"30分\"") && text.contains("\"3時間\"") && text.contains("\"2日\""),
        "{text}"
    );
    assert!(!text.contains("\"5日\""), "既定の選択肢は出さない: {text}");
}

#[test]
fn a_length_outside_the_steps_shows_as_another_length() {
    let form = FindForm {
        length_minutes: Some(300),
        ..FindForm::default()
    };

    let text = json(&build(
        &form,
        &Found::Candidates(Vec::new()),
        &config(),
        now(),
    ));

    assert!(text.contains(ACTION_FIND_LENGTH_OTHER), "{text}");
}
