//! 他の人が予約に重ねてよいかを、イベントの説明に書く1行
//!
//! 使わせない（既定）ときは何も書かない。それ以外は、アプリが管理する欄に
//! `他の人の利用: 一緒に使ってよい` のように書く。

use crate::domain::aggregates::reservation::value_objects::Sharing;

/// 他の人の利用の行の接頭辞
pub(super) const SHARING_LINE_PREFIX: &str = "他の人の利用: ";

const SHARED: &str = "一緒に使ってよい";
const YIELDABLE: &str = "譲ってよい";

/// 1行に書く（接頭辞を含む）。既定のときは書かないので`None`
pub(super) fn encode(sharing: Sharing) -> Option<String> {
    let value = match sharing {
        Sharing::Shared => SHARED,
        Sharing::Yieldable => YIELDABLE,
        _ => return None,
    };
    Some(format!("{SHARING_LINE_PREFIX}{value}"))
}

/// 接頭辞を除いた行を読む。読めなければ`None`
pub(super) fn decode(body: &str) -> Option<Sharing> {
    match body.trim() {
        SHARED => Some(Sharing::Shared),
        YIELDABLE => Some(Sharing::Yieldable),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_choice_other_than_the_default_is_written_and_it_reads_back() {
        assert_eq!(encode(Sharing::Exclusive), None);
        for sharing in [Sharing::Shared, Sharing::Yieldable] {
            let line = encode(sharing).unwrap();
            let body = line.strip_prefix(SHARING_LINE_PREFIX).unwrap();
            assert_eq!(decode(body), Some(sharing), "{line}");
        }
    }

    #[test]
    fn anything_else_is_unreadable() {
        assert_eq!(decode("どうぞ"), None);
        assert_eq!(decode(""), None);
    }
}
