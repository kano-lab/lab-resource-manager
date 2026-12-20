//! 予約に添えた取り決め（条件、他の人の利用）を、カレンダーに書いて読み戻すことのテスト

use super::repository_tests::{
    StubIdentityLinkRepository, gpu_usage, repository_with, repository_with_identities,
    reservation_event,
};
use crate::domain::aggregates::reservation::ReservationId;
use crate::domain::aggregates::reservation::value_objects::{GpuAmount, GpuRequirement};
use crate::domain::ports::repositories::ReservationRepository;
use chrono::{Duration, Utc};
use std::num::NonZeroU32;

fn one_nvlinked_gpu_on_thalys() -> GpuRequirement {
    GpuRequirement::new(
        Some("Thalys".to_string()),
        GpuAmount::Count(NonZeroU32::new(1).unwrap()),
        true,
    )
}

#[tokio::test]
async fn a_requirement_is_written_and_read_back() {
    let (repository, gateway) = repository_with_identities(StubIdentityLinkRepository::default());
    let mut reservation =
        gpu_usage("holder@example.com", 0).with_requirement(Some(one_nvlinked_gpu_on_thalys()));

    repository.save(&mut reservation).await.unwrap();
    let found = repository.find(reservation.id()).await.unwrap().unwrap();

    assert_eq!(found.requirement(), Some(&one_nvlinked_gpu_on_thalys()));
    let description = gateway.inserted().last().unwrap().1.description.clone();
    assert!(
        description.is_some_and(|d| d.contains("条件: gpus=1; server=Thalys; nvlink")),
        "条件はカレンダーで読める形で書く"
    );
}

#[tokio::test]
async fn a_reservation_without_a_requirement_writes_no_line() {
    let (repository, gateway) = repository_with_identities(StubIdentityLinkRepository::default());
    let mut reservation = gpu_usage("holder@example.com", 0);

    repository.save(&mut reservation).await.unwrap();

    let description = gateway
        .inserted()
        .last()
        .unwrap()
        .1
        .description
        .clone()
        .unwrap();
    assert!(!description.contains("条件:"), "{description}");
}

fn event_with_description(description: &str) -> google_calendar3::api::Event {
    let now = Utc::now();
    let mut event = reservation_event(
        "requirementevent1",
        "0",
        "holder@example.com",
        now,
        now + Duration::hours(1),
    );
    event.description = Some(description.to_string());
    event
}

async fn requirement_read_from(description: &str) -> Option<GpuRequirement> {
    let (repository, _gateway) = repository_with(vec![event_with_description(description)]);
    let found = repository
        .find(&ReservationId::from_string("requirementevent1".to_string()))
        .await
        .unwrap()
        .expect("条件が読めなくても予約は読める");
    found.requirement().cloned()
}

#[tokio::test]
async fn an_unreadable_requirement_leaves_the_reservation_without_one() {
    let description = "[lab-resource-manager:managed-section:begin]\n予約者: holder@example.com\n条件: gpus=many\n[lab-resource-manager:managed-section:end]";

    assert_eq!(requirement_read_from(description).await, None);
}

#[tokio::test]
async fn a_requirement_like_line_in_the_notes_is_not_read() {
    let description = "[lab-resource-manager:managed-section:begin]\n予約者: holder@example.com\n[lab-resource-manager:managed-section:end]\n\n条件: gpus=2";

    assert_eq!(requirement_read_from(description).await, None);
}

#[tokio::test]
async fn sharing_is_written_and_read_back() {
    use crate::domain::aggregates::reservation::value_objects::Sharing;

    let (repository, gateway) = repository_with_identities(StubIdentityLinkRepository::default());
    let mut reservation = gpu_usage("holder@example.com", 0).with_sharing(Sharing::Yieldable);

    repository.save(&mut reservation).await.unwrap();
    let found = repository.find(reservation.id()).await.unwrap().unwrap();

    assert_eq!(found.sharing(), Sharing::Yieldable);
    let description = gateway
        .inserted()
        .last()
        .unwrap()
        .1
        .description
        .clone()
        .unwrap();
    assert!(
        description.contains("他の人の利用: 譲ってよい"),
        "{description}"
    );
}

#[tokio::test]
async fn without_a_sharing_line_others_may_not_use_it() {
    use crate::domain::aggregates::reservation::value_objects::Sharing;

    let description = "[lab-resource-manager:managed-section:begin]\n予約者: holder@example.com\n他の人の利用: どうぞ\n[lab-resource-manager:managed-section:end]";
    let (repository, _gateway) = repository_with(vec![event_with_description(description)]);

    let found = repository
        .find(&ReservationId::from_string("requirementevent1".to_string()))
        .await
        .unwrap()
        .unwrap();

    assert_eq!(found.sharing(), Sharing::Exclusive);
}
