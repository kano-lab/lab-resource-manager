//! 譲ってよい予約から、重なった時間を譲る

use super::{Reservation, ReservationStatus, Schedule};
use crate::domain::aggregates::reservation::errors::ReservationError;
use crate::domain::aggregates::reservation::recurring::ExceptionChange;
use crate::domain::aggregates::reservation::value_objects::OccurrenceKey;
use crate::domain::common::TimePeriod;

/// 予約枠が譲った時間と、譲ったあとに残った時間
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YieldedTime {
    original: TimePeriod,
    remaining: Option<TimePeriod>,
}

impl YieldedTime {
    /// 譲る前の予約枠の期間
    pub fn original(&self) -> &TimePeriod {
        &self.original
    }

    /// 譲ったあとに残った期間（すべて譲ったなら`None`）
    pub fn remaining(&self) -> Option<&TimePeriod> {
        self.remaining.as_ref()
    }
}

impl Reservation {
    /// 譲ってよい予約枠から、`taken`と重なる時間を譲る
    ///
    /// 誰が譲らせるかは問わない。譲ってよいと決めたのは予約者自身だからである。
    /// 残すのは、重なりより前の部分があればそれ、無ければ後ろの部分である。
    /// 予約枠を2つに分けないのは、予約枠が予約の中の1つの回だからである。
    /// 何も残らなければ予約枠をキャンセルする（単発予約なら予約もキャンセル済みになる）。
    ///
    /// # Errors
    /// - 譲ってよい予約でない場合、`ReservationError::NotYieldable`
    /// - キャンセル済みの場合、`ReservationError::AlreadyCancelled`
    /// - 予約枠が無い場合、`ReservationError::NoSuchSlot`
    pub fn yield_slot(
        &mut self,
        key: &OccurrenceKey,
        taken: &TimePeriod,
    ) -> Result<YieldedTime, ReservationError> {
        if !self.sharing.yields_to_others() {
            return Err(ReservationError::NotYieldable);
        }
        if self.status == ReservationStatus::Cancelled {
            return Err(ReservationError::AlreadyCancelled);
        }
        let slot = self.require_slot(key)?;
        let original = slot.time_period().clone();
        if !original.overlaps_with(taken) {
            return Ok(YieldedTime {
                remaining: Some(original.clone()),
                original,
            });
        }
        let remaining = remaining_after(&original, taken);
        let notes = slot.notes().cloned();
        match (&mut self.schedule, key, &remaining) {
            (Schedule::Recurring(recurring), OccurrenceKey::At(start), Some(period)) => {
                recurring.set_exception(
                    *start,
                    ExceptionChange::Changed {
                        time_period: period.clone(),
                        notes,
                    },
                );
            }
            (Schedule::Recurring(recurring), OccurrenceKey::At(start), None) => {
                recurring.set_exception(*start, ExceptionChange::Cancelled);
            }
            (Schedule::OneTime(current), _, Some(period)) => *current = period.clone(),
            (_, _, None) => self.status = ReservationStatus::Cancelled,
            _ => return Err(ReservationError::NoSuchSlot(key.clone())),
        }
        Ok(YieldedTime {
            original,
            remaining,
        })
    }
}

/// 重なりを除いて残す期間（前があれば前、無ければ後ろ）
fn remaining_after(original: &TimePeriod, taken: &TimePeriod) -> Option<TimePeriod> {
    TimePeriod::new(original.start(), taken.start().min(original.end()))
        .ok()
        .or_else(|| TimePeriod::new(taken.end().max(original.start()), original.end()).ok())
}

#[cfg(test)]
#[path = "entity_yielding_tests.rs"]
mod tests;
