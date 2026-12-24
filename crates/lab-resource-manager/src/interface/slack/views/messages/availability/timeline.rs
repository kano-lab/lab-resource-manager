//! 空き時間帯を表す画像
//!
//! リソースを行、時間を横軸に取り、空きと予約を帯で示します。
//!
//! # 乱れないための決まり
//!
//! - 文字の幅は埋め込んだフォントで測り、収まらない名前は省き、収まらない時刻は書かない
//! - 行の高さは固定し、行数が増えたら画像を分ける
//! - 短い予約にも最小の幅を与える

use super::typeface::{self, drawable, fitted, width_of};
use crate::domain::aggregates::reservation::value_objects::Resource;
use crate::domain::common::TimePeriod;
use crate::domain::services::reservation::availability::ResourceAvailability;
use crate::infrastructure::notifier::formatter::to_zoned;
use chrono::{DateTime, Duration, Timelike, Utc};
use resvg::{tiny_skia, usvg};
use std::fmt::Write;

/// 画像の幅（描画時に`SCALE`倍する）
const WIDTH: f32 = 720.0;
const SCALE: f32 = 2.0;
const PADDING: f32 = 24.0;
/// 右端の余白。最後の目盛りの数字が半分はみ出すぶんを含む
const RIGHT_PADDING: f32 = 34.0;
const ROW_HEIGHT: f32 = 38.0;
const BAR_HEIGHT: f32 = 28.0;
const GROUP_HEADING_HEIGHT: f32 = 42.0;
/// スマートフォンで縮小されても読める大きさ
const FONT_SIZE: f32 = 22.0;
const SMALL_FONT_SIZE: f32 = 20.0;
const TITLE_FONT_SIZE: f32 = 28.0;
const MIN_LABEL_WIDTH: f32 = 60.0;
const MAX_LABEL_WIDTH: f32 = 200.0;
/// 予約の帯の最小幅
const MIN_BUSY_WIDTH: f32 = 5.0;
/// 1枚に載せる行数
const ROWS_PER_PICTURE: usize = 16;
/// 1つのメッセージに載せる画像の上限（Slackのブロック数の上限に余裕を持って収める）
const MAX_PICTURES: usize = 10;

const BACKGROUND: &str = "#fcfcfb";
const INK: &str = "#0b0b0b";
const MUTED_INK: &str = "#52514e";
const FREE: &str = "#256abf";
const BUSY: &str = "#dddcd7";
const GRID_LINE: &str = "#e1e0d9";

type RenderError = Box<dyn std::error::Error + Send + Sync>;

/// 1つのリソース
#[derive(Clone)]
struct Row {
    label: String,
    free: Vec<TimePeriod>,
    busy: Vec<TimePeriod>,
}

/// 見出しの下にまとめるリソース
#[derive(Clone)]
struct Group {
    name: String,
    rows: Vec<Row>,
}

/// 空き時間帯をPNGに描く
///
/// 行が多ければ複数枚に分ける。リソースがなければ空を返す。
///
/// # 引数
/// * `title` - 画像の見出し
/// * `availabilities` - 各リソースの空き（設定順）。`axis`より長い範囲で算出したものでもよい
/// * `axis` - 横軸に取る範囲
/// * `timezone` - 時刻表示に使うタイムゾーン名
pub fn render(
    title: &str,
    availabilities: &[ResourceAvailability],
    axis: &TimePeriod,
    timezone: Option<&str>,
) -> Result<Vec<Vec<u8>>, RenderError> {
    let pages = paginate(&groups_of(availabilities, axis));
    if pages.len() > MAX_PICTURES {
        return Err(format!("画像が{}枚になり、多すぎます", pages.len()).into());
    }

    (1..)
        .zip(&pages)
        .map(|(number, groups)| to_png(&svg(title, groups, axis, timezone, (number, pages.len()))))
        .collect()
}

fn to_png(svg: &str) -> Result<Vec<u8>, RenderError> {
    let tree = usvg::Tree::from_str(svg, typeface::svg_options())?;
    let mut pixmap = tiny_skia::Pixmap::new(
        (tree.size().width() * SCALE) as u32,
        (tree.size().height() * SCALE) as u32,
    )
    .ok_or("画像の領域を確保できませんでした")?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(SCALE, SCALE),
        &mut pixmap.as_mut(),
    );

    Ok(pixmap.encode_png()?)
}

/// サーバーごと・部屋ごとにまとめる
fn groups_of(availabilities: &[ResourceAvailability], axis: &TimePeriod) -> Vec<Group> {
    let mut groups: Vec<(Group, Vec<&str>)> = Vec::new();

    for availability in availabilities {
        let (name, label, model) = match availability.resource() {
            Resource::Gpu(gpu) => (
                gpu.server().to_string(),
                format!("GPU {}", gpu.device_number()),
                gpu.model(),
            ),
            Resource::Room { name } => ("部屋".to_string(), name.clone(), ""),
        };
        let row = Row {
            label,
            free: clip(availability.free_periods().iter(), axis),
            busy: clip(
                availability.busy_periods().iter().map(|busy| busy.period()),
                axis,
            ),
        };

        match groups.iter_mut().find(|(group, _)| group.name == name) {
            Some((group, models)) => {
                group.rows.push(row);
                models.push(model);
            }
            None => groups.push((
                Group {
                    name,
                    rows: vec![row],
                },
                vec![model],
            )),
        }
    }

    groups
        .into_iter()
        .map(|(mut group, models)| {
            if models[0].is_empty() {
                return group;
            }
            // 機種が揃っていれば見出しに1度だけ書き、混ざっていれば行ごとに書く
            if models.iter().all(|model| *model == models[0]) {
                group.name = format!("{}（{}）", group.name, models[0]);
            } else {
                for (row, model) in group.rows.iter_mut().zip(models) {
                    row.label = format!("{} {}", row.label, model);
                }
            }
            group
        })
        .collect()
}

/// 横軸の範囲に入る部分だけを取り出す
fn clip<'a>(periods: impl Iterator<Item = &'a TimePeriod>, axis: &TimePeriod) -> Vec<TimePeriod> {
    periods
        .filter_map(|period| {
            TimePeriod::new(
                period.start().max(axis.start()),
                period.end().min(axis.end()),
            )
            .ok()
        })
        .collect()
}

/// 1枚に収まる行数ごとに分ける
///
/// サーバーの途中で切れたら、次の画像で名前を繰り返す。
fn paginate(groups: &[Group]) -> Vec<Vec<Group>> {
    let mut pages: Vec<Vec<Group>> = Vec::new();
    let mut room = 0;

    for group in groups {
        let mut rest = group.rows.as_slice();
        let mut name = group.name.clone();
        while !rest.is_empty() {
            if room == 0 {
                pages.push(Vec::new());
                room = ROWS_PER_PICTURE;
            }
            let (rows, remaining) = rest.split_at(rest.len().min(room));
            if let Some(page) = pages.last_mut() {
                page.push(Group {
                    name,
                    rows: rows.to_vec(),
                });
            }
            room -= rows.len();
            rest = remaining;
            name = format!("（続き）{}", group.name);
        }
    }

    pages
}

/// 組み立て中のSVG
struct Canvas(String);

impl Canvas {
    fn rect(&mut self, (x, y): (f32, f32), (width, height): (f32, f32), radius: f32, fill: &str) {
        let _ = write!(
            self.0,
            r#"<rect x="{x:.2}" y="{y:.2}" width="{width:.2}" height="{height:.2}" rx="{radius}" fill="{fill}"/>"#
        );
    }

    fn text(&mut self, (x, y): (f32, f32), size: f32, anchor: &str, fill: &str, text: &str) {
        let escaped = text
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let _ = write!(
            self.0,
            r#"<text x="{x:.1}" y="{y:.1}" font-size="{size}" text-anchor="{anchor}" fill="{fill}">{escaped}</text>"#
        );
    }

    fn vertical_line(&mut self, x: f32, top: f32, bottom: f32) {
        let _ = write!(
            self.0,
            r#"<path d="M{x:.1} {top}V{bottom}" stroke="{GRID_LINE}" stroke-width="1.5"/>"#
        );
    }
}

/// 時刻と横位置の対応
struct Scale<'a> {
    axis: &'a TimePeriod,
    left: f32,
    width: f32,
}

impl Scale<'_> {
    fn x(&self, instant: DateTime<Utc>) -> f32 {
        let elapsed = (instant - self.axis.start()).num_seconds() as f32;
        let whole = (self.axis.end() - self.axis.start()).num_seconds() as f32;
        self.left + self.width * elapsed / whole
    }

    fn right(&self) -> f32 {
        self.left + self.width
    }
}

fn svg(
    title: &str,
    groups: &[Group],
    axis: &TimePeriod,
    timezone: Option<&str>,
    (page, pages): (usize, usize),
) -> String {
    let label_width = groups
        .iter()
        .flat_map(|group| &group.rows)
        .map(|row| width_of(&drawable(&row.label), FONT_SIZE))
        .fold(MIN_LABEL_WIDTH, f32::max)
        .min(MAX_LABEL_WIDTH);
    let left = PADDING + label_width + 16.0;
    let scale = Scale {
        axis,
        left,
        width: WIDTH - RIGHT_PADDING - left,
    };
    let mut canvas = Canvas(String::new());

    let title = fitted(title, TITLE_FONT_SIZE, WIDTH - PADDING * 2.0 - 80.0);
    canvas.text((PADDING, 46.0), TITLE_FONT_SIZE, "start", INK, &title);
    if pages > 1 {
        let number = format!("{page}/{pages}");
        canvas.text(
            (WIDTH - PADDING, 46.0),
            FONT_SIZE,
            "end",
            MUTED_INK,
            &number,
        );
    }

    let mut x = PADDING;
    for (color, meaning) in [(FREE, "空き"), (BUSY, "予約あり")] {
        canvas.rect((x, 67.0), (20.0, 20.0), 4.0, color);
        canvas.text((x + 28.0, 85.0), FONT_SIZE, "start", MUTED_INK, meaning);
        x += 56.0 + width_of(meaning, FONT_SIZE);
    }

    let top = 140.0;
    let bottom = top
        + groups
            .iter()
            .map(|group| GROUP_HEADING_HEIGHT + group.rows.len() as f32 * ROW_HEIGHT)
            .sum::<f32>();
    canvas.text((PADDING, 128.0), SMALL_FONT_SIZE, "start", MUTED_INK, "時");
    for (instant, label) in ticks(axis, timezone) {
        let x = scale.x(instant);
        canvas.text((x, 128.0), SMALL_FONT_SIZE, "middle", MUTED_INK, &label);
        canvas.vertical_line(x, top, bottom);
    }

    let mut y = top;
    for group in groups {
        // 見出しの後ろに目盛りの線が通らないよう、下地を敷く
        canvas.rect((0.0, y), (WIDTH, GROUP_HEADING_HEIGHT), 0.0, BACKGROUND);
        let name = fitted(&group.name, FONT_SIZE, WIDTH - PADDING - RIGHT_PADDING);
        canvas.text((PADDING, y + 30.0), FONT_SIZE, "start", INK, &name);
        y += GROUP_HEADING_HEIGHT;

        for row in &group.rows {
            let label = fitted(&row.label, FONT_SIZE, label_width);
            canvas.text((PADDING, y + 27.0), FONT_SIZE, "start", MUTED_INK, &label);
            draw_bars(&mut canvas, row, &scale, y, timezone);
            y += ROW_HEIGHT;
        }
    }

    let height = y + 20.0;
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{height}" font-family="{}" font-weight="500"><rect width="{WIDTH}" height="{height}" fill="{BACKGROUND}"/>{}</svg>"#,
        typeface::FAMILY,
        canvas.0
    )
}

/// 1つのリソースの帯を描く
fn draw_bars(canvas: &mut Canvas, row: &Row, scale: &Scale, y: f32, timezone: Option<&str>) {
    let top = y + (ROW_HEIGHT - BAR_HEIGHT) / 2.0;
    let baseline = y + 26.0;

    for period in &row.free {
        let (start, end) = (scale.x(period.start()), scale.x(period.end()));
        canvas.rect((start, top), (end - start, BAR_HEIGHT), 4.0, FREE);
    }

    // 両脇に下地の色を残し、隣り合う予約の境目を見せる
    for period in &row.busy {
        let width = (scale.x(period.end()) - scale.x(period.start())).max(MIN_BUSY_WIDTH);
        let start = scale.x(period.start()).min(scale.right() - width);
        canvas.rect((start, top), (width, BAR_HEIGHT), 0.0, BACKGROUND);
        canvas.rect((start + 1.0, top), (width - 2.0, BAR_HEIGHT), 2.0, BUSY);
    }

    if row.free.is_empty() {
        let text = "空きなし";
        let width = width_of(text, SMALL_FONT_SIZE) + 16.0;
        let center = (scale.left + scale.right()) / 2.0;
        // 予約の境目が文字に重ならないよう、下地を敷く
        canvas.rect((center - width / 2.0, top), (width, BAR_HEIGHT), 0.0, BUSY);
        canvas.text(
            (center, baseline),
            SMALL_FONT_SIZE,
            "middle",
            MUTED_INK,
            text,
        );
    }

    for period in &row.free {
        let (start, end) = (scale.x(period.start()), scale.x(period.end()));
        let label = free_label(period, scale.axis, timezone);
        if width_of(&label, SMALL_FONT_SIZE) + 14.0 <= end - start {
            let center = (start + end) / 2.0;
            canvas.text(
                (center, baseline),
                SMALL_FONT_SIZE,
                "middle",
                "#ffffff",
                &label,
            );
        }
    }
}

/// 空きの帯に書く時刻
///
/// 横軸の端に接する側の時刻は省く。
fn free_label(period: &TimePeriod, axis: &TimePeriod, timezone: Option<&str>) -> String {
    let first_day = to_zoned(axis.start(), timezone).date_naive();
    let moment = |instant: DateTime<Utc>| {
        let zoned = to_zoned(instant, timezone);
        let time = zoned.format("%-H:%M");
        if zoned.date_naive() == first_day {
            time.to_string()
        } else {
            format!("明日 {time}")
        }
    };

    match (period.start() <= axis.start(), period.end() >= axis.end()) {
        (true, true) if is_midnight(axis.start(), timezone) => "終日".to_string(),
        (true, true) => "ずっと空き".to_string(),
        (true, false) => format!("〜{}", moment(period.end())),
        (false, true) => format!("{}〜", moment(period.start())),
        (false, false) => format!("{}〜{}", moment(period.start()), moment(period.end())),
    }
}

fn is_midnight(instant: DateTime<Utc>, timezone: Option<&str>) -> bool {
    to_zoned(instant, timezone).num_seconds_from_midnight() == 0
}

/// 横軸の目盛り（位置と、時を表す数字）
fn ticks(axis: &TimePeriod, timezone: Option<&str>) -> Vec<(DateTime<Utc>, String)> {
    let every = match (axis.end() - axis.start()).num_hours() {
        0..=6 => 1,
        7..=12 => 2,
        _ => 3,
    };

    // UTCとの差が時間単位でない地域もあるため、15分ごとに調べて正時を拾う
    const PROBE_SECONDS: i64 = 15 * 60;
    let since_probe = axis.start().timestamp().rem_euclid(PROBE_SECONDS);
    let first = axis.start() - Duration::seconds(since_probe);
    let mut ticks = Vec::new();
    let mut instant = DateTime::from_timestamp(first.timestamp(), 0).unwrap_or(axis.start());
    while instant <= axis.end() {
        let zoned = to_zoned(instant, timezone);
        if instant >= axis.start() && zoned.minute() == 0 && zoned.hour().is_multiple_of(every) {
            // 一日の終わりは0時ではなく24時と書く
            let hour = if instant == axis.end() && zoned.hour() == 0 {
                24
            } else {
                zoned.hour()
            };
            ticks.push((instant, hour.to_string()));
        }
        instant += Duration::seconds(PROBE_SECONDS);
    }

    ticks
}

#[cfg(test)]
#[path = "timeline_tests.rs"]
mod tests;
