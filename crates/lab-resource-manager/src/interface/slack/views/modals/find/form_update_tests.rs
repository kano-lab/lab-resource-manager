use super::*;

fn press(value: &str) -> Changed<'_> {
    Changed {
        value: Some(value),
        ..Changed::default()
    }
}

fn pick(value: &str) -> Changed<'_> {
    Changed {
        selected: Some(value),
        ..Changed::default()
    }
}

#[test]
fn button_rows_are_read_from_the_button_value() {
    let form = apply(FindForm::default(), "find_kind_1", &press("room"));
    assert_eq!(form.kind, Kind::Room);
    let form = apply(form, "find_room_1", &press("モニター部屋"));
    assert_eq!(form.room.as_deref(), Some("モニター部屋"));
    let form = apply(form, "find_room_0", &press(""));
    assert_eq!(form.room, None);
    let form = apply(form, "find_when_3", &press("in180"));
    assert_eq!(form.when, When::In(180));
    let form = apply(form, "find_nvlink_1", &press("require"));
    assert!(form.nvlink_required);
    let form = apply(form, "find_yield_1", &press("avoid"));
    assert!(form.avoid_yieldable);
}

#[test]
fn lengths_come_from_buttons_the_other_menu_or_an_end_time() {
    let form = apply(FindForm::default(), "find_len_2", &press("1440"));
    assert_eq!(form.length_minutes, Some(1440));
    let form = apply(form, ACTION_FIND_LENGTH_OTHER, &pick("180"));
    assert_eq!(form.length_minutes, Some(180));
    let form = apply(form, "find_len_until", &press(LENGTH_UNTIL));
    assert_eq!(form.length_minutes, None);
}

#[test]
fn counts_and_people_are_typed_numbers() {
    let three = apply(FindForm::default(), ACTION_FIND_COUNT, &press(" 3 "));
    assert_eq!(three.amount, Amount::Gpus(3));
    let memory = apply(three, ACTION_FIND_MEMORY, &pick("160"));
    assert_eq!(memory.amount, Amount::MemoryGb(160));
    let people = apply(memory, ACTION_FIND_PEOPLE, &press("4"));
    assert_eq!(people.people, Some(4));
    assert_eq!(
        apply(people.clone(), ACTION_FIND_COUNT, &press("0")),
        people
    );
    assert_eq!(
        apply(people.clone(), ACTION_FIND_COUNT, &press("たくさん")),
        people
    );
}

#[test]
fn changing_the_server_forgets_chosen_devices() {
    let chosen = FindForm {
        server: Some("Thalys".to_string()),
        devices: vec![0, 1],
        ..FindForm::default()
    };

    let any = apply(chosen, "find_server_0", &press(""));

    assert_eq!(any.server, None);
    assert!(any.devices.is_empty());
}

#[test]
fn the_details_toggle_and_device_checkboxes() {
    let open = apply(
        FindForm::default(),
        ACTION_FIND_DETAILS,
        &Changed::default(),
    );
    assert!(open.details_open);
    let devices = Changed {
        selected_many: vec!["2", "3"],
        ..Changed::default()
    };
    assert_eq!(
        apply(open, ACTION_FIND_DEVICES, &devices).devices,
        vec![2, 3]
    );
}
