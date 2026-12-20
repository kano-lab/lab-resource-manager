//! 占有設定を、イベントの説明に書く1行
//!
//! 占有（既定）のときは何も書かない。それ以外は、アプリが管理する欄に
//! `占有設定: 共有` のように書く。v3.3.0 は `他の人の利用: 一緒に使ってよい` の形で
//! 書いていたので、その形も読む。

use crate::domain::aggregates::reservation::value_objects::Sharing;

/// 占有設定の行の接頭辞
pub(super) const SHARING_LINE_PREFIX: &str = "占有設定: ";
/// v3.3.0 が書いていた行の接頭辞（読むだけ）
pub(super) const OLD_SHARING_LINE_PREFIX: &str = "他の人の利用: ";

const SHARED: &str = "共有";
const YIELDABLE: &str = "譲渡可";
const OLD_SHARED: &str = "一緒に使ってよい";
const OLD_YIELDABLE: &str = "譲ってよい";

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
        SHARED | OLD_SHARED => Some(Sharing::Shared),
        YIELDABLE | OLD_YIELDABLE => Some(Sharing::Yieldable),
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
    fn the_wording_of_v3_3_0_is_still_read() {
        assert_eq!(decode("一緒に使ってよい"), Some(Sharing::Shared));
        assert_eq!(decode("譲ってよい"), Some(Sharing::Yieldable));
    }

    #[test]
    fn anything_else_is_unreadable() {
        assert_eq!(decode("どうぞ"), None);
        assert_eq!(decode(""), None);
    }
}
