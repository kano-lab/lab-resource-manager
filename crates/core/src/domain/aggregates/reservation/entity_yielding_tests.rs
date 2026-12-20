use super::*;
use crate::domain::aggregates::reservation::recurring::RecurringSchedule;
use crate::domain::aggregates::reservation::value_objects::{
    Gpu, RecurrenceRule, ReservationId, Resource, Sharing,
};
use crate::domain::common::EmailAddress;
use chrono::{DateTime, TimeZone, Utc};
use std::collections::BTreeMap;

fn at(hour: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 8, 3, hour, 0, 0).unwrap()
}

fn period(from: u32, to: u32) -> TimePeriod {
    TimePeriod::new(at(from), at(to)).unwrap()
}

fn gpu() -> Resource {
    Resource::Gpu(Gpu::new("Thalys".to_string(), 0, "A100".to_string()))
}

fn holder() -> EmailAddress {
    EmailAddress::new("holder@example.com".to_string()).unwrap()
}

/// 10時から18時の、譲ってよい単発予約
fn yieldable() -> Reservation {
    Reservation::one_time(holder(), period(10, 18), vec![gpu()], None)
        .unwrap()
        .with_sharing(Sharing::Yieldable)
}

fn slot_period(reservation: &Reservation, key: &OccurrenceKey) -> Option<TimePeriod> {
    reservation.slot(key).map(|slot| slot.time_period().clone())
}

#[test]
fn the_part_before_the_overlap_is_kept() {
    let mut reservation = yieldable();

    let yielded = reservation
        .yield_slot(&OccurrenceKey::Only, &period(14, 20))
        .unwrap();

    assert_eq!(yielded.original(), &period(10, 18));
    assert_eq!(yielded.remaining(), Some(&period(10, 14)));
    assert_eq!(
        slot_period(&reservation, &OccurrenceKey::Only),
        Some(period(10, 14))
    );
}

#[test]
fn the_part_after_is_kept_when_nothing_comes_before() {
    let mut reservation = yieldable();

    reservation
        .yield_slot(&OccurrenceKey::Only, &period(9, 12))
        .unwrap();

    assert_eq!(
        slot_period(&reservation, &OccurrenceKey::Only),
        Some(period(12, 18))
    );
}

#[test]
fn an_overlap_in_the_middle_keeps_only_the_part_before() {
    let mut reservation = yieldable();

    reservation
        .yield_slot(&OccurrenceKey::Only, &period(12, 14))
        .unwrap();

    assert_eq!(
        slot_period(&reservation, &OccurrenceKey::Only),
        Some(period(10, 12))
    );
}

#[test]
fn yielding_everything_cancels_a_one_time_reservation() {
    let mut reservation = yieldable();

    let yielded = reservation
        .yield_slot(&OccurrenceKey::Only, &period(9, 19))
        .unwrap();

    assert_eq!(yielded.remaining(), None);
    assert_eq!(reservation.status(), ReservationStatus::Cancelled);
}

#[test]
fn only_a_yieldable_reservation_gives_way() {
    for sharing in [Sharing::Exclusive, Sharing::Shared] {
        let mut reservation = yieldable().with_sharing(sharing);

        assert!(matches!(
            reservation.yield_slot(&OccurrenceKey::Only, &period(14, 20)),
            Err(ReservationError::NotYieldable)
        ));
        assert_eq!(
            slot_period(&reservation, &OccurrenceKey::Only),
            Some(period(10, 18))
        );
    }
}

#[test]
fn a_recurring_reservation_gives_way_only_in_that_slot() {
    let first = period(10, 18);
    let mut reservation = Reservation::reconstruct(
        ReservationId::from_string("series".to_string()),
        holder(),
        vec![gpu()],
        None,
        Schedule::Recurring(RecurringSchedule::new(
            first,
            RecurrenceRule::parse(vec!["RRULE:FREQ=DAILY".to_string()]).unwrap(),
            "UTC".parse().unwrap(),
            BTreeMap::new(),
        )),
        None,
    )
    .unwrap()
    .with_sharing(Sharing::Yieldable);
    let today = OccurrenceKey::At(at(10));
    let tomorrow = OccurrenceKey::At(at(10) + chrono::Duration::days(1));

    reservation.yield_slot(&today, &period(14, 20)).unwrap();

    assert_eq!(slot_period(&reservation, &today), Some(period(10, 14)));
    assert_eq!(
        slot_period(&reservation, &tomorrow).map(|p| p.end() - p.start()),
        Some(chrono::Duration::hours(8))
    );
    assert_eq!(reservation.status(), ReservationStatus::Active);
}
