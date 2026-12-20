use super::*;

fn now() -> DateTime<Utc> {
    local(
        NaiveDate::from_ymd_opt(2026, 8, 3).unwrap(),
        NaiveTime::from_hms_opt(10, 0, 0).unwrap(),
    )
    .unwrap()
}

fn starts_of(query: &FindQuery) -> &TimePeriod {
    match query {
        FindQuery::Gpus { starts, .. } | FindQuery::Rooms { starts, .. } => starts,
    }
}

#[test]
fn the_default_looks_for_one_gpu_for_two_hours_from_now() {
    let query = FindForm::default().query(now()).unwrap();

    let FindQuery::Gpus {
        requirement,
        among,
        length,
        starts,
    } = query
    else {
        panic!("GPU を探す");
    };
    assert_eq!(
        requirement.amount(),
        GpuAmount::Count(NonZeroU32::new(1).unwrap())
    );
    assert_eq!(among, None);
    assert_eq!(length, Duration::hours(2));
    assert_eq!(starts.start(), now());
    assert_eq!(starts.end(), now() + Duration::days(SEARCH_HORIZON_DAYS));
}

#[test]
fn tomorrow_means_starting_during_tomorrow() {
    let form = FindForm {
        when: When::Tomorrow,
        ..FindForm::default()
    };

    let query = form.query(now()).unwrap();

    let starts = starts_of(&query);
    assert_eq!(starts.start(), local_midnight_after(now(), 1).unwrap());
    assert_eq!(starts.end() - starts.start(), Duration::days(1));
}

#[test]
fn an_end_time_fixes_the_start_and_the_length() {
    let form = FindForm {
        when: When::In(60),
        length_minutes: None,
        until_day: NaiveDate::from_ymd_opt(2026, 8, 3),
        until_time: NaiveTime::from_hms_opt(15, 0, 0),
        ..FindForm::default()
    };

    let FindQuery::Gpus { length, starts, .. } = form.query(now()).unwrap() else {
        panic!("GPU を探す");
    };
    assert_eq!(starts.start(), now() + Duration::hours(1));
    assert_eq!(length, Duration::hours(4));
    assert_eq!(starts.end() - starts.start(), Duration::minutes(1));
}

#[test]
fn an_incomplete_or_impossible_input_says_why() {
    let at_without_time = FindForm {
        when: When::At,
        at_day: NaiveDate::from_ymd_opt(2026, 8, 4),
        ..FindForm::default()
    };
    assert_eq!(at_without_time.query(now()), Err("時刻を選んでください"));

    let zero = FindForm {
        amount: Amount::Gpus(0),
        ..FindForm::default()
    };
    assert_eq!(zero.query(now()), Err("台数は1以上にしてください"));

    let ends_before = FindForm {
        length_minutes: None,
        until_day: NaiveDate::from_ymd_opt(2026, 8, 3),
        until_time: NaiveTime::from_hms_opt(9, 0, 0),
        ..FindForm::default()
    };
    assert_eq!(
        ends_before.query(now()),
        Err("終了日時は開始より後にしてください")
    );
}

#[test]
fn detailed_conditions_narrow_the_search() {
    let form = FindForm {
        amount: Amount::MemoryGb(160),
        details_open: true,
        server: Some("Thalys".to_string()),
        devices: vec![0, 1],
        needs_nvlink: true,
        ..FindForm::default()
    };

    let FindQuery::Gpus {
        requirement, among, ..
    } = form.query(now()).unwrap()
    else {
        panic!("GPU を探す");
    };
    assert_eq!(requirement.server(), Some("Thalys"));
    assert!(requirement.needs_nvlink());
    assert_eq!(among, Some(ResourceSelection::gpus("Thalys", vec![0, 1])));
}

#[test]
fn rooms_ignore_gpu_conditions_and_the_form_round_trips() {
    let form = FindForm {
        amount: Amount::Room,
        when: When::In(30),
        ..FindForm::default()
    };

    assert!(matches!(form.query(now()), Ok(FindQuery::Rooms { .. })));
    assert_eq!(FindForm::from_metadata(Some(&form.to_metadata())), form);
    assert_eq!(FindForm::from_metadata(Some("壊れた")), FindForm::default());
}
