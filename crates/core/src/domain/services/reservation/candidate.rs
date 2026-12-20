//! 予約の候補と、探し方

use super::candidate_devices::device_numbers;
use crate::domain::aggregates::reservation::ReservedSlotId;
use crate::domain::aggregates::reservation::value_objects::{Resource, ResourceCatalog};
use crate::domain::common::{EmailAddress, TimePeriod};
use crate::domain::read_models::ReservedSlotView;

/// 候補が時間を譲ってもらう、譲渡可の予約枠
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YieldingSlot {
    slot_id: ReservedSlotId,
    holder_email: EmailAddress,
    resources: Vec<Resource>,
    overlap: TimePeriod,
}

impl YieldingSlot {
    /// 譲ってもらう予約枠
    pub fn slot_id(&self) -> &ReservedSlotId {
        &self.slot_id
    }

    /// その予約者
    pub fn holder_email(&self) -> &EmailAddress {
        &self.holder_email
    }

    /// 候補と重なるリソース
    pub fn resources(&self) -> &[Resource] {
        &self.resources
    }

    /// 譲ってもらう時間（候補と重なる部分）
    pub fn overlap(&self) -> &TimePeriod {
        &self.overlap
    }
}

/// 候補の探し方
#[derive(Debug, Clone, Copy, Default)]
pub struct SearchOptions<'a> {
    /// 選んでよいリソース（利用者が個別に選んだとき）。`None`ならすべて
    pub among: Option<&'a [Resource]>,
    /// 譲渡可の予約と重なる候補を出さない
    pub avoid_yieldable: bool,
    /// 部屋の利用人数。定員がこれ以上の部屋（定員が分からない部屋を含む）だけを出す
    pub people: Option<u32>,
}

/// 予約の候補: 1台のサーバーの、条件を満たすデバイスと期間
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    resources: Vec<Resource>,
    period: TimePeriod,
    yields: Vec<YieldingSlot>,
    nvlink_connected: bool,
}

impl Candidate {
    /// 押さえるデバイス（デバイス番号の順）
    pub fn resources(&self) -> &[Resource] {
        &self.resources
    }

    /// 押さえる期間
    pub fn period(&self) -> &TimePeriod {
        &self.period
    }

    /// 譲渡可の予約から時間を譲ってもらう候補か
    ///
    /// 予約すると、重なった譲渡可の予約は時間を譲る。同じ開始時刻なら、
    /// 譲ってもらわずに済む組を先に選ぶ。
    pub fn takes_yieldable(&self) -> bool {
        !self.yields.is_empty()
    }

    /// 時間を譲ってもらう予約枠（開始の早い順）
    pub fn yields(&self) -> &[YieldingSlot] {
        &self.yields
    }

    /// 2台以上の GPU が NVLink で互いにつながっているか
    pub fn is_nvlink_connected(&self) -> bool {
        self.nvlink_connected
    }

    /// デバイスのあるサーバー
    pub fn server(&self) -> &str {
        match &self.resources[0] {
            Resource::Gpu(gpu) => gpu.server(),
            Resource::Room { name } => name,
        }
    }
}

impl Candidate {
    pub(super) fn new(
        resources: Vec<Resource>,
        period: TimePeriod,
        yields: Vec<YieldingSlot>,
        catalog: &ResourceCatalog,
    ) -> Self {
        let numbers = device_numbers(&resources);
        let nvlink_connected = numbers.len() > 1
            && match &resources[0] {
                Resource::Gpu(gpu) => catalog.are_nvlink_connected(gpu.server(), &numbers),
                Resource::Room { .. } => false,
            };
        Self {
            resources,
            period,
            yields,
            nvlink_connected,
        }
    }
}

/// 候補のリソースと期間に重なる、譲渡可の予約枠（開始の早い順）
pub(super) fn yielding_slots(
    resources: &[Resource],
    period: &TimePeriod,
    slots: &[ReservedSlotView],
) -> Vec<YieldingSlot> {
    let mut yields: Vec<YieldingSlot> = slots
        .iter()
        .filter(|slot| slot.sharing().yields_to_others())
        .filter_map(|slot| {
            let overlap = TimePeriod::new(
                slot.time_period().start().max(period.start()),
                slot.time_period().end().min(period.end()),
            )
            .ok()?;
            let held: Vec<Resource> = resources
                .iter()
                .filter(|resource| slot.resources().iter().any(|r| r.conflicts_with(resource)))
                .cloned()
                .collect();
            (!held.is_empty()).then(|| YieldingSlot {
                slot_id: slot.id().clone(),
                holder_email: slot.holder_email().clone(),
                resources: held,
                overlap,
            })
        })
        .collect();
    yields.sort_by_key(|y| y.overlap.start());
    yields
}
