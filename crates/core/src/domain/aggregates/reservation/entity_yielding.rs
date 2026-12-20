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
    split_off: Option<TimePeriod>,
}

impl YieldedTime {
    /// 譲る前の予約枠の期間
    pub fn original(&self) -> &TimePeriod {
        &self.original
    }

    /// 譲ったあとにこの予約枠に残った期間（すべて譲ったなら`None`）
    pub fn remaining(&self) -> Option<&TimePeriod> {
        self.remaining.as_ref()
    }

    /// 真ん中を譲ったときの、重なりより後ろの期間
    ///
    /// 予約枠は1つの回なので2つに分けられない。この期間は、呼び出し側が同じ内容の
    /// 新しい予約として残す（[`Reservation::split_off`]）。
    pub fn split_off(&self) -> Option<&TimePeriod> {
        self.split_off.as_ref()
    }
}

impl Reservation {
    /// 譲ってよい予約枠から、`taken`と重なる時間を譲る
    ///
    /// 誰が譲らせるかは問わない。譲ってよいと決めたのは予約者自身だからである。
    /// この予約枠に残すのは、重なりより前の部分があればそれ、無ければ後ろの部分である。
    /// 真ん中を譲ったときは、後ろの部分を[`YieldedTime::split_off`]として返す。
    /// 予約枠は予約の中の1つの回なので、ここでは2つに分けない。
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
                split_off: None,
            });
        }
        let (before, after) = parts_around(&original, taken);
        let remaining = before.clone().or_else(|| after.clone());
        let split_off = before.and(after);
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
            split_off,
        })
    }

    /// 真ん中を譲った予約枠の後ろの部分を、同じ内容の新しい単発予約にする
    ///
    /// 予約者・リソース・条件・他の人の利用はこの予約と同じにする。
    ///
    /// # Errors
    /// リソースが空の場合（この予約から作るので起こらない）
    pub fn split_off(
        &self,
        period: TimePeriod,
        notes: Option<String>,
    ) -> Result<Reservation, ReservationError> {
        Ok(Reservation::one_time(
            self.holder_email.clone(),
            period,
            self.resources.clone(),
            notes,
        )?
        .with_requirement(self.requirement.clone())
        .with_sharing(self.sharing))
    }
}

/// 重なりより前の部分と、後ろの部分
fn parts_around(
    original: &TimePeriod,
    taken: &TimePeriod,
) -> (Option<TimePeriod>, Option<TimePeriod>) {
    let before = TimePeriod::new(original.start(), taken.start().min(original.end())).ok();
    let after = TimePeriod::new(taken.end().max(original.start()), original.end()).ok();
    (before, after)
}

#[cfg(test)]
#[path = "entity_yielding_tests.rs"]
mod tests;
