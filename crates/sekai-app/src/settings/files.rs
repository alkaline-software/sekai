//! Files: how a file that shows two ways opens, whether the files open at
//! the last quit come back, the check on a person's writing, and the form a
//! language is put in as it is saved.

use super::*;

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

/// The formatters' programs this machine lacks, looked for off the
/// window's thread when the page is first drawn (`None` until then), and
/// those being fetched, with the bytes so far, or whose fetch failed.
#[derive(Default)]
pub(crate) struct FormatterState {
    lack: Option<HashMap<&'static str, &'static str>>,
    looking: bool,
    /// Asked for while a look ran: it may have begun before a program came.
    again: bool,
    fetching: HashMap<&'static str, Arc<AtomicU64>>,
    failed: HashSet<&'static str>,
}

impl Shell {
    pub(super) fn files_rows(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme().clone();
        let app = self.cfg.app.clone();
        let opens = div().w(CONTROL_W).child(self.motion.segmented(
            "file-view",
            vec![("rendered", "icons/eye.svg", t("Rendered").into()), ("raw", "icons/file-code.svg", t("Raw").into())],
            if app.file_view == "raw" { "raw" } else { "rendered" },
            true,
            Rc::new(|this: &mut Self, key, _, cx| this.change(|c| c.app.file_view = key.to_string(), cx)),
            cx,
        ));
        let browser = div().w(CONTROL_W).child(self.motion.segmented(
            "file-browser",
            vec![("builtin", "icons/folder-open.svg", t("Built-in").into()), (crate::browser::SYSTEM, "icons/device-desktop.svg", t("The System's").into())],
            if app.file_browser == crate::browser::SYSTEM { crate::browser::SYSTEM } else { "builtin" },
            true,
            Rc::new(|this: &mut Self, key, _, cx| this.change(|c| c.app.file_browser = key.to_string(), cx)),
            cx,
        ));
        let made = file_browser::places_made(cx);
        let places = choice_pill("places-reset", "icons/rotate.svg", t("Reset"), Press::Quiet, !made, &theme).when(made, |d| {
            d.on_click(cx.listener(|_, _, _, cx| {
                file_browser::places_reset(cx);
                cx.notify();
            }))
        });
        let reopen = self.motion.switch("reopen", app.reopen, Rc::new(|this: &mut Self, on, _, cx| this.change(|c| c.app.reopen = on, cx)), cx);
        let office = self.office_face(cx).into_any_element();
        vec![
            group(None, None, vec![line(t("Open as").into(), None, opens.into_any_element(), &theme), line(t("Reopen files from last time").into(), None, reopen, &theme)], &theme),
            group(Some(t("File browser").into()), None, vec![line(t("Open and save with").into(), None, browser.into_any_element(), &theme), line(t("Pinned folders").into(), None, places.into_any_element(), &theme)], &theme),
            group(Some(t("Fonts of Office documents").into()), None, vec![office], &theme),
        ]
    }

    /// What helps a person write: the check and what comes next.
    pub(super) fn writing_rows(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        use sekai_core::check;
        let theme = cx.theme().clone();
        let app = self.cfg.app.clone();
        let checks = self.motion.switch("check-writing", app.check_writing, Rc::new(|this: &mut Self, on, _, cx| this.change(|c| c.app.check_writing = on, cx)), cx);
        let language = check::LANGUAGES.iter().find(|(key, _)| *key == app.writing_language).map_or("English (US)", |(_, name)| name);
        // Dim and deaf with the check off, in its place.
        let language = self.drop_control("writing-language", t(language).into(), None, app.check_writing, cx);
        vec![
            group(None, None, vec![line(t("Check spelling and grammar").into(), None, checks, &theme), line(t("Language").into(), None, language, &theme)], &theme),
            self.suggest_group(cx),
        ]
    }

    /// The form a language is put in as it is saved.
    pub(super) fn code_rows(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        use sekai_core::format;
        let theme = cx.theme().clone();
        let dark = theme.mode.is_dark();
        let app = self.cfg.app.clone();
        let formats = self.motion.switch("format-on-save", app.format_on_save, Rc::new(|this: &mut Self, on, _, cx| this.change(|c| c.app.format_on_save = on, cx)), cx);
        if self.set.formatters.lack.is_none() {
            self.formatters_look(cx);
        }
        let languages: Vec<AnyElement> = format::LANGS
            .chunks(2)
            .map(|pair| {
                let mut row = h_flex().w_full();
                for (ix, lang) in pair.iter().enumerate() {
                    let get = self.formatter_pill(lang.key, cx);
                    // Off, pale and deaf while its program is not here:
                    // turned on, it would leave the file as typed.
                    let missing = self.set.formatters.lack.as_ref().is_some_and(|lack| lack.contains_key(lang.key));
                    let on = !missing && app.format_langs.iter().any(|l| l == lang.key);
                    let key = lang.key;
                    let switch = self.motion.switch_live(
                        lang.key,
                        on,
                        !missing,
                        Rc::new(move |this: &mut Self, on, _, cx| {
                            this.change(
                                |c| {
                                    c.app.format_langs.retain(|l| l != key);
                                    if on {
                                        c.app.format_langs.push(key.to_string());
                                    }
                                },
                                cx,
                            )
                        }),
                        cx,
                    );
                    row = row.child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .h(px(40.))
                            .px(px(14.))
                            .gap(px(9.))
                            .items_center()
                            .when(ix > 0, |d| d.border_l_1().border_color(theme.border))
                            .child(icons::icon(icons::files::path(lang.file, dark), px(16.)).flex_shrink_0())
                            .child(h_flex().flex_1().min_w_0().gap(px(7.)).items_baseline().child(div().flex_shrink_0().text_size(px(13.)).child(t(lang.name))).when(get.is_none(), |d| d.child(div().min_w_0().truncate().text_size(px(11.5)).text_color(theme.muted_foreground).child(lang.by))))
                            // A formatter this machine lacks: the pill in
                            // its name's place, naming it.
                            .children(get)
                            .child(switch),
                    );
                }
                row.when(pair.len() == 1, |d| d.child(div().flex_1().min_w_0().h(px(40.)).px(px(14.)).border_l_1().border_color(theme.border))).into_any_element()
            })
            .collect();
        vec![
            div().child(group(Some(t("Format on save").into()), Some(formats), languages, &theme)).when(!app.format_on_save, |d| d.child(div())).opacity(if app.format_on_save { 1. } else { 0.75 }).into_any_element(),
        ]
    }

    /// The programs looked for again as the Files page is shown or its
    /// window comes to the front: one installed from a terminal (Prettier)
    /// is found there.
    pub(crate) fn formatters_due(&mut self, cx: &mut Context<Self>) {
        if self.settings_section == "code" && self.set.formatters.lack.is_some() {
            self.formatters_look(cx);
        }
    }

    /// Which formatters' programs this machine lacks, looked for on a
    /// thread: a look is a few hundred files' stats. A program that has
    /// come since the last look, fetched here or installed by hand, turns
    /// its languages on: it was had to format them.
    fn formatters_look(&mut self, cx: &mut Context<Self>) {
        if self.set.formatters.looking {
            self.set.formatters.again = true;
            return;
        }
        self.set.formatters.looking = true;
        let look = cx.background_spawn(async move { sekai_core::format::LANGS.iter().filter_map(|l| sekai_core::format::missing_program(l.key).map(|p| (l.key, p))).collect::<HashMap<_, _>>() });
        cx.spawn(async move |this, cx| {
            let lack = look.await;
            let _ = this.update(cx, |this, cx| {
                this.set.formatters.looking = false;
                if std::mem::take(&mut this.set.formatters.again) {
                    this.formatters_look(cx);
                }
                let came: Vec<&'static str> = this.set.formatters.lack.as_ref().map(|was| was.keys().filter(|k| !lack.contains_key(*k)).copied().collect()).unwrap_or_default();
                this.set.formatters.lack = Some(lack);
                if !came.is_empty() {
                    this.change(
                        |c| {
                            for key in &came {
                                if !c.app.format_langs.iter().any(|l| l == key) {
                                    c.app.format_langs.push(key.to_string());
                                }
                            }
                        },
                        cx,
                    );
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// A language's formatter where this machine lacks its program: a
    /// pill that fetches it from its own release, its line along the
    /// pill's foot as it comes; or, for one that comes with other tools,
    /// what it needs, opening the page that says how it is had.
    fn formatter_pill(&self, key: &'static str, cx: &mut Context<Self>) -> Option<AnyElement> {
        let program = *self.set.formatters.lack.as_ref()?.get(key)?;
        let entry = sekai_core::formatters::named(program)?;
        let theme = cx.theme().clone();
        let id: SharedString = format!("formatter-{key}").into();
        if let Some(source) = entry.source() {
            let came = self.set.formatters.fetching.get(program).map(|n| (n.load(Ordering::Relaxed) as f32 / source.bytes.max(1) as f32).clamp(0., 1.));
            let failed = self.set.formatters.failed.contains(program);
            let (icon, words): (&'static str, SharedString) = match (came, failed) {
                (Some(part), _) => ("icons/download.svg", tf("Downloading… {percent}%", &[("percent", &((part * 100.).round() as u32))]).into()),
                (None, true) => ("icons/triangle-alert.svg", t("Download failed").into()),
                (None, false) => ("icons/download.svg", tf("Download {name}", &[("name", &entry.name)]).into()),
            };
            let size = super::fonts::size_of_pack(source.bytes);
            let pill = choice_pill(id, icon, words, Press::Quiet, false, &theme)
                .tooltip(move |window, cx| crate::widgets::tip(size.clone(), window, cx))
                .relative()
                .overflow_hidden()
                .when_some(came, |d, came| d.cursor_default().child(div().absolute().left_0().bottom_0().h(px(2.)).w(relative(came.max(0.02))).bg(theme.primary)))
                .when(came.is_none(), |d| d.on_click(cx.listener(move |this, _, _, cx| this.formatter_fetch(program, cx))));
            return Some(pill.into_any_element());
        }
        let needs = entry.needs.as_ref()?;
        let (home, how) = (entry.home, needs.how);
        let said: SharedString = [tf("Needs {program}", &[("program", &needs.program)]).to_string(), how.to_string()].iter().filter(|l| !l.is_empty()).cloned().collect::<Vec<_>>().join("\n").into();
        let pill = choice_pill(id, "icons/external-link.svg", entry.name, Press::Quiet, false, &theme)
            .on_click(move |_, _, cx| crate::sys::go(home, cx))
            .tooltip(move |window, cx| crate::widgets::tip(said.clone(), window, cx));
        Some(pill.into_any_element())
    }

    /// A formatter's program fetched off the window's thread
    /// (`sekai_core::formatters`); its row looked at again once it is here.
    fn formatter_fetch(&mut self, program: &'static str, cx: &mut Context<Self>) {
        let Some(entry) = sekai_core::formatters::named(program) else { return };
        if self.set.formatters.fetching.contains_key(program) {
            return;
        }
        self.set.formatters.failed.remove(program);
        let came = Arc::new(AtomicU64::new(0));
        self.set.formatters.fetching.insert(program, came.clone());
        cx.notify();
        let fetch = cx.background_spawn(async move { sekai_core::formatters::fetch(entry, &|n, _| came.store(n, Ordering::Relaxed)) });
        let ticking = Arc::new(AtomicBool::new(true));
        let ticks = ticking.clone();
        cx.spawn(async move |this, cx| {
            while ticks.load(Ordering::Relaxed) {
                cx.background_executor().timer(Duration::from_millis(120)).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let got = fetch.await;
            ticking.store(false, Ordering::Relaxed);
            let _ = this.update(cx, |this, cx| {
                this.set.formatters.fetching.remove(program);
                match got {
                    Ok(_) => this.formatters_look(cx),
                    Err(e) => {
                        eprintln!("sekai: {program} was not fetched: {e}");
                        this.set.formatters.failed.insert(program);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn writing_languages(&self) -> Vec<Entry> {
        sekai_core::check::LANGUAGES.iter().map(|(key, name)| Entry::Choice { id: (*key).into(), icon: "icons/globe.svg", label: t(name).into(), picture: false, chosen: self.cfg.app.writing_language == *key }).collect()
    }
}
