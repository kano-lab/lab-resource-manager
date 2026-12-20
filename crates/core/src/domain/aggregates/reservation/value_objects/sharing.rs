//! 他の人が予約に重ねてよいか

use std::fmt;

/// 他の人が、この予約と同じリソースを同じ時間に予約してよいか
///
/// 予約者が予約ごとに決める。何も決めなければ[`Sharing::Exclusive`]。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Sharing {
    /// 占有。重ねて予約できない
    #[default]
    Exclusive,
    /// 共有。同じく共有予約となら重なってよい
    Shared,
    /// 譲渡可。他の人が重ねて予約すると、重なった時間を譲る
    Yieldable,
}

impl Sharing {
    /// この予約に、`newcomer`の予約が同じリソースで重なってよいか
    ///
    /// 一緒に使うのは、どちらも共有と決めたときだけである。後から来た人が
    /// 占有と決めても、先にいる人を追い出すことはできないためである。
    /// 譲渡可の予約に重ねたときは、重なった時間を譲ることで重なりが解ける
    /// （[`Self::yields_to_others`]）。
    pub fn admits(self, newcomer: Sharing) -> bool {
        matches!((self, newcomer), (Self::Shared, Self::Shared))
    }

    /// 他の人が重ねたとき、重なった時間を譲るか
    pub fn yields_to_others(self) -> bool {
        self == Self::Yieldable
    }
}

impl fmt::Display for Sharing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Exclusive => "占有",
            Self::Shared => "共有",
            Self::Yieldable => "譲渡可",
        };
        f.write_str(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_chosen_means_others_may_not_use_it() {
        assert_eq!(Sharing::default(), Sharing::Exclusive);
    }

    #[test]
    fn only_two_shared_reservations_may_overlap() {
        use Sharing::*;
        for existing in [Exclusive, Shared, Yieldable] {
            for newcomer in [Exclusive, Shared, Yieldable] {
                assert_eq!(
                    existing.admits(newcomer),
                    existing == Shared && newcomer == Shared,
                    "{existing:?} に {newcomer:?}"
                );
            }
        }
    }

    #[test]
    fn only_a_yieldable_reservation_gives_way() {
        assert!(Sharing::Yieldable.yields_to_others());
        assert!(!Sharing::Shared.yields_to_others());
        assert!(!Sharing::Exclusive.yields_to_others());
    }
}
