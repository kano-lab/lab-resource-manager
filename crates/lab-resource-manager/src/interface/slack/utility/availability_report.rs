//! 空き状況の問い合わせとメッセージ組み立て
//!
//! `/free`コマンドと、その応答に置いたボタンの両方から使います。
//! どちらの入口から来ても同じ見え方になるよう、調べる範囲と表示の組み立てを1箇所に置きます。

use crate::domain::common::EmailAddress;
use crate::domain::common::TimePeriod;
use crate::domain::ports::repositories::{
    IdentityLinkRepository, ReservationRepository, ReservedSlotQuery,
};
use crate::domain::services::reservation::availability::{AvailabilityState, ResourceAvailability};
use crate::infrastructure::config::ResourceConfig;
use crate::infrastructure::notifier::formatter::{start_of_day, to_zoned};
use crate::interface::slack::app::SlackApp;
use crate::interface::slack::slack_client::pictures;
use crate::interface::slack::utility::user_resolver;
use crate::interface::slack::views::messages::availability as availability_message;
use crate::interface::slack::views::messages::availability::days::{self, DayOption};
use crate::interface::slack::views::messages::availability::{day, timeline};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use slack_morphism::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;
use tracing::warn;

/// 空きを調べる範囲の長さ
///
/// いまの状態を答えるだけなら現在時刻だけで足りるが、「いつまで空いているか」
/// 「ふさがっているものはいつ空くか」を伝えるには先の予約も要る。
/// 選べる日の範囲もこれに従う。データのない日を選ばせないため。
pub const LOOKAHEAD_DAYS: i64 = 7;

/// いまの空きを画像に描く長さ
const PICTURE_HOURS: i64 = 24;
/// 画像を待つ上限。超えたら文字だけで答える
const PICTURE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(8);

/// 空き状況の応答
pub struct AvailabilityReport {
    /// 画像つきの内容。画像を用意できなければ`None`
    pub with_pictures: Option<SlackMessageContent>,
    /// 文字だけの内容
    pub text_only: SlackMessageContent,
}

impl AvailabilityReport {
    /// 文字だけの応答
    pub fn text(content: SlackMessageContent) -> Self {
        Self {
            with_pictures: None,
            text_only: content,
        }
    }

    /// 画像があれば、それを載せた内容も組み立てる
    fn compose(
        pictures: &[SlackFileId],
        build: impl Fn(&[SlackFileId]) -> SlackMessageContent,
    ) -> Self {
        Self {
            with_pictures: (!pictures.is_empty()).then(|| build(pictures)),
            text_only: build(&[]),
        }
    }
}

/// いまの空き状況メッセージを組み立てる
pub async fn now_view<R>(
    app: &SlackApp<R>,
) -> Result<AvailabilityReport, Box<dyn std::error::Error + Send + Sync>>
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let now = Utc::now();
    let timezone = display_timezone(app.resource_config());
    let window = TimePeriod::new(now, now + Duration::days(LOOKAHEAD_DAYS))?;

    let availabilities = availabilities_in(app, &window).await?;
    let title = format!(
        "{} から{}時間の空き",
        to_zoned(now, timezone.as_deref()).format("%-m月%-d日 %H:%M"),
        PICTURE_HOURS
    );
    let axis = TimePeriod::new(now, now + Duration::hours(PICTURE_HOURS))?;
    let (holder_displays, pictures) = tokio::join!(
        resolve_holder_displays(&availabilities, now, &app.repositories().identity_link),
        upload_timeline(app, title, &availabilities, axis, timezone.clone()),
    );
    let day_options = day_options(now, timezone.as_deref());

    Ok(AvailabilityReport::compose(&pictures, |pictures| {
        availability_message::build(
            &availabilities,
            now,
            timezone.as_deref(),
            &holder_displays,
            &day_options,
            pictures,
        )
    }))
}

/// ある一日の空き時間帯メッセージを組み立てる
///
/// 今日を指定した場合、過ぎた時間は範囲に含めない。
pub async fn day_view<R>(
    app: &SlackApp<R>,
    date: NaiveDate,
) -> Result<AvailabilityReport, Box<dyn std::error::Error + Send + Sync>>
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let now = Utc::now();
    let timezone = display_timezone(app.resource_config());
    let window = day_window(date, now, timezone.as_deref())
        .ok_or_else(|| format!("{}の範囲を求められませんでした", date))?;

    let availabilities = availabilities_in(app, &window).await?;

    let today = today_in(now, timezone.as_deref());
    let pictures = upload_timeline(
        app,
        day::heading(date, today),
        &availabilities,
        window.clone(),
        timezone.clone(),
    )
    .await;
    let day_options = day_options(now, timezone.as_deref());

    Ok(AvailabilityReport::compose(&pictures, |pictures| {
        day::build(
            &availabilities,
            &window,
            date,
            today,
            &day_options,
            timezone.as_deref(),
            pictures,
        )
    }))
}

/// 空き時間帯の画像を描いてアップロードする
///
/// 画像は補助なので、失敗しても応答は止めず、空を返して文字だけで答えさせる。
async fn upload_timeline<R>(
    app: &SlackApp<R>,
    title: String,
    availabilities: &[ResourceAvailability],
    axis: TimePeriod,
    timezone: Option<String>,
) -> Vec<SlackFileId>
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    let availabilities = availabilities.to_vec();
    let work = async {
        let alt_text = title.clone();
        // 描画はCPUを使い続けるため、他の処理を待たせない場所で行う
        let rendered = tokio::task::spawn_blocking(move || {
            timeline::render(&title, &availabilities, &axis, timezone.as_deref())
        })
        .await??;
        if rendered.is_empty() {
            return Ok(Vec::new());
        }

        pictures::upload(
            app.slack_client(),
            app.bot_token(),
            app.http_client(),
            rendered,
            &alt_text,
        )
        .await
    };

    match tokio::time::timeout(PICTURE_TIMEOUT, work).await {
        Ok(Ok(files)) => {
            pictures::delete_later(
                Arc::clone(app.slack_client()),
                app.bot_token().clone(),
                files.clone(),
            );
            files
        }
        Ok(Err(e)) => {
            warn!(error = %e, "no availability picture; answering in text (does the app have files:write?)");
            Vec::new()
        }
        Err(_) => {
            warn!("the availability picture took too long; answering in text");
            Vec::new()
        }
    }
}

/// 指定した範囲における全リソースの空き
pub async fn availabilities_in<R>(
    app: &SlackApp<R>,
    window: &TimePeriod,
) -> Result<Vec<ResourceAvailability>, Box<dyn std::error::Error + Send + Sync>>
where
    R: ReservationRepository + ReservedSlotQuery + Send + Sync + 'static,
{
    Ok(app
        .usecases()
        .check_resource_availability
        .execute(window)
        .await?)
}

/// 選べる日の一覧（今日から先読みの長さぶん）
pub fn day_options(now: DateTime<Utc>, timezone: Option<&str>) -> Vec<DayOption> {
    days::options_from(today_in(now, timezone), LOOKAHEAD_DAYS as usize)
}

/// 表示タイムゾーンでの今日
pub fn today_in(now: DateTime<Utc>, timezone: Option<&str>) -> NaiveDate {
    to_zoned(now, timezone).date_naive()
}

/// ある一日の範囲
///
/// 今日であれば現在時刻から始める。過ぎた時間の空きを見せても選べない。
fn day_window(date: NaiveDate, now: DateTime<Utc>, timezone: Option<&str>) -> Option<TimePeriod> {
    let start = start_of_day(date, timezone)?.max(now);
    let end = start_of_day(date.succ_opt()?, timezone)?;

    TimePeriod::new(start, end).ok()
}

/// いま使用中の予約について、予約者の表示名を解決する
///
/// 解決できなかった予約者は結果に含めない（ビューがメールアドレスで表示する）。
pub async fn resolve_holder_displays(
    availabilities: &[ResourceAvailability],
    now: DateTime<Utc>,
    identity_repo: &Arc<dyn IdentityLinkRepository>,
) -> HashMap<EmailAddress, String> {
    let mut holders: Vec<EmailAddress> = Vec::new();

    for availability in availabilities {
        if let AvailabilityState::Busy(busy) = availability.state_at(now)
            && !holders.contains(busy.holder_email())
        {
            holders.push(busy.holder_email().clone());
        }
    }

    let mut displays = HashMap::with_capacity(holders.len());
    for holder in holders {
        let display = user_resolver::resolve_display_name(&holder, identity_repo).await;
        displays.insert(holder, display);
    }

    displays
}

/// 表示に使うタイムゾーン
///
/// リソースをまたいで一覧するため、リソースごとの設定ではなく設定全体で
/// ひとつに決める。どこにも指定がなければボットのローカル時刻で表示される。
pub fn display_timezone(config: &ResourceConfig) -> Option<String> {
    config
        .servers
        .iter()
        .flat_map(|server| &server.notifications)
        .chain(config.rooms.iter().flat_map(|room| &room.notifications))
        .find_map(|notification| notification.timezone())
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::config::{
        DeviceConfig, NotificationConfig, RoomConfig, ServerConfig,
    };
    use chrono::TimeZone;

    const TOKYO: Option<&str> = Some("Asia/Tokyo");

    fn slack_notification(timezone: Option<&str>) -> NotificationConfig {
        NotificationConfig::Slack {
            bot_token: "xoxb-test".to_string(),
            channel_id: "C0TEST".to_string(),
            timezone: timezone.map(str::to_string),
            templates: None,
            format: None,
        }
    }

    fn config(
        server_notifications: Vec<NotificationConfig>,
        room_notifications: Vec<NotificationConfig>,
    ) -> ResourceConfig {
        ResourceConfig {
            servers: vec![ServerConfig {
                name: "gpu-server-1".to_string(),
                devices: vec![DeviceConfig {
                    id: 0,
                    model: "A100 80GB PCIe".to_string(),
                    memory_gb: None,
                }],
                notifications: server_notifications,
                nvlink: Vec::new(),
            }],
            rooms: vec![RoomConfig {
                name: "Meeting Room A".to_string(),
                notifications: room_notifications,
                capacity: None,
            }],
        }
    }

    /// 日本時間8月2日14:00
    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 8, 2, 5, 0, 0).unwrap()
    }

    fn date(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 8, day).unwrap()
    }

    #[test]
    fn the_timezone_comes_from_the_configuration() {
        let config = config(vec![slack_notification(Some("Asia/Tokyo"))], vec![]);

        assert_eq!(display_timezone(&config), Some("Asia/Tokyo".to_string()));
    }

    #[test]
    fn a_timezone_set_only_on_a_room_still_applies() {
        let config = config(
            vec![slack_notification(None)],
            vec![slack_notification(Some("Asia/Tokyo"))],
        );

        assert_eq!(
            display_timezone(&config),
            Some("Asia/Tokyo".to_string()),
            "一覧はリソースをまたぐので、どこに書かれていても拾う"
        );
    }

    #[test]
    fn no_timezone_anywhere_falls_back_to_the_local_clock() {
        let config = config(vec![slack_notification(None)], vec![]);

        assert_eq!(display_timezone(&config), None);
    }

    #[test]
    fn today_is_read_in_the_display_timezone() {
        assert_eq!(
            today_in(now(), TOKYO),
            date(2),
            "UTCでは8月2日5時、日本時間では同じ日の14時"
        );
    }

    #[test]
    fn a_future_day_covers_that_whole_day() {
        let window = day_window(date(3), now(), TOKYO).unwrap();

        assert_eq!(
            to_zoned(window.start(), TOKYO)
                .format("%m-%d %H:%M")
                .to_string(),
            "08-03 00:00"
        );
        assert_eq!(
            to_zoned(window.end(), TOKYO)
                .format("%m-%d %H:%M")
                .to_string(),
            "08-04 00:00"
        );
    }

    #[test]
    fn today_starts_from_now_instead_of_midnight() {
        let window = day_window(date(2), now(), TOKYO).unwrap();

        assert_eq!(
            window.start(),
            now(),
            "過ぎた時間の空きを見せても選びようがない"
        );
    }

    #[test]
    fn the_selectable_days_start_from_today() {
        let options = day_options(now(), TOKYO);

        assert_eq!(options.len(), LOOKAHEAD_DAYS as usize);
        assert_eq!(options[0].date, date(2));
        assert_eq!(
            options.last().unwrap().date,
            date(8),
            "調べる範囲より先の日は選ばせない"
        );
    }
}
