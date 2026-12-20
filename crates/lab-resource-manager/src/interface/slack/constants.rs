//! Slackインターフェース定数
//!
//! Slackインタラクションで使用されるアクションID、コールバックID、その他の定数

// アクションID - 予約フォーム
/// リソースタイプ選択（GPU/部屋）のラジオボタンアクション
pub const ACTION_RESERVE_RESOURCE_TYPE: &str = "reserve_resource_type";
/// サーバー選択のセレクトメニューアクション
pub const ACTION_RESERVE_SERVER_SELECT: &str = "reserve_server_select";
/// 部屋選択のセレクトメニューアクション
pub const ACTION_RESERVE_ROOM_SELECT: &str = "reserve_room_select";
/// デバイス（GPU）選択のチェックボックスアクション
pub const ACTION_RESERVE_DEVICES: &str = "reserve_devices";
/// 予約開始日の日付ピッカーアクション
pub const ACTION_RESERVE_START_DATE: &str = "reserve_start_date";
/// 予約開始時刻のタイムピッカーアクション
pub const ACTION_RESERVE_START_TIME: &str = "reserve_start_time";
/// 予約終了日の日付ピッカーアクション
pub const ACTION_RESERVE_END_DATE: &str = "reserve_end_date";
/// 予約終了時刻のタイムピッカーアクション
pub const ACTION_RESERVE_END_TIME: &str = "reserve_end_time";
/// 備考入力のテキストエリアアクション
pub const ACTION_RESERVE_NOTES: &str = "reserve_notes";

// モーダルコールバックID
/// メールアドレス登録モーダルのコールバックID
pub const CALLBACK_REGISTER_EMAIL: &str = "register_email";
/// 登録フォームの`private_metadata`: 登録が済んだら予約フォームに進む（`/reserve`から開いたとき）
pub const REGISTRATION_THEN_RESERVE: &str = "then:reserve";
/// ユーザーリンクモーダルのコールバックID
pub const CALLBACK_LINK_USER: &str = "link_user";
/// 新規予約送信モーダルのコールバックID
pub const CALLBACK_RESERVE_SUBMIT: &str = "reserve_submit";
/// 予約更新モーダルのコールバックID
pub const CALLBACK_RESERVE_UPDATE: &str = "reserve_update";

// アクションID - メールアドレス登録モーダル
/// メールアドレス入力フィールドのアクション
pub const ACTION_EMAIL_INPUT: &str = "email_input";

// アクションID - ユーザーリンクモーダル
/// ユーザー選択フィールドのアクション
pub const ACTION_USER_SELECT: &str = "user_select";
/// リンク先メールアドレス入力フィールドのアクション
pub const ACTION_LINK_EMAIL_INPUT: &str = "link_email_input";
/// リンク対象の種類（Slackユーザー/OSユーザー名）選択のラジオボタンアクション
pub const ACTION_LINK_TARGET_TYPE: &str = "link_target_type";
/// OSユーザー名リンク時のサーバー選択のセレクトメニューアクション
pub const ACTION_LINK_SERVER_SELECT: &str = "link_server_select";
/// OSユーザー名入力フィールドのアクション
pub const ACTION_LINK_OS_USERNAME_INPUT: &str = "link_os_username_input";

// アクションID - 送信するメッセージに置くボタン
//
// ボタンを置くのは通知やDMを組み立てるinfrastructure層なので、値はそちらで定める。
pub use crate::infrastructure::slack_button_actions::*;

// アクションID - 空き状況メッセージ
/// 表示する日を切り替えるボタンのアクション（値は表示タイムゾーンでのYYYY-MM-DD）
pub const ACTION_FREE_SHOW_DAY: &str = "free_show_day";
/// 表示する日を選ぶセレクトメニューのアクション
pub const ACTION_FREE_SELECT_DAY: &str = "free_select_day";
/// 空いているリソースを選んだ状態で予約モーダルを開くボタンのアクション
pub const ACTION_FREE_RESERVE: &str = "free_reserve";

// アクションID・コールバックID - 「空きを探す」画面
//
// 画面の中の操作は`ACTION_FIND_PREFIX`で始まるIDでまとめて受ける。
/// 「空きを探す」画面の操作のIDに共通する接頭辞
pub const ACTION_FIND_PREFIX: &str = "find_";
/// いつから（ラジオボタン）
pub const ACTION_FIND_WHEN: &str = "find_when";
/// 開始日（日時を指定するとき）
pub const ACTION_FIND_AT_DAY: &str = "find_at_day";
/// 開始時刻（日時を指定するとき）
pub const ACTION_FIND_AT_TIME: &str = "find_at_time";
/// 長さ（ラジオボタン）
pub const ACTION_FIND_LENGTH: &str = "find_length";
/// ほかの長さ（セレクトメニュー）
pub const ACTION_FIND_LENGTH_OTHER: &str = "find_length_other";
/// 終了日（終了日時を指定するとき）
pub const ACTION_FIND_UNTIL_DAY: &str = "find_until_day";
/// 終了時刻（終了日時を指定するとき）
pub const ACTION_FIND_UNTIL_TIME: &str = "find_until_time";
/// どれだけ（台数・メモリの合計・部屋）
pub const ACTION_FIND_AMOUNT: &str = "find_amount";
/// GPUの台数
pub const ACTION_FIND_COUNT: &str = "find_count";
/// GPUメモリの合計（GB）
pub const ACTION_FIND_MEMORY: &str = "find_memory";
/// 「条件を細かく」の開け閉め
pub const ACTION_FIND_DETAILS: &str = "find_details";
/// サーバーを絞る
pub const ACTION_FIND_SERVER: &str = "find_server";
/// GPUを個別に選ぶ
pub const ACTION_FIND_DEVICES: &str = "find_devices";
/// NVLinkでつながったGPUが要るか
pub const ACTION_FIND_NVLINK: &str = "find_nvlink";
/// 候補の予約ボタン（候補ごとに番号を付ける）
pub const ACTION_FIND_RESERVE: &str = "find_reserve_";
/// 確認画面の、他の人が使えるか
pub const ACTION_FIND_SHARING: &str = "confirm_sharing";
/// 確認画面の開始日時
pub const ACTION_FIND_START: &str = "confirm_start";
/// 確認画面の終了日時
pub const ACTION_FIND_END: &str = "confirm_end";
/// 確認画面の、自分の過去の備考から選ぶ
pub const ACTION_FIND_PAST_NOTES: &str = "confirm_past_notes";
/// 先に予約が入ったときに、代わりの候補を並べる画面のコールバックID
pub const CALLBACK_FIND_ALTERNATIVES: &str = "find_alternatives";
/// 予約の結果を見せる画面のコールバックID
pub const CALLBACK_FIND_RESULT: &str = "find_result";
/// 「空きを探す」画面のコールバックID
pub const CALLBACK_FIND: &str = "find";
/// 候補を予約する前の確認画面のコールバックID
pub const CALLBACK_FIND_CONFIRM: &str = "find_confirm";
