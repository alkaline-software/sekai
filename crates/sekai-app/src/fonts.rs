//! The faces the window carries, and which face each place uses.
//!
//! The chrome is the system's face and is never set here. A document is
//! set in three faces of the person's choice, as every product of the
//! studio offers them: its words (`SERIFS`, `SANS`), its Chinese, Japanese
//! and Korean (`CJK`), and its code (`MONOS`), each a font of the
//! machine's instead when the person chooses one (Custom). The app's name
//! (the sidebar's wordmark, About's title card) is Optima where the system
//! has it, else Belleza, carried for Windows and Linux. Each carried face
//! is a static file a weight, with its license beside it in
//! `assets/fonts/`: handed a variable font, gpui holds one face of it and
//! draws every bold as regular.

use std::borrow::Cow;

use file_view::fonts::{family_of, map, register_with_system};
#[cfg(target_os = "macos")]
use file_view::fonts::{is_cjk, name_of};
use gpui::{App, Global, SharedString};

/// A face a person may choose: its key in the settings, the name drawn
/// on its tile (a proper name, the same in every language), and the
/// family name the text system knows.
pub struct Face {
    pub key: &'static str,
    pub name: &'static str,
    pub family: &'static str,
}

/// The faces a note's words may be set in, four serifs and four sans
/// serifs, in the order every studio product offers them (Emaki's): the
/// Source pair first in each row, so the two rows begin alike. A new
/// install's is the first tile of all, Source Serif (`NEW_TEXT`), as
/// the first tile is in the CJK row and in code's.
pub const SERIFS: &[Face] = &[
    Face { key: "source-serif", name: "Source Serif", family: "Source Serif 4" },
    Face { key: "literata", name: "Literata", family: "Literata" },
    Face { key: "newsreader", name: "Newsreader", family: "Newsreader" },
    Face { key: "lora", name: "Lora", family: "Lora" },
];

pub const SANS: &[Face] = &[
    Face { key: "source-sans", name: "Source Sans", family: "Source Sans 3" },
    Face { key: "inter", name: "Inter", family: "Inter" },
    Face { key: "plex-sans", name: "IBM Plex Sans", family: "IBM Plex Sans" },
    Face { key: "geist", name: "Geist", family: "Geist" },
];

/// The face a new install's words are set in, and what an unknown key or
/// a custom face put away falls back to: the first tile, as
/// `EditorConfig`'s own default has it.
pub const NEW_TEXT: &str = SERIFS[0].key;

/// The faces code is set in, in the studio's order, JetBrains Mono first
/// and a new install's. The third (`SYSTEM_MONO`) is the system's where
/// it has one worth having: Monaco on a Mac, which is Apple's and is
/// used from the system there, never carried. Elsewhere it is IBM Plex
/// Mono, built in.
pub const MONOS: &[Face] = &[
    Face { key: "jetbrains", name: "JetBrains Mono", family: "JetBrains Mono" },
    Face { key: "geist-mono", name: "Geist Mono", family: "Geist Mono" },
    if cfg!(target_os = "macos") { Face { key: "monaco", name: "Monaco", family: "Monaco" } } else { Face { key: "plex-mono", name: "IBM Plex Mono", family: "IBM Plex Mono" } },
    Face { key: "maple", name: "Maple Mono", family: "Maple Mono" },
];

/// The faces Chinese, Japanese and Korean may be set in, carried: Noto
/// Serif SC and Noto Sans SC (Adobe and Google's Source Han faces, the
/// simplified Chinese subset), and LXGW WenKai, a kai hand. `auto` is
/// none of them by name: Noto Serif SC behind a serif face and Noto
/// Sans SC behind a sans serif or a monospace one.
/// A CJK face's name in its own writing, its tile's sample.
pub fn cjk_native(key: &str) -> Option<&'static str> {
    match key {
        "noto-serif-sc" => Some("思源宋体"),
        "noto-sans-sc" => Some("思源黑体"),
        "wenkai" => Some("霞鹜文楷"),
        _ => None,
    }
}

/// The key that stands for the person's own face in each of the three.
pub const CUSTOM: &str = "custom";

pub const CJK: &[Face] = &[
    Face { key: "auto", name: "Auto", family: "" },
    Face { key: "noto-serif-sc", name: "Noto Serif SC", family: "Noto Serif SC" },
    Face { key: "noto-sans-sc", name: "Noto Sans SC", family: "Noto Sans SC" },
    Face { key: "wenkai", name: "LXGW WenKai", family: "LXGW WenKai" },
];


/// The faces carried in the app: those a new install sets a document in
/// (Source Serif, its Chinese behind it in Noto Serif SC, and JetBrains
/// Mono), the math's, and the wordmark's Belleza. Every other face on
/// Settings, Fonts is fetched when its tile is pressed
/// (`sekai_core::faces`) and read from its file from then on
/// (`add_fetched`).
const FACES: &[&[u8]] = &[
    include_bytes!("../assets/fonts/NotoSerifSC-Regular.otf"),
    include_bytes!("../assets/fonts/NotoSerifSC-Bold.otf"),
    include_bytes!("../assets/fonts/Belleza-Regular.ttf"),
    file_core::math::FACE,
    include_bytes!("../assets/fonts/JetBrainsMono-Light.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Medium.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-SemiBold.ttf"),
    include_bytes!("../assets/fonts/SourceSerif4-Bold.ttf"),
    include_bytes!("../assets/fonts/SourceSerif4-Italic.ttf"),
    include_bytes!("../assets/fonts/SourceSerif4-Regular.ttf"),
    include_bytes!("../assets/fonts/SourceSerif4-SemiBold.ttf"),
];

/// The faces above that Settings, Fonts has a tile for, by key: here from
/// the start, with nothing to fetch.
const CARRIED: &[&str] = &["source-serif", "noto-serif-sc", "jetbrains"];

/// The fetched faces read in, by key: any thread may ask (`ready`).
static FETCHED: std::sync::RwLock<Vec<&'static str>> = std::sync::RwLock::new(Vec::new());

fn fetched(key: &str) -> bool {
    FETCHED.read().unwrap_or_else(|e| e.into_inner()).contains(&key)
}

/// Whether a face can be set: one carried or the system's, or a fetched
/// one whose files are read in. A face chosen and not yet fetched sets
/// its row's first face meanwhile (`text_family`, `mono_family`,
/// `cjk_family`), so its tile is lit and the note set as a new install's.
pub fn ready(key: &str) -> bool {
    CARRIED.contains(&key) || sekai_core::faces::pack(key).is_none_or(|p| fetched(p.key))
}

/// A fetched face's files read in: each mapped for as long as the app
/// runs, as the carried ones are in the binary, and handed to the text
/// system and to the PDF's. Does nothing for a face already read in.
pub fn add_fetched(key: &str, cx: &mut App) {
    let Some(pack) = sekai_core::faces::pack(key) else { return };
    if CARRIED.contains(&pack.key) || fetched(pack.key) {
        return;
    }
    let faces: Vec<&'static [u8]> = sekai_core::faces::files(pack.key).iter().filter_map(|path| map(path)).collect();
    if faces.is_empty() {
        return;
    }
    file_core::export::carry(&faces);
    if let Err(e) = cx.text_system().add_fonts(faces.into_iter().map(Cow::Borrowed).collect()) {
        eprintln!("sekai: {key} did not load: {e}");
        return;
    }
    FETCHED.write().unwrap_or_else(|e| e.into_inner()).push(pack.key);
}


/// The family a Chinese face is known by, for a tile: `auto` shows the
/// one a serif or a sans serif note would get.
pub fn cjk_family(key: &str, serif: bool) -> SharedString {
    match CJK.iter().find(|f| f.key == key) {
        Some(f) if !f.family.is_empty() && ready(f.key) => f.family.into(),
        _ if serif => CJK[1].family.into(),
        // Behind a sans serif, Noto Sans SC once fetched, the system's
        // sans serif Chinese till then.
        _ if ready(CJK[2].key) => CJK[2].family.into(),
        _ => system_fallbacks(false)[0].into(),
    }
}

/// Whether a family is one of the serifs, carried or the person's own
/// by the look of its name.
pub fn is_serif(family: &str) -> bool {
    SERIFS.iter().any(|f| f.family == family) || family.to_ascii_lowercase().contains("serif") && !family.to_ascii_lowercase().contains("sans")
}

/// The faces Chinese, Japanese and Korean fall back on behind a Latin
/// face, which carries none of their characters: the person's own
/// installed one first when named, then the carried face chosen (or,
/// under `auto`, a serif's behind a serif and a sans serif's behind a
/// sans serif or a monospace face), then the system's faces of that
/// kind for Japanese, Korean and whatever else the carried face lacks,
/// and the system's emoji last. A note set in Source Serif has its
/// Chinese in a serif too and not in the system's sans.
pub fn cjk_fallbacks(family: &str, cjk_key: &str, cjk_custom: &str) -> gpui::FontFallbacks {
    let serif = is_serif(family);
    let mut faces: Vec<String> = Vec::new();
    if !cjk_custom.trim().is_empty() {
        faces.push(cjk_custom.trim().to_string());
    }
    faces.push(cjk_family(cjk_key, serif).to_string());
    faces.extend(system_fallbacks(serif).iter().map(|f| f.to_string()));
    gpui::FontFallbacks::from_fonts(faces)
}

/// The system's faces for what the carried ones lack, and its emoji last.
fn system_fallbacks(serif: bool) -> &'static [&'static str] {
    if cfg!(target_os = "macos") {
        if serif { &["Songti SC", "Songti TC", "Hiragino Mincho ProN", "Apple SD Gothic Neo", "Apple Color Emoji"] } else { &["PingFang SC", "PingFang TC", "Hiragino Sans", "Apple SD Gothic Neo", "Apple Color Emoji"] }
    } else if cfg!(target_os = "windows") {
        if serif { &["SimSun", "PMingLiU", "Yu Mincho", "Batang", "Segoe UI Emoji"] } else { &["Microsoft YaHei", "Microsoft JhengHei", "Yu Gothic", "Malgun Gothic", "Segoe UI Emoji"] }
    } else if serif {
        &["Noto Serif CJK SC", "Noto Serif CJK TC", "Noto Serif CJK JP", "Noto Serif CJK KR", "Noto Color Emoji"]
    } else {
        &["Noto Sans CJK SC", "Noto Sans CJK TC", "Noto Sans CJK JP", "Noto Sans CJK KR", "Noto Color Emoji"]
    }
}

/// What the window keeps of its faces while it runs: the words' and the
/// code's as chosen, and what the system has for the name.
#[derive(Clone, Default)]
pub struct Faces {
    wordmark: SharedString,
    kanji: Option<SharedString>,
    words: SharedString,
    cjk: String,
    cjk_custom: String,
}

impl Global for Faces {}



/// The face a Japanese name's kanji is set in on About: a Mincho, the
/// first the system has, never carried.
const KANJI_FACES: &[&str] = &["Hiragino Mincho ProN", "Hiragino Mincho Pro", "Yu Mincho", "YuMincho", "Noto Serif JP", "Noto Serif CJK JP"];

/// Load the carried faces and the fetched ones that are here, and find the
/// system's. Called once at start. Each face wanted is asked for by its
/// family's name (`sys::has_font_family`): listing every installed family
/// takes about a tenth of a second of the launch. Where the system cannot
/// be asked so, the families are listed.
pub fn install(app: &sekai_core::config::AppConfig, cx: &mut App) {
    // What a file is exported in: the same faces, put in the PDF.
    file_core::export::carry(FACES);
    let faces = FACES.iter().map(|b| Cow::Borrowed(*b)).collect();
    if let Err(e) = cx.text_system().add_fonts(faces) {
        eprintln!("sekai: the carried faces did not load: {e}");
    }
    for key in sekai_core::faces::here() {
        add_fetched(key, cx);
    }
    let mut listed: Option<Vec<String>> = None;
    let mut has = |face: &str| crate::sys::has_font_family(face).unwrap_or_else(|| listed.get_or_insert_with(|| cx.text_system().all_font_names()).iter().any(|n| n == face));
    let wordmark = if has("Optima") { "Optima".into() } else { "Belleza".into() };
    let kanji = KANJI_FACES.iter().find(|f| has(f)).map(|f| SharedString::from(*f));
    cx.set_global(Faces { wordmark, kanji, ..Default::default() });
    choose(app, cx);
}

/// The faces the settings ask for, from now on.
pub fn choose(app: &sekai_core::config::AppConfig, cx: &mut App) {
    let words = text_family(&app.text_face, &app.text_custom);
    let custom = if app.cjk_face == CUSTOM { app.cjk_custom.clone() } else { String::new() };
    let faces = cx.global_mut::<Faces>();
    (faces.words, faces.cjk, faces.cjk_custom) = (words, app.cjk_face.clone(), custom);
    let words = cx.global::<Faces>().words.clone();
    carry_cjk(app, &words);
    // What every file is set in from now on.
    let f = cx.global::<Faces>();
    let behind = cjk_fallbacks(&words, &f.cjk, &f.cjk_custom);
    file_view::fonts::set(words, behind, cx);
}

/// The smaller cut of the face code is set in, for code among words.
pub fn cut_mono(family: &str, cx: &mut App) {
    file_view::fonts::cut_mono(family, FACES, cx);
}






/// On a Mac a run's fallback faces are found by name among those Core Text
/// knows, and a carried face is handed to the text system unnamed: the CJK
/// face in use is registered with the system too, for as long as the app
/// runs.
fn carry_cjk(app: &sekai_core::config::AppConfig, words: &str) {
    static DONE: std::sync::Mutex<Vec<SharedString>> = std::sync::Mutex::new(Vec::new());
    if app.cjk_face == CUSTOM && !app.cjk_custom.is_empty() {
        return;
    }
    let family = cjk_family(&app.cjk_face, is_serif(words));
    let mut done = DONE.lock().unwrap_or_else(|p| p.into_inner());
    if done.contains(&family) {
        return;
    }
    done.push(family.clone());
    for font in FACES.iter().filter(|f| family_of(f).as_deref() == Some(&*family)) {
        register_with_system(font);
    }
    if let Some(face) = CJK.iter().find(|f| f.family == &*family) {
        for path in sekai_core::faces::pack(face.key).map(|p| sekai_core::faces::files(p.key)).unwrap_or_default() {
            if let Some(bytes) = map(&path) {
                register_with_system(bytes);
            }
        }
    }
}

/// The family a note's English is set in: the person's own under
/// `custom`, else the face by the settings' key; an unknown key, or
/// Custom with no face, is the first (`NEW_TEXT`).
pub fn text_family(key: &str, custom: &str) -> SharedString {
    if key == CUSTOM && !custom.trim().is_empty() {
        return custom.trim().to_string().into();
    }
    let faces = || SERIFS.iter().chain(SANS);
    faces().find(|f| f.key == key && ready(f.key)).map_or(SERIFS[0].family, |f| f.family).into()
}

/// The family code is set in, the same way; an unknown key is JetBrains Mono.
pub fn mono_family(key: &str, custom: &str) -> SharedString {
    if key == CUSTOM && !custom.trim().is_empty() {
        return custom.trim().to_string().into();
    }
    MONOS.iter().find(|f| f.key == key && ready(f.key)).unwrap_or(&MONOS[0]).family.into()
}


thread_local! {
    /// The CJK face a note is set in and the faces behind it, for the
    /// toolkit's fields that show a note's words (its title), which cut
    /// their runs through `split_for_fields`; set with the editors' look.
    static FIELDS_CJK: std::cell::RefCell<(SharedString, Option<gpui::FontFallbacks>)> = std::cell::RefCell::new((SharedString::default(), None));
}

/// The app's name's face. Optima has only regular and bold, so the
/// wordmark draws its regular twice half a pixel apart for a weight
/// between (`crate::mark::wordmark`).
pub fn wordmark_family(cx: &App) -> SharedString {
    cx.global::<Faces>().wordmark.clone()
}

pub fn kanji_family(cx: &App) -> Option<SharedString> {
    cx.global::<Faces>().kanji.clone()
}

// -- the system's faces ------------------------------------------------------

/// The system's font families for the Custom tiles' list (Settings,
/// Fonts): all, those with Chinese, Japanese or Korean, the monospaced,
/// each sorted, and what a CJK family is called in its own writing.
#[derive(Default)]
pub struct Families {
    pub all: Vec<String>,
    pub cjk: Vec<String>,
    pub mono: Vec<String>,
    pub native: std::collections::HashMap<String, String>,
}

/// Which of the three a Custom tile chooses for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    English,
    Cjk,
    Mono,
}

impl Families {
    pub fn of(&self, slot: Slot) -> &[String] {
        match slot {
            Slot::English => &self.all,
            Slot::Cjk => &self.cjk,
            Slot::Mono => &self.mono,
        }
    }

    /// A family as the list shows it: its own name and the English one
    /// where it has both, "霞鹜文楷 - LXGW WenKai".
    pub fn shown(&self, family: &str) -> String {
        both_names(self.native.get(family).map(String::as_str), family)
    }

    /// The families whose names, either of them, hold every word typed.
    pub fn matching(&self, slot: Slot, query: &str) -> Vec<String> {
        let words: Vec<String> = query.split_whitespace().map(|w| w.to_lowercase()).collect();
        self.of(slot).iter().filter(|f| {
            let names = format!("{} {}", f.to_lowercase(), self.native.get(*f).map(|n| n.to_lowercase()).unwrap_or_default());
            words.iter().all(|w| names.contains(w))
        }).cloned().collect()
    }
}

pub fn both_names(native: Option<&str>, name: &str) -> String {
    match native {
        Some(n) if n != name => format!("{n} - {name}"),
        _ => name.to_string(),
    }
}

/// Whether a family is one Sekai carries, which its tiles offer already.
fn ours(family: &str) -> bool {
    SERIFS.iter().chain(SANS).chain(MONOS).chain(CJK).any(|f| f.family == family) || family == "Belleza"
}

/// The system's families, read off the main thread: each family's first
/// face asked whether it is monospaced, whether it has 汉, あ or 한, and
/// where it has, what it is called in that writing. A face that cannot be
/// read is left out, not the list.
#[cfg(target_os = "macos")]
pub fn system_families() -> Families {
    use core_text::font_descriptor::SymbolicTraitAccessors as _;
    use core_text::font_descriptor::TraitAccessors as _;
    let Some(faces) = std::panic::catch_unwind(|| core_text::font_collection::create_for_all_families().get_descriptors()).ok().flatten() else { return Families::default() };
    let mut out = Families::default();
    let mut seen = std::collections::HashSet::new();
    for face in faces.iter() {
        let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let family = face.family_name();
            if family.starts_with('.') || ours(&family) || seen.contains(&family) {
                return None;
            }
            let mono = face.traits().symbolic_traits().is_monospace();
            let font = core_text::font::new_from_descriptor(&face, 12.);
            let cjk = ['汉', 'あ', '한'].iter().any(|c| {
                let mut unit = [0u16; 2];
                let unit = c.encode_utf16(&mut unit);
                let mut glyphs = [0u16; 2];
                unsafe { font.get_glyphs_for_characters(unit.as_ptr(), glyphs.as_mut_ptr(), unit.len() as isize) }
            });
            let native = if cjk { font.get_font_table(u32::from_be_bytes(*b"name")).and_then(|d| native_of(d.bytes())) } else { None };
            Some((family, mono, cjk, native))
        }));
        let Ok(Some((family, mono, cjk, native))) = read else { continue };
        seen.insert(family.clone());
        if mono {
            out.mono.push(family.clone());
        }
        if cjk {
            out.cjk.push(family.clone());
        }
        if let Some(n) = native {
            out.native.insert(family.clone(), n);
        }
        out.all.push(family);
    }
    for list in [&mut out.all, &mut out.cjk, &mut out.mono] {
        list.sort_by_cached_key(|f| f.to_lowercase());
    }
    out
}

/// Elsewhere every family the text system knows, in each list.
#[cfg(not(target_os = "macos"))]
pub fn system_families_of(names: Vec<String>) -> Families {
    let mut all: Vec<String> = names.into_iter().filter(|f| !f.starts_with('.') && !ours(f)).collect();
    all.sort_by_cached_key(|f| f.to_lowercase());
    all.dedup();
    Families { cjk: all.clone(), mono: all.clone(), all, native: Default::default() }
}



/// What a family is called in Chinese, Japanese or Korean where its file
/// says, the window's language first: none where that is the English.
#[cfg(target_os = "macos")]
fn native_of(name: &[u8]) -> Option<String> {
    const HANS: &[u16] = &[0x804, 0x1004];
    const HANT: &[u16] = &[0x404, 0xC04, 0x1404];
    const JA: &[u16] = &[0x411];
    const KO: &[u16] = &[0x412];
    let order: Vec<u16> = match crate::i18n::lang() {
        "zh-Hant" => [HANT, HANS, JA, KO].concat(),
        "ja" => [JA, HANS, HANT, KO].concat(),
        "ko" => [KO, HANS, HANT, JA].concat(),
        _ => [HANS, HANT, JA, KO].concat(),
    };
    let english = name_of(name, 16, &[0x409]).or_else(|| name_of(name, 1, &[0x409]))?;
    let native = name_of(name, 16, &order).filter(|n| *n != english).or_else(|| name_of(name, 1, &order))?;
    let cjk = native.chars().any(is_cjk);
    (cjk && native != english).then_some(native)
}
