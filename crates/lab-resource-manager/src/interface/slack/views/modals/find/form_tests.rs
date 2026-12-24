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
fn the_default_looks_for_one_gpu_from_now_preferring_nvlink() {
    let FindQuery::Gpus {
        requirement,
        filter,
        length,
        starts,
    } = FindForm::default().query(now()).unwrap()
    else {
        panic!("GPU を探す");
    };
    assert_eq!(
        requirement.amount(),
        GpuAmount::Count(NonZeroU32::new(1).unwrap())
    );
    assert_eq!(requirement.nvlink(), NvlinkPreference::Prefer);
    assert_eq!(filter, CandidateFilter::default());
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
}

#[test]
fn details_narrow_the_gpu_search() {
    let form = FindForm {
        amount: Amount::MemoryGb(160),
        server: Some("Thalys".to_string()),
        devices: vec![0, 1],
        nvlink_required: true,
        avoid_yieldable: true,
        ..FindForm::default()
    };

    let FindQuery::Gpus {
        requirement,
        filter,
        ..
    } = form.query(now()).unwrap()
    else {
        panic!("GPU を探す");
    };
    assert_eq!(requirement.server(), Some("Thalys"));
    assert_eq!(
        requirement.amount(),
        GpuAmount::Count(NonZeroU32::new(2).unwrap()),
        "選んだ GPU をすべて使う"
    );
    assert_eq!(requirement.nvlink(), NvlinkPreference::Require);
    assert_eq!(
        filter,
        CandidateFilter::new(Some(ResourceSelection::gpus("Thalys", vec![0, 1])), true)
    );
    assert_eq!(
        form.requirement_to_keep(),
        None,
        "GPU を選んだら条件ではなく選んだものを予約する"
    );
}

#[test]
fn rooms_are_found_by_name_or_by_people() {
    let by_people = FindForm {
        kind: Kind::Room,
        people: Some(4),
        ..FindForm::default()
    };
    let FindQuery::Rooms { filter, .. } = by_people.query(now()).unwrap() else {
        panic!("部屋を探す");
    };
    assert_eq!(filter, CandidateFilter::default().with_people(Some(4)));
    assert!(by_people.has_number_input());

    let by_name = FindForm {
        room: Some("モニター部屋".to_string()),
        ..by_people
    };
    let FindQuery::Rooms { filter, .. } = by_name.query(now()).unwrap() else {
        panic!("部屋を探す");
    };
    assert_eq!(
        filter,
        CandidateFilter::new(Some(ResourceSelection::room("モニター部屋")), false)
    );
    assert!(
        !by_name.has_number_input(),
        "部屋を選んだら人数の欄は出さない"
    );
    assert_eq!(by_name.requirement_to_keep(), None);
}

#[test]
fn the_form_round_trips_and_a_broken_one_is_the_default() {
    let form = FindForm {
        kind: Kind::Room,
        when: When::In(30),
        ..FindForm::default()
    };

    assert_eq!(FindForm::from_metadata(Some(&form.to_metadata())), form);
    assert_eq!(FindForm::from_metadata(Some("壊れた")), FindForm::default());
}
