//! Block Kit の上限を、画面の JSON に照らして確かめる（テスト用）
//!
//! Slack は上限を超えた画面を `invalid_blocks` で断り、画面が開かなくなる。本物の Slack に
//! 送る前に、ドキュメント（docs.slack.dev、2026年12月に確認）にある上限で確かめる。
//! 見た目は確かめられないので、見た目は Block Kit Builder で見る。

use serde_json::Value;
use std::collections::HashSet;

/// 画面の JSON が上限を守っているか。守っていなければ、破ったところを並べて返す
pub fn violations(view: &Value) -> Vec<String> {
    let mut found = Vec::new();
    let mut action_ids = HashSet::new();
    let mut block_ids = HashSet::new();
    for (field, max) in [("title", 24), ("submit", 24), ("close", 24)] {
        check_len(
            &mut found,
            &format!("modal.{field}"),
            text(view.get(field)),
            max,
        );
    }
    let blocks = view
        .get("blocks")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if blocks.len() > 100 {
        found.push(format!("ブロックが {} 個（上限 100）", blocks.len()));
    }
    if let Some(metadata) = view.get("private_metadata").and_then(Value::as_str) {
        check_len(&mut found, "private_metadata", Some(metadata), 3000);
    }
    let mut has_input = false;
    for block in &blocks {
        check_block(
            block,
            &mut found,
            &mut action_ids,
            &mut block_ids,
            &mut has_input,
        );
    }
    if has_input && view.get("submit").is_none() {
        found.push("入力欄があるのに送信ボタンが無い".to_string());
    }
    found
}

fn text(value: Option<&Value>) -> Option<&str> {
    value.and_then(|v| v.get("text")).and_then(Value::as_str)
}

/// 空ではいけない値（Slack は空文字を断る）
fn check_not_empty(found: &mut Vec<String>, what: &str, value: Option<&str>) {
    if value.is_some_and(str::is_empty) {
        found.push(format!("{what} が空（1文字以上）"));
    }
}

fn check_len(found: &mut Vec<String>, what: &str, value: Option<&str>, max: usize) {
    if let Some(value) = value
        && value.chars().count() > max
    {
        found.push(format!(
            "{what} が {} 文字（上限 {max}）",
            value.chars().count()
        ));
    }
}

fn check_count(found: &mut Vec<String>, what: &str, count: usize, max: usize) {
    if count > max {
        found.push(format!("{what} が {count} 個（上限 {max}）"));
    }
}

fn check_block(
    block: &Value,
    found: &mut Vec<String>,
    action_ids: &mut HashSet<String>,
    block_ids: &mut HashSet<String>,
    has_input: &mut bool,
) {
    if let Some(id) = block.get("block_id").and_then(Value::as_str) {
        check_len(found, "block_id", Some(id), 255);
        if !block_ids.insert(id.to_string()) {
            found.push(format!("block_id {id} が重複"));
        }
    }
    let kind = block
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let elements = || {
        block
            .get("elements")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    match kind {
        "section" => {
            check_len(found, "section.text", text(block.get("text")), 3000);
            let fields = block
                .get("fields")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            check_count(found, "section.fields", fields, 10);
            if let Some(accessory) = block.get("accessory") {
                check_element(accessory, found, action_ids);
            }
        }
        "actions" => {
            let elements = elements();
            check_count(found, "actions.elements", elements.len(), 25);
            elements
                .iter()
                .for_each(|e| check_element(e, found, action_ids));
        }
        "context" => check_count(found, "context.elements", elements().len(), 10),
        "header" => check_len(found, "header.text", text(block.get("text")), 150),
        "alert" => check_len(found, "alert.text", text(block.get("text")), 200),
        "input" => {
            *has_input = true;
            check_len(found, "input.label", text(block.get("label")), 2000);
            if let Some(element) = block.get("element") {
                check_element(element, found, action_ids);
            }
        }
        "layout" => check_layout(block, found, action_ids, block_ids, has_input),
        _ => {}
    }
}

fn check_layout(
    block: &Value,
    found: &mut Vec<String>,
    action_ids: &mut HashSet<String>,
    block_ids: &mut HashSet<String>,
    has_input: &mut bool,
) {
    check_len(
        found,
        "layout.label",
        block.get("label").and_then(Value::as_str),
        150,
    );
    let rows = block
        .get("rows")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if rows.is_empty() || rows.len() > 5 {
        found.push(format!("layout の行が {} 行（1〜5）", rows.len()));
    }
    for row in rows {
        let items = row
            .get("items")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if items.is_empty() || items.len() > 3 {
            found.push(format!("layout の1行に {} 個（1〜3）", items.len()));
        }
        for item in items {
            if let Some(child) = item.get("block") {
                check_block(child, found, action_ids, block_ids, has_input);
            }
        }
    }
}

fn check_element(element: &Value, found: &mut Vec<String>, action_ids: &mut HashSet<String>) {
    if let Some(id) = element.get("action_id").and_then(Value::as_str) {
        check_len(found, "action_id", Some(id), 255);
        if !action_ids.insert(id.to_string()) {
            found.push(format!("action_id {id} が重複"));
        }
    }
    match element
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default()
    {
        "button" => {
            check_len(found, "button.text", text(element.get("text")), 75);
            check_not_empty(found, "button.text", text(element.get("text")));
            check_not_empty(
                found,
                "button.value",
                element.get("value").and_then(Value::as_str),
            );
            check_len(
                found,
                "button.value",
                element.get("value").and_then(Value::as_str),
                2000,
            );
        }
        "static_select" | "radio_buttons" | "checkboxes" | "overflow" => {
            let options = element
                .get("options")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let max = match element.get("type").and_then(Value::as_str) {
                Some("radio_buttons") | Some("checkboxes") => 10,
                Some("overflow") => 5,
                _ => 100,
            };
            check_count(found, "options", options.len(), max);
            for option in options {
                check_len(found, "option.text", text(option.get("text")), 75);
                check_not_empty(found, "option.text", text(option.get("text")));
                check_not_empty(
                    found,
                    "option.value",
                    option.get("value").and_then(Value::as_str),
                );
                check_len(
                    found,
                    "option.value",
                    option.get("value").and_then(Value::as_str),
                    150,
                );
            }
            check_len(found, "placeholder", text(element.get("placeholder")), 150);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_too_long_button_and_a_missing_submit_are_found() {
        let view = json!({
            "type": "modal", "title": {"type": "plain_text", "text": "予約"},
            "blocks": [
                {"type": "actions", "elements": [
                    {"type": "button", "action_id": "a", "text": {"type": "plain_text", "text": "x".repeat(80)}},
                    {"type": "button", "action_id": "a", "text": {"type": "plain_text", "text": "ok"}}
                ]},
                {"type": "input", "label": {"type": "plain_text", "text": "人数"}, "element": {"type": "number_input", "action_id": "n"}}
            ]
        });

        let found = violations(&view);

        assert!(found.iter().any(|f| f.contains("button.text")), "{found:?}");
        assert!(
            found.iter().any(|f| f.contains("action_id a が重複")),
            "{found:?}"
        );
        assert!(
            found.iter().any(|f| f.contains("送信ボタンが無い")),
            "{found:?}"
        );
    }

    #[test]
    fn a_layout_with_too_many_rows_is_found() {
        let row = json!({"items": [{"block": {"type": "divider"}}]});
        let view = json!({"type": "modal", "title": {"type": "plain_text", "text": "t"},
            "blocks": [{"type": "layout", "label": "l", "rows": vec![row; 6]}]});

        assert!(
            violations(&view)
                .iter()
                .any(|f| f.contains("layout の行が 6 行"))
        );
    }
}
