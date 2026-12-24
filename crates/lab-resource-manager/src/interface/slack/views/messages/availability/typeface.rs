//! 画像に使うフォントと文字幅の計測
//!
//! フォントは実行ファイルに埋め込む。サーバーに入っているフォントに頼ると、
//! 日本語のフォントがない環境で文字が欠ける。

use resvg::usvg;
use std::sync::{Arc, LazyLock};
use ttf_parser::Face;

/// Noto Sans JP（SIL Open Font License 1.1、`assets/fonts/OFL.txt`）
const FONT: &[u8] = include_bytes!("../../../../../../assets/fonts/NotoSansJP-Medium.ttf");
/// 埋め込んだフォントのファミリー名
pub const FAMILY: &str = "Noto Sans JP";
/// フォントにない文字の代わりに置く文字
const MISSING: char = '〓';
const ELLIPSIS: char = '…';

static FACE: LazyLock<Face<'static>> =
    LazyLock::new(|| Face::parse(FONT, 0).expect("埋め込んだフォントは常に読める"));

static OPTIONS: LazyLock<usvg::Options<'static>> = LazyLock::new(|| {
    let mut options = usvg::Options::default();
    Arc::make_mut(&mut options.fontdb).load_font_data(FONT.to_vec());
    options
});

/// 埋め込んだフォントだけを使うSVGの読み込み設定
pub fn svg_options() -> &'static usvg::Options<'static> {
    &OPTIONS
}

/// 文字列の表示幅
pub fn width_of(text: &str, size: f32) -> f32 {
    let units: u32 = text
        .chars()
        .map(|c| {
            FACE.glyph_index(c)
                .and_then(|glyph| FACE.glyph_hor_advance(glyph))
                .map_or(u32::from(FACE.units_per_em()), u32::from)
        })
        .sum();

    units as f32 * size / f32::from(FACE.units_per_em())
}

/// 描ける文字だけにする
///
/// 制御文字と、見た目を持たない異体字セレクタ・結合子は落とす。
pub fn drawable(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() && !matches!(c, '\u{fe00}'..='\u{fe0f}' | '\u{200d}'))
        .map(|c| {
            if FACE.glyph_index(c).is_some() {
                c
            } else {
                MISSING
            }
        })
        .collect()
}

/// 幅に収まるよう、必要なら末尾を省く
pub fn fitted(text: &str, size: f32, max_width: f32) -> String {
    let mut text = drawable(text);
    if width_of(&text, size) <= max_width {
        return text;
    }

    let room = max_width - width_of(&ELLIPSIS.to_string(), size);
    while !text.is_empty() && width_of(&text, size) > room {
        text.pop();
    }
    text.push(ELLIPSIS);
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_name_is_cut_to_the_width() {
        let fitted = fitted("第一研究棟３階セミナー室（大）", 22.0, 200.0);

        assert!(fitted.ends_with(ELLIPSIS), "{fitted}");
        assert!(width_of(&fitted, 22.0) <= 200.0, "{fitted}");
    }

    #[test]
    fn a_name_that_fits_is_left_alone() {
        assert_eq!(fitted("会議室A", 22.0, 200.0), "会議室A");
    }

    #[test]
    fn characters_the_font_lacks_are_replaced() {
        assert_eq!(drawable("和室🍵"), "和室〓");
    }
}
