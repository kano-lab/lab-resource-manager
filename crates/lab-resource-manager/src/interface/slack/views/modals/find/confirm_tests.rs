use super::*;
use chrono::{TimeZone, Utc};

fn candidate(yields: Vec<String>) -> CandidatePayload {
    CandidatePayload {
        name: "Thalys".to_string(),
        devices: vec![0],
        room: false,
        start: Utc.with_ymd_and_hms(2026, 8, 3, 1, 0, 0).unwrap(),
        end: Utc.with_ymd_and_hms(2026, 8, 3, 3, 0, 0).unwrap(),
        nvlink: false,
        yields,
    }
}

fn config() -> ResourceConfig {
    ResourceConfig {
        servers: Vec::new(),
        rooms: Vec::new(),
    }
}

#[test]
fn past_notes_are_distinct_recent_and_short_enough() {
    let mut notes = vec![
        "卒論の実験".to_string(),
        "  ".to_string(),
        "卒論の実験".to_string(),
        "x".repeat(PAST_NOTE_MAX_CHARS + 1),
    ];
    notes.extend((0..20).map(|i| format!("実験{i}")));

    let metadata = ConfirmMetadata::new(candidate(Vec::new()), FindForm::default(), notes);

    assert_eq!(metadata.past_notes.len(), PAST_NOTES_SHOWN);
    assert_eq!(metadata.past_notes[0], "卒論の実験");
    assert_eq!(
        metadata.past_note("0").map(String::as_str),
        Some("卒論の実験")
    );
    assert_eq!(metadata.sharing, SHARING_EXCLUSIVE);
}

#[test]
fn the_metadata_stays_within_slacks_limit() {
    let yields = (0..8)
        .map(|i| format!("・<@U0000000{i}> さん　GPU{i}　今日 13:00 - 16:00"))
        .collect();
    let notes = (0..10)
        .map(|i| format!("{i}{}", "長い備考".repeat(24)))
        .collect();

    let metadata = ConfirmMetadata::new(candidate(yields), FindForm::default(), notes);

    assert!(metadata.to_metadata().chars().count() <= 3000);
}

#[test]
fn sharing_buttons_and_help_change_the_confirmation() {
    let metadata = ConfirmMetadata::new(candidate(Vec::new()), FindForm::default(), Vec::new());

    let shared = apply(metadata, "confirm_sharing_1", Some(SHARING_SHARED));
    assert_eq!(shared.sharing, SHARING_SHARED);
    let opened = apply(shared, ACTION_SHARING_HELP, Some("help"));
    assert!(opened.help_open);
    let unknown = apply(opened.clone(), "confirm_sharing_9", Some("everyone"));
    assert_eq!(unknown, opened);

    let text = serde_json::to_string(&build(&opened, &config())).unwrap();
    assert!(text.contains("*譲渡可*"), "{text}");
    assert!(text.contains(ACTION_FIND_START) && text.contains(ACTION_FIND_END));
}

#[test]
fn yields_are_announced_in_an_alert() {
    let metadata = ConfirmMetadata::new(
        candidate(vec!["・<@U1> さん　GPU0　今日 10:00 - 11:00".to_string()]),
        FindForm::default(),
        Vec::new(),
    );

    let text = serde_json::to_string(&build(&metadata, &config())).unwrap();

    assert!(text.contains("\"type\":\"alert\""), "{text}");
    assert!(text.contains("<@U1> さん"), "{text}");
}
