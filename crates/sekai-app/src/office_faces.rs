//! The faces a document of Office names and this machine may lack. Word,
//! Excel and PowerPoint set nearly everything in Calibri or Cambria, which
//! come with Office and with no system. Carlito and Caladea are drawn to
//! their widths, letter for letter, so a line breaks and a column fits
//! where its author saw it do so. They are carried, and read in at the
//! first such document.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use gpui::{font, App, SharedString, Window};

const FACES: [&[u8]; 8] = [
    include_bytes!("../assets/fonts/Carlito-Regular.ttf"),
    include_bytes!("../assets/fonts/Carlito-Bold.ttf"),
    include_bytes!("../assets/fonts/Carlito-Italic.ttf"),
    include_bytes!("../assets/fonts/Carlito-BoldItalic.ttf"),
    include_bytes!("../assets/fonts/Caladea-Regular.ttf"),
    include_bytes!("../assets/fonts/Caladea-Bold.ttf"),
    include_bytes!("../assets/fonts/Caladea-Italic.ttf"),
    include_bytes!("../assets/fonts/Caladea-BoldItalic.ttf"),
];

/// The faces read in, for the window's text, Word's pages and PowerPoint's slides.
pub fn read_in(cx: &App) {
    static DONE: OnceLock<()> = OnceLock::new();
    DONE.get_or_init(|| {
        if let Err(e) = cx.text_system().add_fonts(FACES.iter().map(|f| Cow::Borrowed(*f)).collect()) {
            eprintln!("sekai: the Office faces did not load: {e}");
        }
        let db = wordcraft_fonts::FontDb::global();
        for face in FACES {
            db.add_font(face.to_vec());
            deckcraft_fonts::FontDb::global().add_font(face.to_vec());
        }
        // Where a document names a Chinese or Japanese face that is not
        // here, its letters are set in the first face loaded that has them.
        // The one for the language the app is in is loaded first: another
        // region's has its marks in the middle of the line.
        let faces: &[&str] = match crate::i18n::lang() {
            "ja" => &["Hiragino Sans", "Yu Gothic", "Noto Sans CJK JP"],
            "zh-Hant" => &["PingFang TC", "Microsoft JhengHei", "Noto Sans CJK TC"],
            "ko" => &["Apple SD Gothic Neo", "Malgun Gothic", "Noto Sans CJK KR"],
            // PingFang is one file with every region in it, Hong Kong's first.
            _ => &["Hiragino Sans GB", "Microsoft YaHei", "Noto Sans CJK SC"],
        };
        if let Some(face) = faces.iter().find(|f| db.has_family(f)) {
            db.face(face, "Regular");
        }
    });
}

/// The face to set a document's in: its own where the machine has it, else
/// the one drawn to its widths or nearest to it. None for one nothing here
/// stands in for, which is set in the window's own.
pub fn family(name: &SharedString, window: &Window) -> Option<SharedString> {
    static KNOWN: OnceLock<Mutex<HashMap<SharedString, Option<SharedString>>>> = OnceLock::new();
    let mut known = KNOWN.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    known
        .entry(name.clone())
        .or_insert_with(|| {
            let has = |f: &str| window.text_system().font_id(&font(f.to_string())).is_ok();
            if has(name) {
                return Some(name.clone());
            }
            let near: &[&str] = match name.to_lowercase().as_str() {
                "calibri" | "calibri light" | "aptos" | "aptos narrow" | "aptos display" | "candara" | "corbel" | "segoe ui" => &["Carlito"],
                "cambria" | "cambria math" | "constantia" => &["Caladea"],
                "arial" | "liberation sans" | "helvetica" => &["Helvetica", "Arial", "Liberation Sans"],
                "times new roman" | "times" | "liberation serif" => &["Times New Roman", "Times", "Liberation Serif"],
                "consolas" | "courier new" | "lucida console" => &["Menlo", "Consolas", "JetBrains Mono"],
                "宋体" | "simsun" | "nsimsun" | "新宋体" => &["Songti SC", "SimSun", "Noto Serif CJK SC"],
                "黑体" | "simhei" => &["Heiti SC", "SimHei", "Noto Sans CJK SC"],
                "楷体" | "kaiti" | "楷体_gb2312" => &["Kaiti SC", "KaiTi"],
                "仿宋" | "fangsong" | "仿宋_gb2312" => &["STFangsong", "FangSong"],
                "微软雅黑" | "microsoft yahei" | "等线" | "dengxian" => &["PingFang SC", "Microsoft YaHei", "Noto Sans CJK SC"],
                "ms gothic" | "ms pgothic" | "meiryo" | "yu gothic" | "游ゴシック" => &["Hiragino Sans", "Yu Gothic", "Noto Sans CJK JP"],
                "ms mincho" | "ms pmincho" | "yu mincho" | "游明朝" => &["Hiragino Mincho ProN", "Yu Mincho", "Noto Serif CJK JP"],
                _ => &[],
            };
            near.iter().find(|f| has(f)).map(|f| SharedString::from(f.to_string()))
        })
        .clone()
}
