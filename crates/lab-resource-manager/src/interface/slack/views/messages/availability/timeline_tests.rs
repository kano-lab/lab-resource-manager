use super::*;
use crate::domain::aggregates::reservation::value_objects::Gpu;
use crate::domain::common::EmailAddress;
use crate::domain::services::reservation::availability::calculate;
use chrono::TimeZone;

const TOKYO: Option<&str> = Some("Asia/Tokyo");

/// 日本時間8月3日0:00からの経過分で表した時刻
fn at(minutes: i64) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 8, 2, 15, 0, 0).unwrap() + Duration::minutes(minutes)
}

fn period(start: i64, end: i64) -> TimePeriod {
    TimePeriod::new(at(start), at(end)).unwrap()
}

fn whole_day() -> TimePeriod {
    period(0, 1440)
}

fn gpu(server: &str, number: u32, model: &str) -> Resource {
    Resource::Gpu(Gpu::new(server.to_string(), number, model.to_string()))
}

fn room(name: &str) -> Resource {
    Resource::Room {
        name: name.to_string(),
    }
}

/// リソースごとに予約の区間を与えて空きを求める
fn availabilities(
    axis: &TimePeriod,
    resources: &[(Resource, Vec<(i64, i64)>)],
) -> Vec<ResourceAvailability> {
    resources
        .iter()
        .flat_map(|(resource, busy)| {
            let slots: Vec<_> = busy
                .iter()
                .map(|(start, end)| {
                    crate::testing::reserved_slot_of_new_one_time_reservation(
                        EmailAddress::new("sato@example.com".to_string()).unwrap(),
                        period(*start, *end),
                        vec![resource.clone()],
                        None,
                    )
                    .unwrap()
                })
                .collect();
            calculate(std::slice::from_ref(resource), axis, &slots)
        })
        .collect()
}

fn svgs(axis: &TimePeriod, resources: &[(Resource, Vec<(i64, i64)>)]) -> Vec<String> {
    let pages = paginate(&groups_of(&availabilities(axis, resources), axis));
    (1..)
        .zip(&pages)
        .map(|(page, groups)| svg("8月3日の空き", groups, axis, TOKYO, (page, pages.len())))
        .collect()
}

fn texts(group: &usvg::Group, found: &mut Vec<(String, usvg::Rect)>) {
    for node in group.children() {
        match node {
            usvg::Node::Text(text) => found.push((
                text.chunks().iter().map(|chunk| chunk.text()).collect(),
                text.abs_bounding_box(),
            )),
            usvg::Node::Group(group) => texts(group, found),
            _ => {}
        }
    }
}

/// 実際に組版した結果で、文字が画像に収まり、互いに重ならないことを確かめる
fn assert_tidy(svg: &str) {
    let tree = usvg::Tree::from_str(svg, typeface::svg_options()).unwrap();
    let mut found = Vec::new();
    texts(tree.root(), &mut found);
    assert!(!found.is_empty(), "文字が描かれていない");

    for (index, (text, bounds)) in found.iter().enumerate() {
        assert!(
            bounds.left() >= 0.0
                && bounds.top() >= 0.0
                && bounds.right() <= tree.size().width()
                && bounds.bottom() <= tree.size().height(),
            "画像からはみ出している: {text}"
        );
        for (other, other_bounds) in &found[index + 1..] {
            // 境界の高さは字面より大きいため、縦は中央どうしの距離で比べる
            let distance =
                (bounds.top() + bounds.bottom() - other_bounds.top() - other_bounds.bottom()).abs()
                    / 2.0;
            assert!(
                bounds.left() >= other_bounds.right()
                    || other_bounds.left() >= bounds.right()
                    || distance >= 22.0,
                "文字が重なっている: {text} / {other}"
            );
        }
    }
}

/// 再現できる擬似乱数（xorshift）
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % limit as u64) as usize
    }

    fn word(&mut self, longest: usize) -> String {
        let letters: Vec<char> = "abcWM-_. 0189あ漢字室（）ｱ<&\"🍵é".chars().collect();
        (0..=self.below(longest))
            .map(|_| letters[self.below(letters.len())])
            .collect()
    }
}

#[test]
fn text_never_overflows_or_overlaps_whatever_is_drawn() {
    let mut random = Random(88_172_645_463_325_252);

    for _ in 0..80 {
        let start = random.below(1439) as i64;
        let axis = match random.below(3) {
            0 => whole_day(),
            1 => period(start, 1440),
            _ => period(start, start + 1440),
        };
        let mut resources = Vec::new();
        for _ in 0..=random.below(3) {
            let (server, model) = (random.word(60), random.word(20));
            for number in 0..=random.below(10) {
                let resource = if random.below(5) == 0 {
                    room(&random.word(40))
                } else {
                    gpu(&server, number as u32, &model)
                };
                let busy = (0..random.below(10))
                    .map(|_| {
                        let start = random.below(2800) as i64;
                        (start, start + 5 + random.below(600) as i64)
                    })
                    .collect();
                resources.push((resource, busy));
            }
        }

        for svg in svgs(&axis, &resources) {
            assert_tidy(&svg);
        }
    }
}

#[test]
fn each_free_period_carries_the_times_that_matter() {
    let svg = &svgs(
        &whole_day(),
        &[
            (gpu("s", 0, "A100"), vec![(780, 1020)]),
            (gpu("s", 1, "A100"), vec![]),
            (gpu("s", 2, "A100"), vec![(0, 1440)]),
            (gpu("s", 3, "A100"), vec![(0, 540), (900, 1440)]),
        ],
    )[0];

    for expected in [
        "〜13:00",
        "17:00〜",
        "終日",
        "空きなし",
        "9:00〜15:00",
        ">24<",
    ] {
        assert!(svg.contains(expected), "{expected}がない: {svg}");
    }
}

#[test]
fn a_time_past_midnight_says_it_is_tomorrow() {
    // 20:00から翌日の20:00まで
    let svg = &svgs(
        &period(1200, 2640),
        &[(gpu("s", 0, "A100"), vec![(1980, 2100)])],
    )[0];

    assert!(svg.contains("〜明日 9:00"), "{svg}");
}

#[test]
fn a_short_time_that_does_not_fit_is_left_out() {
    let svg = &svgs(
        &whole_day(),
        &[(gpu("s", 0, "A100"), vec![(0, 600), (615, 1440)])],
    )[0];

    assert!(!svg.contains("10:00"), "{svg}");
}

#[test]
fn a_shared_model_is_written_once_and_mixed_models_on_each_row() {
    let shared = &svgs(
        &whole_day(),
        &[(gpu("s", 0, "A100"), vec![]), (gpu("s", 1, "A100"), vec![])],
    )[0];
    let mixed = &svgs(
        &whole_day(),
        &[(gpu("s", 0, "A100"), vec![]), (gpu("s", 1, "H100"), vec![])],
    )[0];

    assert_eq!(shared.matches("A100").count(), 1, "{shared}");
    assert!(mixed.contains("GPU 0 A100") && mixed.contains("GPU 1 H100"));
}

#[test]
fn many_resources_are_split_into_pictures_without_losing_any() {
    let resources: Vec<_> = (0..40)
        .map(|number| (gpu("dense", number, "A100"), vec![]))
        .collect();

    let svgs = svgs(&whole_day(), &resources);

    assert_eq!(svgs.len(), 3);
    assert_eq!(
        svgs.iter()
            .map(|svg| svg.matches(">GPU ").count())
            .sum::<usize>(),
        40
    );
    assert!(svgs[1].contains("（続き）dense"));
}

#[test]
fn the_picture_is_a_png_at_twice_the_size() {
    let axis = whole_day();
    let pictures = render(
        "8月3日の空き",
        &availabilities(&axis, &[(room("会議室A"), vec![(600, 690)])]),
        &axis,
        TOKYO,
    )
    .unwrap();

    assert!(pictures[0].starts_with(b"\x89PNG\r\n"));
    assert_eq!(
        u32::from_be_bytes(pictures[0][16..20].try_into().unwrap()),
        1440
    );
}

#[test]
fn no_resources_make_no_picture() {
    assert!(render("", &[], &whole_day(), TOKYO).unwrap().is_empty());
}
