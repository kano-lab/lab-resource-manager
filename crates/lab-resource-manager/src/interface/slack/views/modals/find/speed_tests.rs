//! 候補を探して画面を組み立てる速さの見張り
//!
//! 目標は、Slackから操作が届いてから書き換えた画面を送り出すまで 10ms 以内（99%）。
//! ここでは研究室の規模（GPU 22台、予約枠 約500件）の作り物のデータで、探す処理と
//! 画面の組み立てを合わせて測る。CIのマシンは遅く揺れも大きく、テストは最適化なしで
//! 動くので、目標の10倍の 100ms を上限にして、桁が変わるような遅くなり方だけを捕まえる。

use super::candidates::Found;
use super::form::{Amount, FindForm, FindQuery};
use super::view;
use crate::domain::aggregates::reservation::value_objects::Sharing;
use crate::domain::common::{EmailAddress, TimePeriod};
use crate::domain::read_models::ReservedSlotView;
use crate::domain::services::reservation::find_candidates;
use crate::infrastructure::config::ResourceConfig;
use crate::infrastructure::config::resource_config::{DeviceConfig, NvlinkConfig, ServerConfig};
use chrono::{DateTime, Duration, TimeZone, Utc};
use std::time::Instant;

/// 最適化なしのテストでの上限（目標 10ms の10倍）
const LIMIT_MS: u128 = 100;

/// 4台のサーバーに GPU 22台（8, 8, 4, 2）
fn lab() -> ResourceConfig {
    let server = |name: &str, devices: u32| ServerConfig {
        name: name.to_string(),
        devices: (0..devices)
            .map(|id| DeviceConfig {
                id,
                model: "A100".to_string(),
                memory_gb: Some(80),
            })
            .collect(),
        notifications: Vec::new(),
        nvlink: vec![NvlinkConfig {
            devices: (0..devices.min(4)).collect(),
        }],
    };
    ResourceConfig {
        servers: vec![
            server("s0", 8),
            server("s1", 8),
            server("s2", 4),
            server("s3", 2),
        ],
        rooms: Vec::new(),
    }
}

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 8, 3, 0, 0, 0).unwrap()
}

/// 2週間に散らばる約500件の予約枠（4件に1件は譲渡可）
fn slots(config: &ResourceConfig) -> Vec<ReservedSlotView> {
    let catalog = config.catalog().unwrap();
    let gpus: Vec<_> = catalog.resources().to_vec();
    (0..500i64)
        .map(|i| {
            let start = now() + Duration::minutes((i * 41) % (60 * 24 * 14));
            let gpu = gpus[(i as usize * 7) % gpus.len()].clone();
            let sharing = if i % 4 == 0 {
                Sharing::Yieldable
            } else {
                Sharing::Exclusive
            };
            crate::testing::reserved_slot_of_new_one_time_reservation(
                EmailAddress::new("someone@example.com".to_string()).unwrap(),
                TimePeriod::new(start, start + Duration::hours(1 + i % 12)).unwrap(),
                vec![gpu],
                None,
            )
            .unwrap()
            .with_sharing(sharing)
        })
        .collect()
}

#[test]
fn finding_and_drawing_candidates_stays_fast() {
    let config = lab();
    let catalog = config.catalog().unwrap();
    let slots = slots(&config);
    let forms = [
        FindForm {
            amount: Amount::Gpus(4),
            ..FindForm::default()
        },
        FindForm {
            amount: Amount::MemoryGb(320),
            nvlink_required: true,
            length_minutes: Some(4320),
            ..FindForm::default()
        },
    ];

    for form in forms {
        let mut elapsed: Vec<u128> = (0..30)
            .map(|_| {
                let started = Instant::now();
                let FindQuery::Gpus {
                    requirement,
                    length,
                    starts,
                    ..
                } = form.query(now()).unwrap()
                else {
                    panic!("GPU を探す");
                };
                let candidates = find_candidates(&requirement, length, &starts, &catalog, &slots);
                let _view = view::build(
                    &form,
                    &Found::Candidates(candidates, Default::default()),
                    &config,
                    now(),
                );
                started.elapsed().as_millis()
            })
            .collect();
        elapsed.sort_unstable();
        let worst = elapsed[elapsed.len() - 1];
        assert!(
            worst < LIMIT_MS,
            "{form:?}: 最も遅い回が {worst}ms（上限 {LIMIT_MS}ms）"
        );
    }
}
