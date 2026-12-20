use super::candidate_devices::device_numbers;
use super::*;
use crate::domain::aggregates::reservation::value_objects::{GpuAmount, GpuMemory, NvlinkGroup};
use crate::domain::common::EmailAddress;
use chrono::TimeZone;
use std::num::NonZeroU32;

fn at(hour: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 8, 1, hour, 0, 0).unwrap()
}

fn hours(n: i64) -> Duration {
    Duration::hours(n)
}

/// 9時から21時のあいだに始める
fn starts() -> TimePeriod {
    TimePeriod::new(at(9), at(21)).unwrap()
}

fn gpu(server: &str, device_number: u32) -> Resource {
    Resource::Gpu(Gpu::new(
        server.to_string(),
        device_number,
        "A100".to_string(),
    ))
}

fn count(n: u32) -> GpuAmount {
    GpuAmount::Count(NonZeroU32::new(n).unwrap())
}

fn memory(gb: u32) -> GpuMemory {
    GpuMemory::from_gb(gb).unwrap()
}

/// Thalys: 0〜3（80GB、0-1 と 2-3 が NVLink）、Freccia: 0〜1（48GB）
fn catalog() -> ResourceCatalog {
    let resources = (0..4)
        .map(|d| gpu("Thalys", d))
        .chain((0..2).map(|d| gpu("Freccia", d)));
    (0..4)
        .map(|d| ("Thalys", d, 80))
        .chain((0..2).map(|d| ("Freccia", d, 48)))
        .try_fold(ResourceCatalog::new(resources), |catalog, (s, d, gb)| {
            catalog.with_gpu_memory(s, d, memory(gb))
        })
        .and_then(|c| c.with_nvlink_group(NvlinkGroup::new("Thalys", [0, 1]).unwrap()))
        .and_then(|c| c.with_nvlink_group(NvlinkGroup::new("Thalys", [2, 3]).unwrap()))
        .unwrap()
}

fn slot(resources: Vec<Resource>, from: u32, to: u32) -> ReservedSlotView {
    crate::testing::reserved_slot_of_new_one_time_reservation(
        EmailAddress::new("someone@example.com".to_string()).unwrap(),
        TimePeriod::new(at(from), at(to)).unwrap(),
        resources,
        None,
    )
    .unwrap()
}

fn search(
    requirement: &GpuRequirement,
    length: Duration,
    slots: &[ReservedSlotView],
) -> Vec<Candidate> {
    find_candidates(requirement, length, &starts(), &catalog(), slots)
}

fn summary(candidates: &[Candidate]) -> Vec<(String, Vec<u32>, u32)> {
    use chrono::Timelike;
    candidates
        .iter()
        .map(|c| {
            (
                c.server().to_string(),
                device_numbers(c.resources()),
                c.period().start().hour(),
            )
        })
        .collect()
}

#[test]
fn with_nothing_reserved_every_server_can_start_right_away() {
    let candidates = search(&GpuRequirement::new(None, count(2), false), hours(3), &[]);

    assert_eq!(
        summary(&candidates),
        vec![
            ("Thalys".to_string(), vec![0, 1], 9),
            ("Freccia".to_string(), vec![0, 1], 9),
        ]
    );
    assert_eq!(candidates[0].period().end(), at(12));
}

#[test]
fn a_server_waits_until_enough_devices_are_free_for_the_whole_length() {
    // Thalys は 0〜2 が 13時まで埋まっていて、空いているのは 3 だけ
    let slots = [slot(
        vec![gpu("Thalys", 0), gpu("Thalys", 1), gpu("Thalys", 2)],
        8,
        13,
    )];
    let requirement = GpuRequirement::new(Some("Thalys".to_string()), count(2), false);

    assert_eq!(
        summary(&search(&requirement, hours(3), &slots)),
        vec![("Thalys".to_string(), vec![0, 1], 13)]
    );
}

#[test]
fn a_slot_starting_later_blocks_a_start_that_would_run_into_it() {
    // Freccia の 0 は 10時から埋まる。9時から2時間だと重なるので 1 だけでは2台に足りない
    let slots = [slot(vec![gpu("Freccia", 0)], 10, 12)];
    let requirement = GpuRequirement::new(Some("Freccia".to_string()), count(2), false);

    assert_eq!(
        summary(&search(&requirement, hours(2), &slots)),
        vec![("Freccia".to_string(), vec![0, 1], 12)]
    );
}

#[test]
fn nvlink_keeps_the_choice_inside_one_group() {
    // 1 が埋まっていると、0-1 の組は使えず 2-3 を選ぶ
    let slots = [slot(vec![gpu("Thalys", 1)], 8, 20)];
    let requirement = GpuRequirement::new(None, count(2), true);

    assert_eq!(
        summary(&search(&requirement, hours(3), &slots)),
        vec![("Thalys".to_string(), vec![2, 3], 9)]
    );
}

#[test]
fn total_memory_takes_the_fewest_devices() {
    let requirement = GpuRequirement::new(None, GpuAmount::TotalMemory(memory(150)), false);

    assert_eq!(
        summary(&search(&requirement, hours(1), &[])),
        vec![("Thalys".to_string(), vec![0, 1], 9)],
        "Freccia は 48GB×2 で届かない"
    );
}

#[test]
fn nothing_is_proposed_when_the_requirement_cannot_be_met_in_time() {
    let everything_busy = [slot((0..4).map(|d| gpu("Thalys", d)).collect(), 8, 23)];
    let requirement = GpuRequirement::new(Some("Thalys".to_string()), count(1), false);

    assert!(search(&requirement, hours(1), &everything_busy).is_empty());
    assert!(search(&GpuRequirement::new(None, count(5), false), hours(1), &[]).is_empty());
    assert!(search(&requirement, Duration::zero(), &[]).is_empty());
}

#[test]
fn a_yieldable_reservation_is_used_only_when_nothing_else_fits() {
    use crate::domain::aggregates::reservation::value_objects::Sharing;

    // Freccia の 0 は譲ってよい予約、1 は使わせない予約で、どちらも 9〜20時
    let slots = [
        slot(vec![gpu("Freccia", 0)], 9, 20).with_sharing(Sharing::Yieldable),
        slot(vec![gpu("Freccia", 1)], 9, 20),
    ];
    let one = GpuRequirement::new(Some("Freccia".to_string()), count(1), false);

    let candidates = search(&one, hours(2), &slots);

    assert_eq!(
        summary(&candidates),
        vec![("Freccia".to_string(), vec![0], 9)]
    );
    assert!(candidates[0].takes_yieldable());
}

#[test]
fn at_the_same_start_a_free_device_is_preferred_over_taking_time() {
    use crate::domain::aggregates::reservation::value_objects::Sharing;

    let slots = [slot(vec![gpu("Freccia", 0)], 9, 20).with_sharing(Sharing::Yieldable)];
    let one = GpuRequirement::new(Some("Freccia".to_string()), count(1), false);

    let candidates = search(&one, hours(2), &slots);

    assert_eq!(
        summary(&candidates),
        vec![("Freccia".to_string(), vec![1], 9)]
    );
    assert!(!candidates[0].takes_yieldable());
}

#[test]
fn chosen_devices_are_the_only_ones_considered() {
    // 0 と 1 を選んだ。1 は 12時まで埋まっている（2 と 3 は空いているが選んでいない）
    let slots = [slot(vec![gpu("Thalys", 1)], 8, 12)];
    let chosen = [gpu("Thalys", 0), gpu("Thalys", 1)];
    let both = GpuRequirement::new(Some("Thalys".to_string()), count(2), false);

    let candidates = find_candidates_among(&both, hours(2), &starts(), &catalog(), &slots, &chosen);

    assert_eq!(
        summary(&candidates),
        vec![("Thalys".to_string(), vec![0, 1], 12)]
    );
}

#[test]
fn rooms_are_offered_at_their_earliest_free_start() {
    let room = |name: &str| Resource::Room {
        name: name.to_string(),
    };
    let catalog = ResourceCatalog::new([gpu("Thalys", 0), room("会議室A"), room("会議室B")]);
    let slots = [slot(vec![room("会議室A")], 8, 11)];

    let candidates = find_room_candidates(hours(1), &starts(), &catalog, &slots);

    assert_eq!(
        summary_rooms(&candidates),
        vec![("会議室B".to_string(), 9), ("会議室A".to_string(), 11)]
    );
}

fn summary_rooms(candidates: &[Candidate]) -> Vec<(String, u32)> {
    use chrono::Timelike;
    candidates
        .iter()
        .map(|c| (c.server().to_string(), c.period().start().hour()))
        .collect()
}

fn slot_held_by(holder: &str, resources: Vec<Resource>, from: u32, to: u32) -> ReservedSlotView {
    crate::testing::reserved_slot_of_new_one_time_reservation(
        EmailAddress::new(holder.to_string()).unwrap(),
        TimePeriod::new(at(from), at(to)).unwrap(),
        resources,
        None,
    )
    .unwrap()
}

#[test]
fn nvlink_connected_devices_are_chosen_first_by_default() {
    // この catalog の NVLink の組は 0-1 と 2-3。0 と 3 が埋まっていると、どちらの組も欠ける
    let slots = [slot(vec![gpu("Thalys", 0), gpu("Thalys", 3)], 8, 20)];
    let two = GpuRequirement::new(Some("Thalys".to_string()), count(2), false);

    let candidates = search(&two, hours(2), &slots);

    // つながった組が無いので、番号の小さい組を選ぶ
    assert_eq!(
        summary(&candidates),
        vec![("Thalys".to_string(), vec![1, 2], 9)]
    );
    assert!(!candidates[0].is_nvlink_connected());

    let free_pair = search(&two, hours(2), &[slot(vec![gpu("Thalys", 0)], 8, 20)]);
    // 2-3 がつながって空いているので、番号の小さい 1, 2 より先に選ぶ
    assert_eq!(
        summary(&free_pair),
        vec![("Thalys".to_string(), vec![2, 3], 9)]
    );
    assert!(free_pair[0].is_nvlink_connected());
}

#[test]
fn required_nvlink_waits_for_a_connected_pair() {
    let slots = [slot(vec![gpu("Thalys", 0), gpu("Thalys", 3)], 8, 12)];
    let two = GpuRequirement::new(Some("Thalys".to_string()), count(2), true);

    assert_eq!(
        summary(&search(&two, hours(2), &slots)),
        vec![("Thalys".to_string(), vec![0, 1], 12)]
    );
}

#[test]
fn a_candidate_says_who_yields_which_time() {
    use crate::domain::aggregates::reservation::value_objects::Sharing;

    // Freccia の 0 は田中さん（9〜12時）、1 は佐藤さん（10〜11時）の譲渡可の予約
    let slots = [
        slot_held_by("tanaka@example.com", vec![gpu("Freccia", 0)], 9, 12)
            .with_sharing(Sharing::Yieldable),
        slot_held_by("sato@example.com", vec![gpu("Freccia", 1)], 10, 11)
            .with_sharing(Sharing::Yieldable),
    ];
    let two = GpuRequirement::new(Some("Freccia".to_string()), count(2), false);

    let candidates = search(&two, hours(4), &slots);

    let yields = candidates[0].yields();
    assert_eq!(yields.len(), 2);
    assert_eq!(yields[0].holder_email().as_str(), "tanaka@example.com");
    assert_eq!(yields[0].resources(), &[gpu("Freccia", 0)]);
    assert_eq!(
        yields[0].overlap(),
        &TimePeriod::new(at(9), at(12)).unwrap()
    );
    assert_eq!(yields[1].holder_email().as_str(), "sato@example.com");
    assert_eq!(
        yields[1].overlap(),
        &TimePeriod::new(at(10), at(11)).unwrap()
    );
}

#[test]
fn avoiding_yieldable_reservations_waits_until_they_end() {
    use crate::domain::aggregates::reservation::value_objects::Sharing;

    let slots = [
        slot(vec![gpu("Freccia", 0)], 9, 20).with_sharing(Sharing::Yieldable),
        slot(vec![gpu("Freccia", 1)], 9, 14),
    ];
    let one = GpuRequirement::new(Some("Freccia".to_string()), count(1), false);
    let avoid = SearchOptions {
        avoid_yieldable: true,
        ..SearchOptions::default()
    };

    let taking = search(&one, hours(2), &slots);
    let avoiding = find_candidates_with(&one, hours(2), &starts(), &catalog(), &slots, &avoid);

    assert!(taking[0].takes_yieldable());
    assert_eq!(
        summary(&avoiding),
        vec![("Freccia".to_string(), vec![1], 14)]
    );
    assert!(!avoiding[0].takes_yieldable());
}

#[test]
fn rooms_too_small_for_the_people_are_left_out() {
    let room = |name: &str| Resource::Room {
        name: name.to_string(),
    };
    let catalog = ResourceCatalog::new([room("小部屋"), room("会議室"), room("広間")])
        .with_room_capacity("小部屋", std::num::NonZeroU32::new(2).unwrap())
        .unwrap()
        .with_room_capacity("会議室", std::num::NonZeroU32::new(6).unwrap())
        .unwrap();
    let four = SearchOptions {
        people: Some(4),
        ..SearchOptions::default()
    };

    let candidates = find_room_candidates_with(hours(1), &starts(), &catalog, &[], &four);

    assert_eq!(
        summary_rooms(&candidates),
        vec![("会議室".to_string(), 9), ("広間".to_string(), 9)],
        "定員の分からない広間は残す"
    );
}
