//! What a file wears in the Finder once it opens with Sekai: a page in the
//! color of what the file is, the mark the window's own icons have on it, and
//! Sekai's sign at the lower right. The system draws none of this for an app:
//! the bundle says which icon each extension has (`macos/Info.plist`, written
//! by the test here) and carries them, in `Contents/Resources/documents`.
//!
//! They are drawn when a bundle is made (`scripts/dev-app.sh`,
//! `scripts/release-mac.sh`) from the icons the window has, so a kind given an
//! icon there has one here, and none is kept in the repository. A Mac's alone:
//! the icons are put together by its `iconutil`.

use resvg::{tiny_skia, usvg};

/// The files of one icon: what they are, the icon's name and their extensions.
pub struct Type {
    pub name: &'static str,
    pub icon: String,
    pub exts: Vec<&'static str>,
}

/// Every extension Sekai opens, by its kind and its icon.
pub fn types() -> Vec<Type> {
    let mut out: Vec<Type> = Vec::new();
    for (name, exts) in sekai_core::kinds::claimed() {
        // `.dot` and `.pot` are Office's older templates among Office's, and
        // are drawn as the kind they are listed under.
        let first = icons::files::id(&format!("a.{}", exts[0]));
        for ext in exts {
            let own = icons::files::id(&format!("a.{ext}"));
            let icon = if first.starts_with("ms-") && !own.starts_with("ms-") { first } else { own };
            match out.iter_mut().find(|t| t.name == name && t.icon == icon) {
                Some(t) => t.exts.push(ext),
                None => out.push(Type { name, icon: icon.into(), exts: vec![ext] }),
            }
        }
    }
    out
}

/// The name of each icon, once.
pub fn names() -> Vec<String> {
    types().into_iter().map(|t| t.icon).collect::<std::collections::BTreeSet<_>>().into_iter().collect()
}

/// How large it is shown: under `Row`, in the Finder's list and its columns,
/// the lines are fewer and Sekai's sign is two blues with no line round it.
#[derive(Clone, Copy, PartialEq)]
enum At {
    Tiny,
    Row,
    Large,
}

const PAGE: &str = "M14.5 3H38L53 18V55.5A5.5 5.5 0 0 1 47.5 61H14.5A5.5 5.5 0 0 1 9 55.5V8.5A5.5 5.5 0 0 1 14.5 3Z";
const FOLD: &str = "M38 3V13.2A4.8 4.8 0 0 0 42.8 18H53Z";

/// Office's other files, by a disc at the page's upper left: its color and
/// what is on it, as at the lower right in the window, where Sekai's sign is
/// here.
const SIGNS: &[(&str, &str, &str)] = &[
    ("macro", "#A06600", r##"<path d="M.6 -2.2L-1.5 .4H0L-.6 2.2L1.5 -.4H0Z" fill="#fff" stroke="#fff" stroke-width=".5" stroke-linejoin="round"/>"##),
    ("old", "#6B7280", r##"<path d="M0 -1.6V.2L1.2 1" fill="none" stroke="#fff" stroke-width="1.1" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("template", "#7A5AC2", r##"<path d="M-1.9 -1.9H1.9V-.8H-1.9ZM-1.9 0H-.4V1.9H-1.9ZM.6 0H1.9V1.9H.6Z" fill="#fff"/>"##),
    ("open", "#2F855A", r##"<path d="M-1.7 .2L-.5 1.4L1.7 -1.2" fill="none" stroke="#fff" stroke-width="1.1" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("show", "#008686", r##"<path d="M-.9 -1.5L1.6 0L-.9 1.5Z" fill="#fff" stroke="#fff" stroke-width=".5" stroke-linejoin="round"/>"##),
    ("binary", "#64748B", r##"<path d="M-1.5 -1.3V1.3M1.4 -.4V.4A.9 .9 0 0 1 -.1 .4V-.4A.9 .9 0 0 1 1.4 -.4Z" fill="none" stroke="#fff" stroke-width=".95" stroke-linecap="round" stroke-linejoin="round"/>"##),
];

/// The marks that are a page in the window, drawn without it: a page on a page
/// says the same thing twice.
const PLATE: &str = r##"<rect x="1" y="1" width="14" height="14" rx="3.8" fill="{c}" opacity=".36"/>"##;
const OWN: &[(&str, &str, bool, &str)] = &[
    ("ms-word", "#2B5FC0", true, r##"<path transform="translate(4.64 4.4) scale(1.2)" d="M0 0L1.3 6L2.8 1.8L4.3 6L5.6 0" fill="none" stroke="{c}" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("pdf", "#C2413B", true, r##"<g fill="none" stroke="{c}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path transform="translate(2.7 5.75) scale(.75)" d="M0 6V0H2.2A1.75 1.75 0 0 1 2.2 3.5H0"/><path transform="translate(6.95 5.75) scale(.75)" d="M0 0V6H1.6A2.4 2.4 0 0 0 4 3.6V2.4A2.4 2.4 0 0 0 1.6 0Z"/><path transform="translate(11.2 5.75) scale(.75)" d="M3.6 0H0V6M0 3H3"/></g>"##),
    ("text", "#6B7280", false, r##"<g fill="none" stroke="{c}" stroke-width="1.8" stroke-linecap="round"><path d="M2 3.2H14"/><path d="M2 6.4H14M2 9.6H14M2 12.8H9" opacity=".45"/></g>"##),
    ("log", "#7A6A4F", false, r##"<g fill="none" stroke="{c}" stroke-width="1.8" stroke-linecap="round"><path d="M2 3.2H3M2 6.4H3M2 9.6H3M2 12.8H3"/><path d="M6 3.2H14M6 6.4H11.5M6 9.6H14M6 12.8H10" opacity=".45"/></g>"##),
];

/// The icon a sign stands on, and the sign.
fn parted(icon: &str) -> (&str, Option<&'static (&'static str, &'static str, &'static str)>) {
    if !icon.starts_with("ms-") {
        return (icon, None);
    }
    match SIGNS.iter().find(|s| icon.ends_with(&format!("-{}", s.0))) {
        Some(sign) => (&icon[..icon.len() - sign.0.len() - 1], Some(sign)),
        None => (icon, None),
    }
}

/// An icon's mark on its 16 units, and its color.
fn mark(icon: &str) -> Option<(String, String)> {
    if let Some((_, color, plate, drawn)) = OWN.iter().find(|o| o.0 == icon) {
        return Some((format!("{}{drawn}", if *plate { PLATE } else { "" }).replace("{c}", color), color.to_string()));
    }
    let svg = String::from_utf8(icons::load(&format!("{}light/{icon}.svg", icons::files::PREFIX))?.into_owned()).ok()?;
    let inside = svg[svg.find('>')? + 1..svg.rfind("</svg>")?].to_string();
    // One color a mark, and the black and white of its holes' masks.
    let mut colors = std::collections::BTreeMap::new();
    for (at, _) in inside.match_indices('#') {
        if let Some(c) = inside.get(at..at + 7).filter(|c| c[1..].bytes().all(|b| b.is_ascii_hexdigit())) {
            *colors.entry(c.to_uppercase()).or_insert(0) += 1;
        }
    }
    let color = colors.into_iter().max_by_key(|c| c.1)?.0;
    Some((inside, color))
}

/// A color with so much white in it.
fn paler(color: &str, white: f32) -> String {
    let part = |i: usize| u8::from_str_radix(&color[i..i + 2], 16).unwrap_or(0) as f32;
    let [r, g, b] = [1, 3, 5].map(|i| (part(i) * (1. - white) + 255. * white).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The app icon's three pieces (`scripts/icon/icon.html`), on its 100 units.
fn sekai(at: At) -> String {
    if at == At::Large {
        let (pieces, middle) = (r#"<path d="M76 24H26V50Z"/><path d="M24 76H74V50Z"/>"#, r#"<path d="M26 50L50 37.5L74 50L50 62.5Z"/>"#);
        return format!(r##"<g transform="translate(31.5 33.6) scale(.37)" stroke-linejoin="round"><g fill="#fff" stroke="#fff" stroke-width="15">{pieces}{middle}</g><g stroke="#2b2556" stroke-width="4.6"><g fill="#fff">{pieces}</g><g fill="#61ced2">{middle}</g></g><path d="M42.5 50H57.5" stroke="#ffb83e" stroke-width="5" stroke-linecap="round"/></g>"##);
    }
    let (pieces, middle) = (r#"<path d="M77 23H23V51Z"/><path d="M23 77H77V49Z"/>"#, r#"<path d="M25 50L50 37L75 50L50 63Z"/>"#);
    let (by, scale) = if at == At::Tiny { (26.8, 0.43) } else { (33.6, 0.35) };
    format!(r##"<g transform="translate({by} {by}) scale({scale})" stroke-linejoin="round"><g fill="#fff" stroke="#fff" stroke-width="16">{pieces}{middle}</g><g fill="#277580" stroke="#277580" stroke-width="3">{pieces}</g><g fill="#8fdadd">{middle}</g></g>"##)
}

/// The whole of an icon, on 64 units.
fn drawn(icon: &str, at: At) -> Option<String> {
    let (base, sign) = parted(icon);
    let (mark, color) = mark(base)?;
    let (page, fold, tiny) = (paler(&color, 0.83), paler(&color, 0.55), at == At::Tiny);
    let (edge, edge_w) = if tiny { (0.28, 1.6) } else { (0.17, 0.7) };
    let fold_edge = if tiny { "" } else { r##" stroke="#0b1a2b" stroke-opacity=".12" stroke-width=".6""## };
    let (x, y, by) = if tiny { (12., 13., 2.) } else { (15., 18.5, 1.75) };
    let sign = match sign {
        Some((_, ink, _)) if tiny => format!(r##"<circle cx="13" cy="10" r="8" fill="{ink}" stroke="#fff" stroke-width="2.4"/>"##),
        Some((_, ink, what)) => format!(r##"<g transform="translate(12.5 11.5)"><circle r="8.4" fill="#fff"/><circle r="6.8" fill="{ink}"/><g transform="scale(1.8)">{what}</g></g>"##),
        None => String::new(),
    };
    Some(format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64"><path d="{PAGE}" fill="{page}" stroke="#0b1a2b" stroke-opacity="{edge}" stroke-width="{edge_w}"/><path d="{FOLD}" fill="{fold}"{fold_edge}/><g transform="translate({x} {y}) scale({by})">{mark}</g>{sign}{}</svg>"##,
        sekai(at)
    ))
}

/// An icon's pictures, each under the name `iconutil` knows it by. None is
/// kept twice, and none is over 512 pixels: a flat drawing loses nothing the
/// eye finds by being stretched past that, and at 1,024 these alone were half
/// of 30 MB.
pub fn pictures(icon: &str) -> Option<Vec<(String, Vec<u8>)>> {
    let mut out = Vec::new();
    for (points, at, scales) in [(16u32, At::Tiny, &[1, 2][..]), (32, At::Row, &[1, 2]), (128, At::Large, &[1, 2]), (256, At::Large, &[2])] {
        let tree = usvg::Tree::from_str(&drawn(icon, at)?, &usvg::Options::default()).ok()?;
        for &scale in scales {
            let side = points * scale;
            let mut map = tiny_skia::Pixmap::new(side, side)?;
            let by = side as f32 / 64.;
            resvg::render(&tree, tiny_skia::Transform::from_scale(by, by), &mut map.as_mut());
            out.push((format!("icon_{points}x{points}{}.png", if scale == 2 { "@2x" } else { "" }), packed(map)?));
        }
    }
    Some(out)
}

/// As a PNG, packed as small as it goes.
fn packed(map: tiny_skia::Pixmap) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut png = png::Encoder::new(&mut out, map.width(), map.height());
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.set_compression(png::Compression::High);
    png.set_filter(png::Filter::Adaptive);
    let mut to = png.write_header().ok()?;
    let plain = map.pixels().iter().map(|p| p.demultiply());
    to.write_image_data(&plain.flat_map(|c| [c.red(), c.green(), c.blue(), c.alpha()]).collect::<Vec<_>>()).ok()?;
    to.finish().ok()?;
    Some(out)
}

/// All that the icons are drawn from, as one number: the same, they are the
/// same.
pub fn stamp() -> String {
    let mut sum = 0xcbf29ce484222325u64;
    for icon in names() {
        for at in [At::Tiny, At::Row, At::Large] {
            for b in icon.bytes().chain(drawn(&icon, at).unwrap_or_default().bytes()) {
                sum = (sum ^ b as u64).wrapping_mul(0x100000001b3);
            }
        }
    }
    format!("{sum:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the bundle says it opens: every kind Sekai shows, by its
    /// extensions, and the icon they have there. Their rank is `None`: ranked
    /// `Alternate`, the app registered last came before the one a person's
    /// `.rs` or `.toml` opened with, where nobody had chosen one. With `None` a
    /// kind is Sekai's once the person says so, and wears its icon then and
    /// not before.
    fn document_types() -> String {
        let one = |t: &Type| {
            let exts: String = t.exts.iter().map(|e| format!("<string>{e}</string>")).collect();
            let name = t.name.replace('&', "&amp;").replace('<', "&lt;");
            format!("    <dict>\n      <key>CFBundleTypeName</key><string>{name}</string>\n      <key>CFBundleTypeRole</key><string>Editor</string>\n      <key>LSHandlerRank</key><string>None</string>\n      <key>CFBundleTypeIconFile</key><string>documents/{}.icns</string>\n      <key>CFBundleTypeExtensions</key><array>{exts}</array>\n    </dict>\n", t.icon)
        };
        format!("  <key>CFBundleDocumentTypes</key>\n  <array>\n{}  </array>\n", types().iter().map(one).collect::<String>())
    }

    /// `macos/Info.plist` names the kinds the table has. With
    /// `SEKAI_WRITE_PLIST=1` it is written so.
    #[test]
    fn the_bundle_opens_the_kinds_there_are() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../sekai-app/macos/Info.plist");
        // Windows may have checked it out with its own line ends.
        let now = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
        let head = now.split("  <key>CFBundleDocumentTypes</key>").next().unwrap().trim_end_matches("</dict>\n</plist>\n").to_string();
        let want = format!("{head}{}</dict>\n</plist>\n", document_types());
        if std::env::var_os("SEKAI_WRITE_PLIST").is_some() {
            std::fs::write(path, &want).unwrap();
            return;
        }
        assert!(now == want, "macos/Info.plist is not what kinds.rs says: SEKAI_WRITE_PLIST=1 cargo test -p document-icons");
    }

    /// Every extension has an icon of its kind's, and none is claimed twice.
    #[test]
    fn every_kind_has_an_icon() {
        let mut had = std::collections::HashSet::new();
        for t in types() {
            assert!(t.icon != "_file", "{} has no icon: {:?}", t.name, t.exts);
            for ext in &t.exts {
                assert!(had.insert(*ext), ".{ext} is claimed twice");
            }
            for at in [At::Tiny, At::Row, At::Large] {
                let svg = drawn(&t.icon, at).unwrap_or_else(|| panic!("{} is not drawn", t.icon));
                assert!(usvg::Tree::from_str(&svg, &usvg::Options::default()).is_ok(), "{}", t.icon);
            }
        }
        for kind in sekai_core::kinds::KINDS.iter().filter(|k| k.ours) {
            assert!(kind.exts.iter().all(|e| had.contains(e)), "{}", kind.name);
        }
    }

    /// A page is not drawn on a page: a mark that is one in the window has its
    /// own here (`OWN`).
    #[test]
    fn no_mark_is_a_page() {
        // The page drawn for the window, and Kubai's file with its lines.
        const PAGES: [&str; 2] = ["M2.5 4.6Q2.5 1 6 1H8.8", "M5 5.875C5 5.53 5.28 5.25 5.625 5.25"];
        let found: Vec<String> = names().into_iter().filter(|n| mark(parted(n).0).is_some_and(|m| PAGES.iter().any(|p| m.0.contains(p)))).collect();
        assert!(found.is_empty(), "{found:?}");
    }
}
