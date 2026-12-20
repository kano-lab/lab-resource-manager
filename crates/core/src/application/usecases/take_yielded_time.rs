//! 譲ってよい予約から、新しい予約と重なった時間を譲ってもらう

use crate::domain::aggregates::reservation::ReservationId;
use crate::domain::common::{EmailAddress, TimePeriod};
use crate::domain::ports::repositories::ReservationRepository;
use crate::domain::ports::{YieldNotice, YieldNotifier};
use crate::domain::read_models::ReservedSlotView;
use std::collections::BTreeMap;
use tracing::{info, warn};

/// 重なった予約枠に時間を譲らせ、元の予約者へ知らせる
///
/// 新しい予約を保存したあとに呼ぶ。譲らせるのに失敗しても新しい予約はキャンセルせず、
/// 警告を残す（予約が重なったまま残るが、元の予約者の予約は失われない）。
/// 知らせるのに失敗しても、譲ったことは元に戻さない。
pub(super) async fn take_yielded_time<R: ReservationRepository + ?Sized>(
    repository: &R,
    notifier: Option<&dyn YieldNotifier>,
    slots: Vec<ReservedSlotView>,
    taken: &TimePeriod,
    taker: &EmailAddress,
) -> Vec<YieldNotice> {
    let mut by_reservation: BTreeMap<String, (ReservationId, Vec<ReservedSlotView>)> =
        BTreeMap::new();
    for slot in slots {
        by_reservation
            .entry(slot.reservation_id().as_str().to_string())
            .or_insert_with(|| (slot.reservation_id().clone(), Vec::new()))
            .1
            .push(slot);
    }

    let mut notices = Vec::new();
    for (id, slots) in by_reservation.into_values() {
        match yield_from(repository, &id, slots, taken, taker).await {
            Ok(mut yielded) => notices.append(&mut yielded),
            Err(error) => warn!(
                reservation_id = %id.as_str(),
                %error,
                "譲ってよい予約に時間を譲らせられませんでした。予約が重なったまま残っています"
            ),
        }
    }

    if let Some(notifier) = notifier {
        for notice in &notices {
            if let Err(error) = notifier.notify_yielded(notice).await {
                warn!(slot_id = %notice.slot_id.as_str(), %error, "時間を譲ったことを知らせられませんでした");
            }
        }
    }
    notices
}

async fn yield_from<R: ReservationRepository + ?Sized>(
    repository: &R,
    id: &ReservationId,
    slots: Vec<ReservedSlotView>,
    taken: &TimePeriod,
    taker: &EmailAddress,
) -> Result<Vec<YieldNotice>, Box<dyn std::error::Error + Send + Sync>> {
    let mut reservation = repository
        .find(id)
        .await?
        .ok_or("譲ってよい予約が見つかりません")?;
    let mut notices = Vec::new();
    let mut split_offs = Vec::new();
    for slot in slots {
        let yielded = reservation.yield_slot(slot.id().key(), taken)?;
        if let Some(after) = yielded.split_off() {
            split_offs.push(reservation.split_off(after.clone(), slot.notes().cloned())?);
        }
        notices.push(YieldNotice::new(
            slot.id().clone(),
            reservation.holder_email().clone(),
            taker.clone(),
            reservation.resources().to_vec(),
            yielded,
            taken.clone(),
            reservation.requirement().cloned(),
        ));
    }
    repository.save(&mut reservation).await?;
    // 真ん中を譲ったときは、後ろの部分を同じ内容の予約として残す。譲った時間とは
    // 重ならず、もともと押さえていた時間なので、重なりの確認はしない
    for mut after in split_offs {
        if let Err(error) = repository.save(&mut after).await {
            warn!(
                reservation_id = %id.as_str(),
                %error,
                "譲った後ろの時間を予約として残せませんでした"
            );
        }
    }
    info!(
        reservation_id = %id.as_str(),
        taker = %taker.as_str(),
        slots = notices.len(),
        "a yieldable reservation gave way"
    );
    Ok(notices)
}
