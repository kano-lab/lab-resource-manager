use super::*;
use crate::domain::aggregates::reservation::value_objects::NvlinkGroup;

fn gpu(server: &str, device_number: u32) -> Resource {
    Resource::Gpu(Gpu::new(
        server.to_string(),
        device_number,
        "A100".to_string(),
    ))
}

fn memory(gb: u32) -> GpuMemory {
    GpuMemory::from_gb(gb).unwrap()
}

fn count(n: u32) -> GpuAmount {
    GpuAmount::Count(NonZeroU32::new(n).unwrap())
}

/// Thalys: 0〜3（80GB、0-1 と 2-3 が NVLink）、Freccia: 0〜1（48GB、NVLink なし）
fn catalog() -> ResourceCatalog {
    let resources = (0..4)
        .map(|d| gpu("Thalys", d))
        .chain((0..2).map(|d| gpu("Freccia", d)))
        .chain([Resource::Room {
            name: "会議室A".to_string(),
        }]);
    let with_memory = (0..4)
        .map(|d| ("Thalys", d, 80))
        .chain((0..2).map(|d| ("Freccia", d, 48)))
        .try_fold(
            ResourceCatalog::new(resources),
            |catalog, (server, d, gb)| catalog.with_gpu_memory(server, d, memory(gb)),
        )
        .unwrap();
    with_memory
        .with_nvlink_group(NvlinkGroup::new("Thalys", [0, 1]).unwrap())
        .unwrap()
        .with_nvlink_group(NvlinkGroup::new("Thalys", [2, 3]).unwrap())
        .unwrap()
}

#[test]
fn a_count_is_met_by_that_many_gpus_on_one_server() {
    let requirement = GpuRequirement::new(None, count(2), false);
    let catalog = catalog();

    assert!(requirement.is_met_by(&[gpu("Thalys", 0), gpu("Thalys", 2)], &catalog));
    assert!(!requirement.is_met_by(&[gpu("Thalys", 0)], &catalog));
    assert!(!requirement.is_met_by(&[gpu("Thalys", 0), gpu("Freccia", 0)], &catalog));
}

#[test]
fn a_named_server_must_be_the_one_used() {
    let requirement = GpuRequirement::new(Some("Freccia".to_string()), count(1), false);

    assert!(requirement.is_met_by(&[gpu("Freccia", 1)], &catalog()));
    assert!(!requirement.is_met_by(&[gpu("Thalys", 1)], &catalog()));
}

#[test]
fn total_memory_counts_only_gpus_with_known_memory() {
    let requirement = GpuRequirement::new(None, GpuAmount::TotalMemory(memory(160)), false);
    let catalog = catalog();

    assert!(requirement.is_met_by(&[gpu("Thalys", 0), gpu("Thalys", 3)], &catalog));
    assert!(!requirement.is_met_by(&[gpu("Freccia", 0), gpu("Freccia", 1)], &catalog));

    let without_memory = ResourceCatalog::new([gpu("Thalys", 0), gpu("Thalys", 1)]);
    assert!(!requirement.is_met_by(&[gpu("Thalys", 0), gpu("Thalys", 1)], &without_memory));
}

#[test]
fn nvlink_requires_every_gpu_in_one_group() {
    let requirement = GpuRequirement::new(None, count(2), true);
    let catalog = catalog();

    assert!(requirement.is_met_by(&[gpu("Thalys", 2), gpu("Thalys", 3)], &catalog));
    assert!(!requirement.is_met_by(&[gpu("Thalys", 1), gpu("Thalys", 2)], &catalog));
    assert!(!requirement.is_met_by(&[gpu("Freccia", 0), gpu("Freccia", 1)], &catalog));
}

#[test]
fn rooms_and_nothing_never_meet_a_gpu_requirement() {
    let requirement = GpuRequirement::new(None, count(1), false);
    let room = Resource::Room {
        name: "会議室A".to_string(),
    };

    assert!(!requirement.is_met_by(&[room], &catalog()));
    assert!(!requirement.is_met_by(&[], &catalog()));
}

#[test]
fn it_reads_as_what_was_asked_for() {
    let by_count = GpuRequirement::new(Some("Thalys".to_string()), count(2), true);
    let by_memory = GpuRequirement::new(None, GpuAmount::TotalMemory(memory(160)), false);

    assert_eq!(by_count.to_string(), "GPU 2台（Thalys）、NVLink 必須");
    assert_eq!(by_memory.to_string(), "GPUメモリ合計 160GB");
}

#[test]
fn nvlink_is_preferred_unless_required() {
    let preferred = GpuRequirement::new(None, count(2), false);
    let required = GpuRequirement::new(None, count(2), true);

    assert_eq!(preferred.nvlink(), NvlinkPreference::Prefer);
    assert!(!preferred.needs_nvlink());
    assert_eq!(required.nvlink(), NvlinkPreference::Require);
    assert_eq!(preferred.with_nvlink(NvlinkPreference::Require), required);
    assert!(
        GpuRequirement::new(None, count(2), false)
            .is_met_by(&[gpu("Thalys", 1), gpu("Thalys", 2)], &catalog()),
        "考慮するだけなら、つながっていない組でも条件を満たす"
    );
}
