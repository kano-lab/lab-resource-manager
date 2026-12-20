//! 通知フォーマット設定
//!
//! 通知メッセージのテンプレートとフォーマットスタイルを定義します。

use serde::Deserialize;

/// メッセージテンプレート設定
///
/// 通知の種類（予約の作成・変更・キャンセル、定期予約の予約枠1つの変更・キャンセル、競合）ごとの
/// メッセージテンプレートを定義。
/// プレースホルダー: `{user}`, `{resource}`, `{time}`, `{notes}`, `{resource_label}`
/// （定期予約のテンプレートでは加えて`{recurrence}`）
#[derive(Debug, Deserialize, Clone, PartialEq, Eq, Hash, Default)]
pub struct TemplateConfig {
    /// 単発予約の作成時のテンプレート
    #[serde(default)]
    pub created: Option<String>,

    /// 単発予約の変更時のテンプレート
    #[serde(default)]
    pub updated: Option<String>,

    /// 単発予約を今で終了したときのテンプレート
    ///
    /// 未設定なら、`updated`を設定していればそれを、していなければ既定のテンプレートを使う
    /// （`updated`を設定している環境で、今で終了の見え方を変えないため）。
    #[serde(default)]
    pub ended_early: Option<String>,

    /// 単発予約のキャンセル時のテンプレート
    ///
    /// 以前の設定キー`deleted`も受け付ける。
    #[serde(default, alias = "deleted")]
    pub cancelled: Option<String>,

    /// 予約競合時のテンプレート（`{user}`/`{time}`/`{resource}`等は競合した既存の予約枠の情報）
    #[serde(default)]
    pub conflict: Option<String>,

    /// 複数競合時に各競合をリスト表示するテンプレート（見出しなし）
    /// `conflict`と異なり、このテンプレートは複数の競合があるときのみ使われる。
    /// `{user}`/`{time}`/`{resource}`等は各競合の既存予約の情報。
    #[serde(default)]
    pub conflict_item: Option<String>,

    /// 定期予約作成時のテンプレート
    ///
    /// 定期予約のテンプレートでは`{recurrence}`（繰り返しの規則）も使える。
    /// `{time}`は初回の予約枠の期間。
    #[serde(default)]
    pub recurring_created: Option<String>,

    /// 定期予約変更時のテンプレート（複数の予約枠に及ぶ変更）
    #[serde(default)]
    pub recurring_updated: Option<String>,

    /// 定期予約キャンセル時のテンプレート
    #[serde(default)]
    pub recurring_cancelled: Option<String>,

    /// 定期予約の予約枠が1つだけ変更されたときのテンプレート
    #[serde(default)]
    pub slot_updated: Option<String>,

    /// 定期予約の予約枠を1つ今で終了したときのテンプレート
    ///
    /// 未設定なら、`slot_updated`を設定していればそれを、していなければ既定のテンプレートを使う。
    #[serde(default)]
    pub slot_ended_early: Option<String>,

    /// 定期予約の予約枠が1つだけキャンセルされたときのテンプレート
    #[serde(default)]
    pub slot_cancelled: Option<String>,
}

/// リソース表示スタイル
#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "snake_case")]
pub enum ResourceStyle {
    /// フル表示: "Thalys / A100 80GB PCIe / GPU:0"
    #[default]
    Full,
    /// コンパクト表示: "Thalys 0,1,2"
    Compact,
    /// サーバー名のみ: "Thalys"
    ServerOnly,
}

/// 時刻表示スタイル
#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "snake_case")]
pub enum TimeStyle {
    /// フル表示: "2024-01-15 19:00 - 2024-01-15 21:00 (Asia/Tokyo)"
    #[default]
    Full,
    /// スマート表示: 同日なら終了日省略 "1/15 19:00 - 21:00"
    Smart,
    /// 相対表示: "今日 19:00 - 21:00", "明日 10:00 - 12:00"
    Relative,
}

/// 日付フォーマット
#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "snake_case")]
pub enum DateFormat {
    /// ISO形式: "2024-01-15"
    #[default]
    Ymd,
    /// 月/日: "1/15"
    Md,
    /// 日本語: "1月15日"
    MdJapanese,
}

/// フォーマット設定
#[derive(Debug, Deserialize, Clone, PartialEq, Eq, Hash, Default)]
pub struct FormatConfig {
    /// リソース表示スタイル
    #[serde(default)]
    pub resource_style: ResourceStyle,

    /// 時刻表示スタイル
    #[serde(default)]
    pub time_style: TimeStyle,

    /// 日付フォーマット
    #[serde(default)]
    pub date_format: DateFormat,
}

/// 通知カスタマイズ設定（統合）
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct NotificationCustomization {
    /// メッセージテンプレート
    pub templates: TemplateConfig,

    /// フォーマット設定
    pub format: FormatConfig,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resource_style_default() {
        let style: ResourceStyle = Default::default();
        assert_eq!(style, ResourceStyle::Full);
    }

    #[test]
    fn test_time_style_default() {
        let style: TimeStyle = Default::default();
        assert_eq!(style, TimeStyle::Full);
    }

    #[test]
    fn test_date_format_default() {
        let format: DateFormat = Default::default();
        assert_eq!(format, DateFormat::Ymd);
    }

    #[test]
    fn test_template_config_default() {
        let config: TemplateConfig = Default::default();
        assert!(config.created.is_none());
        assert!(config.updated.is_none());
        assert!(config.cancelled.is_none());
        assert!(config.conflict.is_none());
        assert!(config.conflict_item.is_none());
        assert!(config.recurring_created.is_none());
        assert!(config.recurring_updated.is_none());
        assert!(config.recurring_cancelled.is_none());
        assert!(config.slot_updated.is_none());
        assert!(config.slot_cancelled.is_none());
    }

    #[test]
    fn test_deserialize_resource_style() {
        #[derive(Deserialize)]
        struct Test {
            style: ResourceStyle,
        }

        let toml = r#"style = "compact""#;
        let test: Test = toml::from_str(toml).unwrap();
        assert_eq!(test.style, ResourceStyle::Compact);

        let toml = r#"style = "server_only""#;
        let test: Test = toml::from_str(toml).unwrap();
        assert_eq!(test.style, ResourceStyle::ServerOnly);
    }

    #[test]
    fn test_deserialize_time_style() {
        #[derive(Deserialize)]
        struct Test {
            style: TimeStyle,
        }

        let toml = r#"style = "smart""#;
        let test: Test = toml::from_str(toml).unwrap();
        assert_eq!(test.style, TimeStyle::Smart);

        let toml = r#"style = "relative""#;
        let test: Test = toml::from_str(toml).unwrap();
        assert_eq!(test.style, TimeStyle::Relative);
    }

    #[test]
    fn test_deserialize_date_format() {
        #[derive(Deserialize)]
        struct Test {
            format: DateFormat,
        }

        let toml = r#"format = "md""#;
        let test: Test = toml::from_str(toml).unwrap();
        assert_eq!(test.format, DateFormat::Md);

        let toml = r#"format = "md_japanese""#;
        let test: Test = toml::from_str(toml).unwrap();
        assert_eq!(test.format, DateFormat::MdJapanese);
    }
}
