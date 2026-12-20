//! リソース予約モーダルビルダー

use crate::domain::read_models::ReservedSlotView;
use crate::infrastructure::config::ResourceConfig;
use crate::interface::slack::constants::*;
use chrono::{Local, Timelike};
use slack_morphism::prelude::*;

/// 予約モーダルの初期状態
///
/// 何も指定しなければ、新規予約のモーダルが既定の見出しと文言で開く。
#[derive(Debug, Default, Clone)]
pub struct ReserveModalParams<'a> {
    /// 選択されたリソースタイプ ("gpu" or "room")
    pub resource_type: Option<&'a str>,
    /// 選択されたサーバー名（GPU選択時のみ）
    pub selected_server: Option<&'a str>,
    /// あらかじめ選んでおくデバイス番号（GPU選択時のみ）
    pub selected_devices: &'a [u32],
}

/// 予約作成用のモーダルを作成
///
/// # 引数
/// * `config` - リソース設定
/// * `params` - モーダルの初期状態
///
/// # 戻り値
/// 予約フォームのモーダルビュー
pub fn create_reserve_modal(config: &ResourceConfig, params: &ReserveModalParams) -> SlackView {
    let ReserveModalParams {
        resource_type,
        selected_server,
        selected_devices,
    } = *params;

    // 現在時刻を取得してデフォルト値を設定
    let now = Local::now();
    let start_date = now.format("%Y-%m-%d").to_string();
    let start_time = format!("{:02}:{:02}", now.hour(), now.minute());

    let end = now + chrono::Duration::hours(1);
    let end_date = end.format("%Y-%m-%d").to_string();
    let end_time = format!("{:02}:{:02}", end.hour(), end.minute());

    // 現在選択中のリソースタイプ (デフォルトは "gpu")
    let current_resource_type = resource_type.unwrap_or("gpu");

    // リソースタイプ選択肢（GPU or Room）
    let resource_type_options = vec![
        SlackBlockChoiceItem::new(pt!("GPU Server"), "gpu".into()),
        SlackBlockChoiceItem::new(pt!("Room"), "room".into()),
    ];

    // 初期選択値を決定
    let initial_resource_type = if current_resource_type == "room" {
        SlackBlockChoiceItem::new(pt!("Room"), "room".into())
    } else {
        SlackBlockChoiceItem::new(pt!("GPU Server"), "gpu".into())
    };

    // モーダルのブロックを動的に構築
    let mut blocks: Vec<SlackBlock> = vec![];

    // リソースタイプ選択（常に表示）
    blocks.push(SlackBlock::Input(
        SlackInputBlock::new(
            pt!("リソースタイプ"),
            SlackInputBlockElement::RadioButtons(
                SlackBlockRadioButtonsElement::new(resource_type_options)
                    .with_action_id(SlackActionId::new(ACTION_RESERVE_RESOURCE_TYPE.to_string()))
                    .with_initial_option(initial_resource_type),
            ),
        )
        .with_dispatch_action(true),
    ));

    // リソースタイプに応じて条件分岐
    if current_resource_type == "gpu" {
        add_gpu_blocks(&mut blocks, config, selected_server, selected_devices);
    } else if current_resource_type == "room" {
        add_room_blocks(&mut blocks, config);
    }

    // 日時フィールド（常に表示）
    add_datetime_blocks(&mut blocks, &start_date, &start_time, &end_date, &end_time);

    // 備考（常に表示、オプション）
    blocks.push(notes_block(None));

    SlackView::Modal(
        SlackModalView::new(pt!("リソース予約"), blocks)
            .with_callback_id(CALLBACK_RESERVE_SUBMIT.into())
            .with_submit(pt!("予約する"))
            .with_close(pt!("キャンセル")),
    )
}

/// 予約枠の変更用のモーダルを作成
///
/// 今の期間と備考を入れた状態で開く。変更できるのは期間と備考だけなので、リソースは
/// 選ぶ欄ではなく表示だけにする（選び直すと作成用のフォームに作り直されてしまう、という
/// 入口もなくなる）。
///
/// # 引数
/// * `slot` - 変更する予約枠
/// * `summary` - 予約枠の要約（対象リソースと期間）
pub fn create_update_modal(slot: &ReservedSlotView, summary: &str) -> SlackView {
    let start = slot.time_period().start().with_timezone(&Local);
    let end = slot.time_period().end().with_timezone(&Local);

    let mut blocks: Vec<SlackBlock> = vec![SlackBlock::Section(
        SlackSectionBlock::new().with_text(md!(summary.to_string())),
    )];
    add_datetime_blocks(
        &mut blocks,
        &start.format("%Y-%m-%d").to_string(),
        &start.format("%H:%M").to_string(),
        &end.format("%Y-%m-%d").to_string(),
        &end.format("%H:%M").to_string(),
    );
    blocks.push(notes_block(slot.notes().map(String::as_str)));

    SlackView::Modal(
        SlackModalView::new(pt!("予約更新"), blocks)
            .with_callback_id(CALLBACK_RESERVE_UPDATE.into())
            .with_submit(pt!("更新"))
            .with_close(pt!("キャンセル"))
            .with_private_metadata(slot.id().as_str().to_string()),
    )
}

/// 備考の入力欄（任意）
fn notes_block(initial: Option<&str>) -> SlackBlock {
    let mut element = SlackBlockPlainTextInputElement::new()
        .with_action_id(SlackActionId::new(ACTION_RESERVE_NOTES.to_string()))
        .with_multiline(true);
    if let Some(initial) = initial.filter(|notes| !notes.is_empty()) {
        element = element.with_initial_value(initial.to_string());
    }
    SlackBlock::Input(
        SlackInputBlock::new(pt!("備考"), SlackInputBlockElement::PlainTextInput(element))
            .with_optional(true),
    )
}

/// サーバーのデバイスリストから選択肢を生成
fn create_device_options(
    server: &crate::infrastructure::config::resource_config::ServerConfig,
) -> Vec<SlackBlockChoiceItem<SlackBlockText>> {
    server
        .devices
        .iter()
        .map(|device| {
            SlackBlockChoiceItem::new(
                SlackBlockText::Plain(SlackBlockPlainText::from(format!(
                    "Device {} ({})",
                    device.id, device.model
                ))),
                device.id.to_string(),
            )
        })
        .collect()
}

/// GPUサーバー選択ブロックを追加
fn add_gpu_blocks(
    blocks: &mut Vec<SlackBlock>,
    config: &ResourceConfig,
    selected_server: Option<&str>,
    selected_devices: &[u32],
) {
    // サーバー設定が空の場合はエラーメッセージを表示
    if config.servers.is_empty() {
        blocks.push(SlackBlock::Section(SlackSectionBlock::new().with_text(
            md!("⚠️ サーバー設定が見つかりません。管理者に問い合わせてください。"),
        )));
        return;
    }

    // GPU Server選択肢
    let server_options: Vec<SlackBlockChoiceItem<SlackBlockPlainTextOnly>> = config
        .servers
        .iter()
        .map(|server| SlackBlockChoiceItem::new(pt!(server.name.clone()), server.name.clone()))
        .collect();

    // GPU Server選択フィールド
    let mut server_select_element = SlackBlockStaticSelectElement::new()
        .with_action_id(SlackActionId::new(ACTION_RESERVE_SERVER_SELECT.to_string()))
        .with_placeholder(pt!("サーバーを選択"))
        .with_options(server_options.clone());

    // デフォルト値を設定
    // 既に選択されている場合はそれを、そうでない場合は最初のサーバーを選択
    let default_server_name =
        selected_server.or_else(|| config.servers.first().map(|s| s.name.as_str()));

    if let Some(server_name) = default_server_name {
        let initial_server =
            SlackBlockChoiceItem::new(pt!(server_name.to_string()), server_name.to_string());
        server_select_element = server_select_element.with_initial_option(initial_server);
    }

    blocks.push(SlackBlock::Input(
        SlackInputBlock::new(
            pt!("GPU Server"),
            SlackInputBlockElement::StaticSelect(server_select_element),
        )
        .with_dispatch_action(true),
    ));

    // デバイス選択肢（選択されたサーバーに応じて変更）
    let device_options: Vec<SlackBlockChoiceItem<SlackBlockText>> =
        if let Some(server_name) = selected_server {
            // 特定のサーバーのデバイスを表示
            config
                .servers
                .iter()
                .find(|s| s.name == server_name)
                .map(create_device_options)
                .unwrap_or_default()
        } else {
            // サーバー未選択の場合は最初のサーバーのデバイスを表示
            config
                .servers
                .first()
                .map(create_device_options)
                .unwrap_or_default()
        };

    // GPU Device選択（チェックボックス）
    if !device_options.is_empty() {
        let mut devices_element = SlackBlockCheckboxesElement::new(device_options.clone())
            .with_action_id(SlackActionId::new(ACTION_RESERVE_DEVICES.to_string()));

        // あらかじめ選んでおくデバイスは、表示中の選択肢に含まれるものだけを選ぶ
        // （別サーバーの番号が渡ってもSlackが選択肢と対応づけられないため）
        let initial_devices: Vec<SlackBlockChoiceItem<SlackBlockText>> = device_options
            .into_iter()
            .filter(|option| {
                selected_devices
                    .iter()
                    .any(|number| number.to_string() == option.value)
            })
            .collect();

        if !initial_devices.is_empty() {
            devices_element = devices_element.with_initial_options(initial_devices);
        }

        blocks.push(SlackBlock::Input(
            SlackInputBlock::new(
                pt!("GPU Devices"),
                SlackInputBlockElement::Checkboxes(devices_element),
            )
            .with_optional(true),
        ));
    }
}

/// Room選択ブロックを追加
fn add_room_blocks(blocks: &mut Vec<SlackBlock>, config: &ResourceConfig) {
    // 部屋設定が空の場合はエラーメッセージを表示
    if config.rooms.is_empty() {
        blocks.push(SlackBlock::Section(SlackSectionBlock::new().with_text(
            md!("⚠️ 部屋設定が見つかりません。管理者に問い合わせてください。"),
        )));
        return;
    }

    // Room選択肢
    let room_options: Vec<SlackBlockChoiceItem<SlackBlockPlainTextOnly>> = config
        .rooms
        .iter()
        .map(|room| SlackBlockChoiceItem::new(pt!(room.name.clone()), room.name.clone()))
        .collect();

    // Room選択フィールド
    let mut room_select_element = SlackBlockStaticSelectElement::new()
        .with_action_id(SlackActionId::new(ACTION_RESERVE_ROOM_SELECT.to_string()))
        .with_placeholder(pt!("部屋を選択"))
        .with_options(room_options.clone());

    // デフォルト値を設定（最初の部屋を選択）
    if let Some(first_room) = config.rooms.first() {
        let initial_room =
            SlackBlockChoiceItem::new(pt!(first_room.name.clone()), first_room.name.clone());
        room_select_element = room_select_element.with_initial_option(initial_room);
    }

    blocks.push(SlackBlock::Input(SlackInputBlock::new(
        pt!("Room"),
        SlackInputBlockElement::StaticSelect(room_select_element),
    )));
}

/// 日時選択ブロックを追加
fn add_datetime_blocks(
    blocks: &mut Vec<SlackBlock>,
    start_date: &str,
    start_time: &str,
    end_date: &str,
    end_time: &str,
) {
    blocks.push(SlackBlock::Input(
        SlackInputBlock::new(
            pt!("開始日"),
            SlackInputBlockElement::DatePicker(
                SlackBlockDatePickerElement::new()
                    .with_action_id(SlackActionId::new(ACTION_RESERVE_START_DATE.to_string()))
                    .with_initial_date(start_date.to_string()),
            ),
        )
        // 入力の誤りをこの欄に示すため（form_errors）
        .with_block_id(SlackBlockId::new(ACTION_RESERVE_START_DATE.to_string())),
    ));

    blocks.push(SlackBlock::Input(
        SlackInputBlock::new(
            pt!("開始時刻"),
            SlackInputBlockElement::TimePicker(
                SlackBlockTimePickerElement::new()
                    .with_action_id(SlackActionId::new(ACTION_RESERVE_START_TIME.to_string()))
                    .with_initial_time(start_time.to_string()),
            ),
        )
        // 入力の誤りをこの欄に示すため（form_errors）
        .with_block_id(SlackBlockId::new(ACTION_RESERVE_START_TIME.to_string())),
    ));

    blocks.push(SlackBlock::Input(
        SlackInputBlock::new(
            pt!("終了日"),
            SlackInputBlockElement::DatePicker(
                SlackBlockDatePickerElement::new()
                    .with_action_id(SlackActionId::new(ACTION_RESERVE_END_DATE.to_string()))
                    .with_initial_date(end_date.to_string()),
            ),
        )
        // 入力の誤りをこの欄に示すため（form_errors）
        .with_block_id(SlackBlockId::new(ACTION_RESERVE_END_DATE.to_string())),
    ));

    blocks.push(SlackBlock::Input(
        SlackInputBlock::new(
            pt!("終了時刻"),
            SlackInputBlockElement::TimePicker(
                SlackBlockTimePickerElement::new()
                    .with_action_id(SlackActionId::new(ACTION_RESERVE_END_TIME.to_string()))
                    .with_initial_time(end_time.to_string()),
            ),
        )
        // 入力の誤りをこの欄に示すため（form_errors）
        .with_block_id(SlackBlockId::new(ACTION_RESERVE_END_TIME.to_string())),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::config::{DeviceConfig, ServerConfig};

    fn config() -> ResourceConfig {
        ResourceConfig {
            servers: vec![
                ServerConfig {
                    name: "gpu-server-1".to_string(),
                    devices: (0..4)
                        .map(|id| DeviceConfig {
                            id,
                            model: "A100 80GB PCIe".to_string(),
                            memory_gb: None,
                        })
                        .collect(),
                    notifications: vec![],
                    nvlink: Vec::new(),
                },
                ServerConfig {
                    name: "gpu-server-2".to_string(),
                    devices: vec![DeviceConfig {
                        id: 0,
                        model: "A100 80GB PCIe".to_string(),
                        memory_gb: None,
                    }],
                    notifications: vec![],
                    nvlink: Vec::new(),
                },
            ],
            rooms: vec![],
        }
    }

    /// デバイス選択チェックボックスの、あらかじめ選ばれている値を取り出す
    fn initially_checked_devices(view: &SlackView) -> Vec<String> {
        let SlackView::Modal(modal) = view else {
            panic!("モーダルが返るはず");
        };

        modal
            .blocks
            .iter()
            .find_map(|block| match block {
                SlackBlock::Input(input) => match &input.element {
                    SlackInputBlockElement::Checkboxes(checkboxes) => {
                        Some(checkboxes.initial_options.clone().unwrap_or_default())
                    }
                    _ => None,
                },
                _ => None,
            })
            .unwrap_or_default()
            .into_iter()
            .map(|option| option.value)
            .collect()
    }

    #[test]
    fn nothing_is_checked_when_no_devices_are_given() {
        let view = create_reserve_modal(&config(), &ReserveModalParams::default());

        assert!(initially_checked_devices(&view).is_empty());
    }

    #[test]
    fn the_given_devices_come_up_already_checked() {
        let view = create_reserve_modal(
            &config(),
            &ReserveModalParams {
                selected_server: Some("gpu-server-1"),
                selected_devices: &[0, 3],
                ..Default::default()
            },
        );

        assert_eq!(initially_checked_devices(&view), vec!["0", "3"]);
    }

    #[test]
    fn a_device_the_shown_server_does_not_have_is_left_alone() {
        let view = create_reserve_modal(
            &config(),
            &ReserveModalParams {
                selected_server: Some("gpu-server-2"),
                selected_devices: &[0, 3],
                ..Default::default()
            },
        );

        assert_eq!(
            initially_checked_devices(&view),
            vec!["0"],
            "表示中のサーバーにない番号を選ぼうとすると、Slackが選択肢と対応づけられない"
        );
    }

    fn update_slot(notes: Option<&str>) -> ReservedSlotView {
        use crate::domain::aggregates::reservation::Reservation;
        use crate::domain::aggregates::reservation::value_objects::{Gpu, Resource};
        use crate::domain::common::{EmailAddress, TimePeriod};
        use chrono::TimeZone;

        let start = Local
            .with_ymd_and_hms(2027, 6, 7, 14, 0, 0)
            .unwrap()
            .with_timezone(&chrono::Utc);
        let period = TimePeriod::new(start, start + chrono::Duration::hours(5)).unwrap();
        let reservation = Reservation::one_time(
            EmailAddress::new("a@example.com".to_string()).unwrap(),
            period.clone(),
            vec![Resource::Gpu(Gpu::new(
                "gpu-server-1".to_string(),
                0,
                "A100".to_string(),
            ))],
            notes.map(str::to_string),
        )
        .unwrap();
        let slot = reservation.slots_in(&period).first().unwrap().clone();
        ReservedSlotView::of(&reservation, &slot)
    }

    #[test]
    fn the_update_modal_starts_from_the_current_period_and_notes() {
        let view = create_update_modal(&update_slot(Some("評価の続き")), "💻 gpu-server-1 GPU0");
        let json = serde_json::to_string(&view).unwrap();

        assert!(json.contains("\"initial_date\":\"2027-06-07\""), "{json}");
        assert!(json.contains("\"initial_time\":\"14:00\""), "{json}");
        assert!(json.contains("\"initial_time\":\"19:00\""), "{json}");
        assert!(json.contains("評価の続き"), "{json}");
        assert!(json.contains(CALLBACK_RESERVE_UPDATE), "{json}");
    }

    #[test]
    fn the_update_modal_has_nothing_that_rebuilds_it() {
        let view = create_update_modal(&update_slot(None), "💻 gpu-server-1 GPU0");
        let json = serde_json::to_string(&view).unwrap();

        assert!(
            !json.contains("\"dispatch_action\":true"),
            "選び直しの欄があると、作り直したときに作成用のフォームになる: {json}"
        );
        assert!(!json.contains(ACTION_RESERVE_SERVER_SELECT), "{json}");
    }
}
