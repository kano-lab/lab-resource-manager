use super::*;
use crate::domain::aggregates::reservation::value_objects::{Gpu, GpuMemory, NvlinkGroup};

fn gpu(server: &str, device_number: u32, model: &str) -> Resource {
    Resource::Gpu(Gpu::new(
        server.to_string(),
        device_number,
        model.to_string(),
    ))
}

fn room(name: &str) -> Resource {
    Resource::Room {
        name: name.to_string(),
    }
}

fn catalog() -> ResourceCatalog {
    ResourceCatalog::new([
        gpu("Thalys", 0, "A100"),
        gpu("Thalys", 1, "A100"),
        gpu("Freccia", 0, "RTX6000"),
        room("会議室A"),
    ])
}

#[test]
fn a_whole_server_is_every_gpu_on_it() {
    assert_eq!(
        catalog().select(&ResourceSelection::gpus("Thalys", vec![])),
        Ok(vec![gpu("Thalys", 0, "A100"), gpu("Thalys", 1, "A100")])
    );
}

#[test]
fn devices_come_back_in_the_order_they_were_asked_for_with_their_model() {
    assert_eq!(
        catalog().select(&ResourceSelection::gpus("Thalys", vec![1, 0])),
        Ok(vec![gpu("Thalys", 1, "A100"), gpu("Thalys", 0, "A100")])
    );
}

#[test]
fn something_not_in_the_catalog_is_refused() {
    let catalog = catalog();

    assert_eq!(
        catalog.select(&ResourceSelection::gpus("Lyria", vec![])),
        Err(ResourceSelectionError::UnknownServer("Lyria".to_string()))
    );
    assert_eq!(
        catalog.select(&ResourceSelection::gpus("Thalys", vec![0, 7])),
        Err(ResourceSelectionError::UnknownDevice {
            server: "Thalys".to_string(),
            device_number: 7,
        })
    );
    assert_eq!(
        catalog.select(&ResourceSelection::room("会議室B")),
        Err(ResourceSelectionError::UnknownRoom("会議室B".to_string()))
    );
}

#[test]
fn a_room_name_does_not_select_a_server_of_that_name() {
    let catalog = ResourceCatalog::new([gpu("Thalys", 0, "A100")]);

    assert_eq!(
        catalog.select(&ResourceSelection::room("Thalys")),
        Err(ResourceSelectionError::UnknownRoom("Thalys".to_string()))
    );
}

#[test]
fn devices_asked_for_by_number_must_name_at_least_one() {
    let selection = ResourceSelection::Devices {
        server: "Thalys".to_string(),
        device_numbers: vec![],
    };

    assert_eq!(
        catalog().select(&selection),
        Err(ResourceSelectionError::NoDeviceSelected(
            "Thalys".to_string()
        ))
    );
}

#[test]
fn several_selections_come_back_in_catalog_order_without_duplicates() {
    let selected = catalog().select_any(&[
        ResourceSelection::room("会議室A"),
        ResourceSelection::gpus("Thalys", vec![1]),
        ResourceSelection::gpus("Thalys", vec![]),
    ]);

    assert_eq!(
        selected,
        Ok(vec![
            gpu("Thalys", 0, "A100"),
            gpu("Thalys", 1, "A100"),
            room("会議室A"),
        ])
    );
}

fn memory(gb: u32) -> GpuMemory {
    GpuMemory::from_gb(gb).unwrap()
}

fn thalys_gpu(device_number: u32) -> Gpu {
    Gpu::new("Thalys".to_string(), device_number, "A100".to_string())
}

#[test]
fn memory_is_known_only_for_gpus_it_was_given_for() {
    let catalog = catalog().with_gpu_memory("Thalys", 0, memory(80)).unwrap();

    assert_eq!(catalog.gpu_memory(&thalys_gpu(0)), Some(memory(80)));
    assert_eq!(catalog.gpu_memory(&thalys_gpu(1)), None);
}

#[test]
fn memory_and_nvlink_must_name_gpus_in_the_catalog() {
    assert_eq!(
        catalog().with_gpu_memory("Thalys", 7, memory(80)),
        Err(ResourceSelectionError::UnknownDevice {
            server: "Thalys".to_string(),
            device_number: 7,
        })
    );
    assert_eq!(
        catalog().with_nvlink_group(NvlinkGroup::new("Lyria", [0, 1]).unwrap()),
        Err(ResourceSelectionError::UnknownServer("Lyria".to_string()))
    );
}

#[test]
fn gpus_are_nvlink_connected_only_inside_one_group() {
    let catalog = ResourceCatalog::new((0..4).map(|device| Resource::Gpu(thalys_gpu(device))))
        .with_nvlink_group(NvlinkGroup::new("Thalys", [0, 1]).unwrap())
        .unwrap()
        .with_nvlink_group(NvlinkGroup::new("Thalys", [2, 3]).unwrap())
        .unwrap();

    assert!(catalog.are_nvlink_connected("Thalys", &[1, 0]));
    assert!(catalog.are_nvlink_connected("Thalys", &[2, 3]));
    assert!(!catalog.are_nvlink_connected("Thalys", &[1, 2]));
    assert!(catalog.are_nvlink_connected("Thalys", &[2]));
}

#[test]
fn a_room_capacity_is_known_only_for_rooms_in_the_catalog() {
    let five = std::num::NonZeroU32::new(5).unwrap();
    let with_capacity = catalog().with_room_capacity("会議室A", five).unwrap();

    assert_eq!(with_capacity.room_capacity("会議室A"), Some(five));
    assert_eq!(with_capacity.room_capacity("会議室B"), None);
    assert_eq!(
        catalog().with_room_capacity("会議室B", five),
        Err(ResourceSelectionError::UnknownRoom("会議室B".to_string()))
    );
}
