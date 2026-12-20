//! The faces a deck's Chinese, Japanese and Korean letters are drawn in
//! where the deck names none this machine has. The engine then takes
//! whichever face it has loaded with the letter in it, at one weight, so a
//! bold word looked plain and a line could change face in its middle. A
//! family with a bold of its own is named for each script in the deck's
//! theme as it is held here (`dress`). The theme in the file is never
//! written from it: `keep.rs` leaves a theme alone, and a new deck is
//! written with the one it was made with (`DeckPane::write`).

use std::sync::Arc;

use deckcraft_fonts::FontDb;
use deckcraft_model::theme::{FontSet, ScriptFont};
use deckcraft_model::{walk, Presentation, ShapeKind};

/// Families by script, each with more than one weight, the first a machine
/// has being the one.
const SIMPLE: &[&str] = &["PingFang SC", "Microsoft YaHei", "Noto Sans CJK SC", "Source Han Sans SC", "Noto Sans SC", "Hiragino Sans GB", "Heiti SC"];
const TRADITIONAL: &[&str] = &["PingFang TC", "Microsoft JhengHei", "Noto Sans CJK TC", "Source Han Sans TC", "Noto Sans TC", "Heiti TC"];
const JAPANESE: &[&str] = &["Hiragino Sans", "Yu Gothic", "Noto Sans CJK JP", "Source Han Sans JP", "Noto Sans JP", "Meiryo"];
const KOREAN: &[&str] = &["Apple SD Gothic Neo", "Malgun Gothic", "Noto Sans CJK KR", "Source Han Sans K", "Noto Sans KR"];

/// Whether the deck has kana in it, whose Han letters are Japanese ones.
fn japanese(deck: &Presentation) -> bool {
    let kana = |t: &str| t.chars().any(|c| matches!(c, '\u{3041}'..='\u{30ff}'));
    deck.slides.iter().any(|s| {
        let mut any = false;
        walk(&s.shapes, &mut |s, _| {
            any = any
                || s.text.as_ref().is_some_and(|t| kana(&t.text()))
                || matches!(&s.kind, ShapeKind::Table(t) if t.rows.iter().flat_map(|r| &r.cells).any(|c| kana(&c.text.text())));
        });
        any
    })
}

/// Names a family for each of the scripts in the deck's themes. Off the
/// main thread: the first asking reads the machine's fonts.
pub fn dress(deck: &mut Presentation) {
    let db = FontDb::global();
    let first = |list: &[&str]| list.iter().find(|f| db.has_family(f)).map(|f| f.to_string());
    let (han, list) = match crate::i18n::lang() {
        _ if japanese(deck) => ("Jpan", JAPANESE),
        "ja" => ("Jpan", JAPANESE),
        "zh-Hant" => ("Hant", TRADITIONAL),
        _ => ("Hans", SIMPLE),
    };
    let (han_face, kana_face, hangul_face) = (first(list), first(JAPANESE), first(KOREAN));
    let set = |fonts: &mut FontSet| {
        // What the theme names for the language itself, where it is here.
        let own = |script: &str| fonts.script(script).filter(|f| db.has_family(f)).map(str::to_string);
        let rows = [("Hani", own(han).or(han_face.clone())), ("Bopo", own("Hant").or(han_face.clone())), ("Hira", own("Jpan").or(kana_face.clone())), ("Kana", own("Jpan").or(kana_face.clone())), ("Hang", own("Hang").or(hangul_face.clone()))];
        for (script, face) in rows {
            let Some(typeface) = face else { continue };
            fonts.scripts.retain(|f| !f.script.eq_ignore_ascii_case(script));
            fonts.scripts.push(ScriptFont { script: script.into(), typeface });
        }
    };
    for master in &mut deck.masters {
        let master = Arc::make_mut(master);
        set(&mut master.theme.fonts.major);
        set(&mut master.theme.fonts.minor);
    }
}

#[cfg(test)]
mod tests {
    use super::dress;
    use deckcraft_engine::Session;

    #[test]
    fn a_theme_is_given_faces_and_nothing_else_of_the_deck_is_changed() {
        let s = Session::with_new();
        let was = (*s.doc().unwrap().doc).clone();
        let mut deck = was.clone();
        dress(&mut deck);
        assert_eq!(deck.slides, was.slides);
        let fonts = &deck.masters[0].theme.fonts;
        assert_eq!((&fonts.minor.latin, &fonts.minor.ea), (&was.masters[0].theme.fonts.minor.latin, &was.masters[0].theme.fonts.minor.ea));
        if cfg!(target_os = "macos") {
            assert!(fonts.minor.script("Hani").is_some());
        }
    }
}
