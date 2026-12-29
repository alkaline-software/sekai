//! The settings window (⌘,): a window of its own, as the Mac's own
//! settings are. The rail of sections at its left under the traffic
//! lights; at its right the chosen section's name in the window's top,
//! level with the traffic lights, over its groups, each a card of rows
//! with a name at the left and a control at the right.
//!
//! The window draws the main view's own state (`SettingsView` renders
//! `Shell::render_settings`), so every listener on it is the main view's
//! and a change shows in both windows at once. Every section fits the
//! window as it opens; the page scrolls only for a window made smaller.
//!
//! The window's size, its rail, its groups, rows and fields, and the order of
//! its sections are the studio's (`settings_panel`); the rows are Sekai's.

mod default_apps;
mod files;
mod fonts;
mod shortcuts;
mod suggest;

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::tooltip::ManagedTooltipExt as _;
use gpui_component::{h_flex, v_flex, ActiveTheme as _, Icon, Sizable as _};

use sekai_core::config::Config;
use sekai_core::update;
use settings_panel::{group, line, line_noted, passing, rail_ground, APART, CONTROL_H, CONTROL_W, FOOT, LEAST, NOTE_FOR, PAGE_X, RAIL_ROW, RAIL_W, SIZE, TOP_H};

use crate::widgets::{chosen, hover_layer, lit, mix, weighted, Lights as _};
use crate::i18n::{phrase, t, tf, weave};
use crate::menu::Entry;
use crate::shell::{Escape, OpenSettings, Outcome, Shell};
use crate::mark::{kanji, wordmark};
use crate::widgets::{choice_pill, page_in, small_pill, tip, Press};

/// About's name in kanji.
const KANJI: Option<&str> = Some("世界");
/// The product's site, for About's first pill, once it has one.
const SITE: Option<&str> = None;
/// How long the settings take to fade into a new language.
const LANG_FADE: Duration = Duration::from_millis(240);
/// Controls whose words change with their state, each in one width that
/// holds its longest words in every language, so a press that changes the
/// words moves no edge (`docs/design.md`, A press moves nothing).
const UPDATE_W: Pixels = px(224.);
const LANG_W: Pixels = px(128.);
pub const SETTINGS_CONTEXT: &str = "Settings";

/// What the settings hold between draws.
pub(crate) struct State {
    /// The window's own focus, where the keyboard goes back to.
    pub(crate) focus: Option<FocusHandle>,
    fonts: fonts::FontState,
    formatters: files::FormatterState,
    suggest: suggest::SuggestState,
    apps: default_apps::AppsState,
    /// The group of kinds Default apps shows, and whose keys Shortcuts does.
    apps_group: sekai_core::kinds::Group,
    keys_of: shortcuts::Keys,
    /// What a choice beside the title shows, as it is changed for another,
    /// and how far down the one before was scrolled.
    keys_swap: crate::widgets::Swap<shortcuts::Keys>,
    apps_swap: crate::widgets::Swap<sekai_core::kinds::Group>,
    went_at: Pixels,
    /// The command waiting for its new keys, the modifiers held meanwhile,
    /// and what was said of keys it would not take.
    shortcut_rec: Option<&'static str>,
    shortcut_held: Modifiers,
    shortcut_refused: Option<(&'static str, String, Instant)>,
    /// The person's name, as it is typed.
    pub(crate) name: Option<Entity<gpui_component::input::InputState>>,
}

impl Default for State {
    fn default() -> Self {
        Self { focus: None, fonts: Default::default(), formatters: Default::default(), suggest: Default::default(), apps: Default::default(), apps_group: sekai_core::kinds::Group::Office, keys_of: Default::default(), keys_swap: Default::default(), apps_swap: Default::default(), went_at: px(0.), shortcut_rec: None, shortcut_held: Modifiers::default(), shortcut_refused: None, name: None }
    }
}

/// The sections in the rail's order: key, name, icon. What every product has
/// is the same in all of them (`settings_panel::amiss`).
pub const SECTIONS: &[(&str, &str, &str)] = &[
    ("general", phrase("General"), "icons/settings.svg"),
    ("fonts", phrase("Fonts"), "icons/typography.svg"),
    ("writing", phrase("Writing"), "icons/pencil.svg"),
    ("files", phrase("Files"), "icons/files.svg"),
    ("apps", phrase("Default apps"), "icons/app-window.svg"),
    ("shortcuts", phrase("Shortcuts"), "icons/keyboard.svg"),
    ("about", phrase("About"), "icons/info.svg"),
];

/// A section by its key, the first when there is none of that name: a script's.
pub fn section_named(key: &str) -> &'static str {
    SECTIONS.iter().find(|(k, _, _)| *k == key).map_or(SECTIONS[0].0, |(k, _, _)| k)
}

/// The settings window's root: the main view's settings, drawn in a
/// window of their own.
pub struct SettingsView {
    shell: WeakEntity<Shell>,
    focus: FocusHandle,
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::widgets::drawing(window, cx);
        let focus = self.focus.clone();
        match self.shell.upgrade() {
            Some(s) => s.update(cx, |s, cx| s.render_settings(focus, window, cx)),
            None => div().into_any_element(),
        }
    }
}

impl SettingsView {
    /// Draws this window's settings from now on, and the next one's when it
    /// is closed: the settings are the app's, and go with its last window.
    fn take(&mut self, s: &Entity<Shell>, window: &mut Window, cx: &mut Context<Self>) {
        self.shell = s.downgrade();
        cx.observe(s, |_, _, cx| cx.notify()).detach();
        let (focus, handle) = (self.focus.clone(), window.window_handle());
        s.update(cx, |s, cx| {
            s.settings = Some(handle);
            s.set.focus = Some(focus);
            s.settings_inputs(window, cx);
            s.apps_due(cx);
            s.formatters_due(cx);
            s.suggest_ask(cx);
        });
        cx.observe_release_in(s, window, |this, was, window, cx| match crate::windows::latest(cx) {
            Some((next, _)) => {
                next.update(cx, |s, _| s.settings_section = was.settings_section);
                this.take(&next, window, cx);
                cx.notify();
            }
            None => window.remove_window(),
        })
        .detach();
    }
}

/// Show the settings, centered as a Mac's settings window opens: at the first
/// section every time, or at the one what was pressed leads to. Open already,
/// they come forward and stay where they are. There is one window of them for
/// the whole app, whichever window asks.
pub fn open(shell: WeakEntity<Shell>, section: Option<&'static str>, cx: &mut App) {
    let there = crate::windows::all(cx).into_iter().map(|(s, _)| s).find(|s| s.read(cx).settings.is_some_and(|w| cx.windows().contains(&w)));
    let Some(s) = there.or_else(|| shell.upgrade()) else { return };
    let open = s.read(cx).settings.is_some_and(|w| cx.windows().contains(&w));
    if let Some(section) = section.or((!open).then_some(SECTIONS[0].0)) {
        s.update(cx, |s, cx| s.settings_at(section, cx));
    }
    if let Some(handle) = s.read(cx).settings {
        if handle.update(cx, |_, window, _| window.activate_window()).is_ok() {
            // The section asked for may be another, and the window may
            // have been in front already: no activation to look again on.
            s.update(cx, |s, cx| {
                s.apps_due(cx);
                s.formatters_due(cx);
                s.suggest_ask(cx);
            });
            return;
        }
    }
    let bounds = Bounds::centered(None, SIZE, cx);
    let titlebar = if cfg!(target_os = "macos") {
        TitlebarOptions { title: Some(t("Settings").into()), appears_transparent: true, traffic_light_position: Some(point(px(17.), px(19.))) }
    } else {
        TitlebarOptions { title: Some(t("Settings").into()), appears_transparent: false, traffic_light_position: None }
    };
    let weak = s.downgrade();
    let opened = cx.open_window_sync(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(titlebar),
            window_min_size: Some(LEAST),
            app_id: Some("Sekai".into()),
            // The top is the app's to drag by: left to AppKit, a press on
            // a control there moved the window.
            app_owns_titlebar_drag: true,
            ..Default::default()
        },
        move |window, cx| {
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            let view = cx.new(|cx| {
                // The system's own settings may have changed an app while
                // another window was in front.
                cx.observe_window_activation(window, |this: &mut SettingsView, window, cx| {
                    if window.is_window_active() {
                        let _ = this.shell.update(cx, |s, cx| {
                            s.apps_due(cx);
                            s.formatters_due(cx);
                            s.suggest_ask_again(cx);
                        });
                    }
                })
                .detach();
                let mut view = SettingsView { shell: weak.clone(), focus };
                if let Some(s) = weak.upgrade() {
                    view.take(&s, window, cx);
                }
                view
            });
            cx.new(|cx| gpui_component::Root::new(view, window, cx))
        },
    );
    match opened {
        Ok(handle) => {
            let _ = handle.update(cx, |_, window, _| {
                if std::env::var_os("SEKAI_GO").is_some() {
                    crate::sys::keep_on_top(window);
                }
                window.activate_window();
            });
        }
        Err(e) => eprintln!("sekai: could not open the settings: {e}"),
    }
}

impl Shell {
    pub(crate) fn render_settings(&mut self, focus: FocusHandle, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let lang_fade = self.lang_at.map(|at| crate::widgets::run(at, LANG_FADE)).filter(|(_, moving)| *moving).map(|(t, _)| t);
        let section = self.settings_section;
        let rows = match section {
            "fonts" => self.fonts_rows(cx),
            "writing" => self.writing_rows(cx),
            "files" => self.files_rows(cx),
            "shortcuts" => self.shortcut_rows(cx),
            "apps" => self.apps_rows(cx),
            "about" => self.about_rows(cx),
            _ => self.general_rows(cx),
        };
        let title = SECTIONS.iter().find(|(k, _, _)| *k == section).map(|(_, name, _)| t(name)).unwrap_or(t("General"));
        let aside = match section {
            "general" => Some(self.language_pill(cx)),
            "fonts" => self.fetch_all_pill(cx),
            "shortcuts" => Some(self.keys_choice(cx)),
            "apps" if crate::defaults::CAN_SET => Some(self.finder_pill(cx)),
            _ => None,
        };
        // A press on it is no drag of the window's top.
        let aside = aside.map(|a| div().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(a).into_any_element());
        let kinds = (section == "apps" && crate::defaults::CAN_SET).then(|| self.kinds_choice(cx));
        let font_list = (section == "fonts").then(|| self.render_font_list(window, cx)).flatten();
        let pick = Rc::new(|this: &mut Self, what: &'static str, id: SharedString, window: &mut Window, cx: &mut Context<Self>| this.settings_pick(what, id, window, cx));
        let close = Rc::new(|this: &mut Self, cx: &mut Context<Self>| {
            this.menus.close(cx);
            cx.notify();
        });
        let ours = |m: &crate::menu::Menu| ["language", "writing-language", "suggest-model", "app"].contains(&m.what);
        let menu = if self.menus.open.as_ref().is_some_and(ours) || (self.menus.open.is_none() && self.menus.gone.as_ref().is_some_and(|(m, _)| ours(m))) { self.menus.render(pick, close, cx) } else { None };
        div()
            .id("settings-window")
            .key_context(SETTINGS_CONTEXT)
            .track_focus(&focus)
            .size_full()
            .relative()
            .bg(theme.popover)
            .text_color(theme.foreground)
            .text_size(px(13.))
            // Escape puts away a list open here, and with none open closes
            // the window, as ⌘W does.
            .on_action(cx.listener(|this, _: &Escape, window, cx| {
                if this.menus.open.is_some() {
                    this.menus.close(cx);
                    cx.notify();
                } else {
                    window.remove_window();
                }
            }))
            .on_action(cx.listener(|_, _: &crate::CloseWindow, window, _| window.remove_window()))
            .on_action(cx.listener(|_, _: &crate::shell::CloseTab, window, _| window.remove_window()))
            // A press elsewhere stops the wait for a command's new keys.
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                if this.set.shortcut_rec.take().is_some() {
                    cx.notify();
                }
            }))
            .on_modifiers_changed(cx.listener(|this, e: &ModifiersChangedEvent, _, cx| {
                if this.set.shortcut_rec.is_some() {
                    this.set.shortcut_held = e.modifiers;
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|_, _: &OpenSettings, window, _| window.activate_window()))
            .child(
                h_flex()
                    .size_full()
                    .items_stretch()
                    // A new language is faded into, rail and page alike, off
                    // the change's own clock: an animation keyed on it gave
                    // every element of the settings a new id, and the page's
                    // own coming played again under the fade (`docs/design.md`,
                    // A motion keeps no id).
                    .when_some(lang_fade, |d, t| d.opacity(t).child(crate::widgets::next_frame()))
                    .child(self.settings_rail(cx))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .child(drag_region(settings_panel::top(
                                page_in(format!("title-{section}"), h_flex().h(TOP_H).flex_shrink_0().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(title)),
                                aside,
                                crate::csd::room(window, cx).1,
                            )))
                            // Which kinds are shown stays over them as they scroll.
                            .children(kinds.map(|k| div().flex_shrink_0().px(PAGE_X).pb(px(12.)).child(page_in("kinds-of", div().w_full().child(k)))))
                            // One pane: the settings have no gesture to route.
                            .child({
                                v_flex()
                                    .relative()
                                    .flex_1()
                                    .min_h_0()
                                    .child(v_flex().id("settings-body").flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.settings_scroll).px(PAGE_X).pt(px(2.)).pb(FOOT).child(page_in(format!("page-{section}"), v_flex().gap(APART).children(rows))))
                                    .vertical_scrollbar(&self.settings_scroll)
                                    .children(self.render_notice(true, cx))
                            }),
                    ),
            )
            .children(font_list)
            .children(menu)
            .children(self.render_field_menu(window, cx))
            .children(crate::csd::chrome(window, TOP_H / 2. - px(12.), |window, _| window.remove_window(), cx))
            .into_any_element()
    }

    /// The rail of sections, under the traffic lights: an icon and a name
    /// a section, the chosen one on a plate. A section with something
    /// waiting wears a dot in the accent. Its empty room drags the window.
    fn settings_rail(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let current = self.settings_section;
        let waiting = self.update.found.is_some();
        drag_region(v_flex().w(RAIL_W).h_full().flex_shrink_0().pt(TOP_H).px(px(10.)).gap(px(2.)).bg(rail_ground(&theme)).border_r_1().border_color(theme.border))
            .children(SECTIONS.iter().map(|(key, label, icon)| {
                let active = *key == current;
                let key: &'static str = key;
                let there = chosen(&format!("settings-nav-{key}"), active);
                h_flex()
                    .id(SharedString::from(format!("settings-nav-{key}")))
                    .h(RAIL_ROW)
                    .px(px(10.))
                    .gap(px(9.))
                    .items_center()
                    .rounded(px(8.))
                    .cursor_pointer()
                    .lights_or(format!("settings-nav-{key}"), active, theme.sidebar_accent.opacity(0.6), theme.sidebar_accent)
                    // A press on a section is not a drag of the window.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.settings_section != key {
                            this.settings_section = key;
                            this.settings_scroll.set_offset(point(px(0.), px(0.)));
                            this.menus.close(cx);
                            this.set.shortcut_rec = None;
                            this.apps_due(cx);
                            this.formatters_due(cx);
                            this.suggest_ask(cx);
                        }
                        cx.notify();
                    }))
                    .child(Icon::default().path(*icon).with_size(px(15.)).text_color(mix(theme.muted_foreground, theme.foreground, there)))
                    .child(div().flex_1().min_w_0().text_size(px(13.)).child(weighted(t(label), there, theme.foreground, theme.sidebar_foreground)))
                    .when(key == "about" && waiting, |d| d.child(div().size(px(7.)).rounded_full().bg(theme.primary)))
            }))
            .into_any_element()
    }

    /// The person, how the app looks, and what is the app's own.
    fn general_rows(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme().clone();
        let looks = div().w(CONTROL_W).child(self.motion.segmented(
            "appearance",
            vec![("system", "icons/device-desktop.svg", t("System").into()), ("light", "icons/sun.svg", t("Light").into()), ("dark", "icons/moon.svg", t("Dark").into())],
            match self.cfg.app.appearance.as_str() {
                "light" => "light",
                "dark" => "dark",
                _ => "system",
            },
            true,
            Rc::new(|this: &mut Self, key, window, cx| {
                this.cfg.app.appearance = key.to_string();
                this.kept(Config::edit(|c| c.app.appearance = key.to_string()), cx);
                crate::look::apply(key, Some(window), cx);
                cx.notify();
            }),
            cx,
        ));
        let dark = theme.mode.is_dark();
        let chosen = crate::look::accent(&self.cfg.app.accent).key;
        // The first and the last at the ends of the controls' room, as a
        // choice of three has its own.
        let swatches = h_flex().w(CONTROL_W).justify_between().children(crate::look::offered().map(|a| {
            let key = a.key;
            let color = Rgba::try_from(crate::look::accent_hex(key, dark)).map(Hsla::from).unwrap_or(theme.primary);
            div()
                .id(SharedString::from(format!("accent-{key}")))
                .size(px(22.))
                .rounded_full()
                .bg(color)
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                // The chosen one is marked by a ring inside it, so every
                // disc is one size and the row's ends are its first and last.
                .when(key == chosen, |d| d.child(div().size(px(14.)).rounded_full().border_2().border_color(Rgba::try_from(crate::look::accent_ink(key, dark)).map(Hsla::from).unwrap_or(theme.background))))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.cfg.app.accent = key.to_string();
                    this.kept(Config::edit(|c| c.app.accent = key.to_string()), cx);
                    crate::look::install(&this.cfg.app, cx);
                    let appearance = this.cfg.app.appearance.clone();
                    crate::look::apply(&appearance, Some(window), cx);
                    cx.notify();
                }))
        }));
        let accent_name = t(crate::look::accent(&self.cfg.app.accent).name);
        let name = settings_panel::field(&theme).children(self.set.name.as_ref().map(|i| gpui_component::input::Input::new(i).appearance(false).bordered(false).px_0().text_size(px(13.))));
        let browser = self.browser_row(cx);
        vec![
            group(Some(t("You").into()), None, vec![line(t("Name"), None, name.into_any_element(), &theme)], &theme),
            group(
                Some(t("Appearance").into()),
                None,
                vec![line(t("Theme"), None, looks.into_any_element(), &theme), line(t("Accent"), Some(accent_name.into_any_element()), swatches.into_any_element(), &theme)],
                &theme,
            ),
            group(Some(t("App").into()), None, vec![browser], &theme),
        ]
    }

    /// Which file browser opens and saves, and before it a button that puts
    /// the folders pinned in the studio's back, pale while none is.
    fn browser_row(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let made = file_browser::places_made(cx);
        let id = "places-reset";
        let reset = div()
            .id(id)
            .size(CONTROL_H)
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .border_1()
            .border_color(theme.foreground.opacity(0.16))
            .managed_tooltip(|window, cx| tip(t("Reset Pinned Folders"), window, cx))
            .child(Icon::default().path(if made { crate::widgets::lively(id, "icons/rotate.svg") } else { "icons/rotate.svg".into() }).with_size(px(14.)))
            .map(|d| if !made { d.opacity(0.4) } else {
                d.cursor_pointer().lights(id, theme.foreground.opacity(0.06)).on_click(cx.listener(|_, _, _, cx| {
                    file_browser::places_reset(cx);
                    cx.notify();
                }))
            });
        let choice = div().w(CONTROL_W).child(self.motion.segmented(
            "file-browser",
            vec![("builtin", "icons/folder-open.svg", t("Built-in").into()), (crate::browser::SYSTEM, "icons/device-desktop.svg", t("The System's").into())],
            if self.cfg.app.file_browser == crate::browser::SYSTEM { crate::browser::SYSTEM } else { "builtin" },
            true,
            Rc::new(|this: &mut Self, key, _, cx| this.change(|c| c.app.file_browser = key.to_string(), cx)),
            cx,
        ));
        line(t("File browser"), None, h_flex().gap(px(8.)).items_center().child(reset).child(choice).into_any_element(), &theme)
    }

    /// About, the same in every product: the title card, set as a film's
    /// first one is, the pills to the source and the notes, and the updates.
    fn about_rows(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme().clone();
        let hover = theme.link;
        let studio = div()
            .id("studio-link")
            .cursor_pointer()
            .text_color(mix(theme.foreground, hover, lit("studio-link")))
            .text_decoration_1()
            .text_decoration_color(mix(theme.foreground.opacity(0.35), hover, lit("studio-link")))
            .child(hover_layer("studio-link"))
            .on_click(|_, _, cx| crate::sys::go("https://github.com/alkaline-software", cx))
            .child("Alkaline Software")
            .into_any_element();
        let title = v_flex()
            .w_full()
            .items_center()
            .pt(px(24.))
            .pb(px(20.))
            .child(weave(&t("{studio} presents"), vec![("studio", studio)], h_flex().text_size(px(14.)).text_color(theme.muted_foreground).gap(px(0.))))
            // The icon and the name open the source, as the GitHub pill does.
            .child(div().id("about-icon").mt(px(18.)).cursor_pointer().opacity(1. - 0.18 * lit("about-icon")).child(hover_layer("about-icon")).on_click(|_, _, cx| crate::sys::go(&update::repo_page(), cx)).child(img("icon/icon-512.png").size(px(88.))))
            .child(h_flex().id("about-name").mt(px(6.)).items_center().cursor_pointer().opacity(1. - 0.18 * lit("about-name")).child(hover_layer("about-name")).on_click(|_, _, cx| crate::sys::go(&update::repo_page(), cx)).child(wordmark("Sekai", 42., theme.link, cx)).when_some(KANJI, |d, k| d.child(kanji(k, 42., theme.primary, cx))))
            .child(div().mt(px(4.)).text_size(px(12.5)).text_color(theme.muted_foreground).child(tf("Version {version}", &[("version", &update::current_version())])));
        let pills = h_flex()
            .w_full()
            .justify_center()
            .pt(px(4.))
            .gap(px(8.))
            .when_some(SITE, |d, url| d.child(small_pill("about-site", "icons/globe.svg", t("Website"), Press::Quiet, false, &theme).h(px(28.)).on_click(move |_, _, cx| crate::sys::go(url, cx))))
            .child(small_pill("about-source", "icons/github.svg", "GitHub", Press::Quiet, false, &theme).h(px(28.)).on_click(|_, _, cx| crate::sys::go(&update::repo_page(), cx)))
            .child(small_pill("about-notes", "icons/file-text.svg", t("Release Notes"), Press::Quiet, false, &theme).h(px(28.)).on_click(|_, _, cx| crate::sys::go(&update::release_page(update::current_version()), cx)))
            .child(small_pill("about-licenses", "icons/book-open.svg", t("Licenses"), Press::Quiet, false, &theme).h(px(28.)).on_click(|_, _, cx| cx.defer(crate::licenses::show)));
        // The button's words are where the update stands: "Check for
        // updates", then "Update to x" once a newer version waits, in one
        // width. What a check or an install found stands beside the row's
        // name, in room the row has in every state, and goes after
        // `NOTE_FOR`; a download's progress stays while it runs.
        let u = &self.update;
        let (said, why): (Option<String>, Option<String>) = if u.installing {
            (Some(match u.progress {
                Some(p) => tf("Downloading… {percent}%", &[("percent", &p)]),
                None => t("Installing… Sekai restarts by itself.").to_string(),
            }), None)
        } else {
            match &u.outcome {
                Some(Outcome::InstallFailed(e)) => (Some(e.clone()), None),
                Some(Outcome::CheckFailed(why)) => (Some(t("Could not reach GitHub.").to_string()), Some(why.clone())),
                Some(Outcome::UpToDate) => (Some(t("Up to date.").to_string()), None),
                None => (None, None),
            }
        };
        let note: Option<AnyElement> = match (said, u.found.clone()) {
            // Cut to the room there is; the tooltip has its whole words, or
            // a failed check's reason.
            (Some(w), _) => {
                let whole = SharedString::from(why.unwrap_or_else(|| w.clone()));
                Some(div().id("update-said").min_w_0().truncate().managed_tooltip(move |window, cx| tip(whole.clone(), window, cx)).child(w).into_any_element())
            }
            (None, Some(v)) => {
                let (ink, hover) = (theme.muted_foreground, theme.link);
                Some(
                    div()
                        .id("update-notes")
                        .flex_shrink_0()
                        .cursor_pointer()
                        .text_color(mix(ink, hover, lit("update-notes")))
                        .text_decoration_1()
                        .text_decoration_color(mix(ink.opacity(0.6), hover, lit("update-notes")))
                        .child(hover_layer("update-notes"))
                        .on_click(move |_, _, cx| crate::sys::go(&update::release_page(&v), cx))
                        .child(t("Release notes"))
                        .into_any_element(),
                )
            }
            (None, None) => None,
        };
        let note = match note {
            Some(n) if u.installing => Some(n),
            Some(n) => passing("update-note", n, &u.said, NOTE_FOR, cx),
            None => None,
        };
        let button = if u.installing {
            choice_pill("update", "icons/download.svg", t("Updating…"), Press::Quiet, true, &theme).w(UPDATE_W).justify_center().into_any_element()
        } else if let Some(v) = &u.found {
            choice_pill("update", "icons/download.svg", tf("Update to {version}", &[("version", v)]), Press::Primary, false, &theme).w(UPDATE_W).justify_center().on_click(cx.listener(|this, _, _, cx| this.install_update(cx))).into_any_element()
        } else {
            let checking = u.checking;
            choice_pill("update", "icons/refresh.svg", if checking { t("Checking…") } else { t("Check for updates") }, Press::Quiet, checking, &theme)
                .w(UPDATE_W)
                .justify_center()
                .when(!checking, |d| d.on_click(cx.listener(|this, _, _, cx| this.check_updates(true, cx))))
                .into_any_element()
        };
        let check = self.motion.switch(
            "check-updates",
            self.cfg.app.check_updates,
            Rc::new(|this: &mut Self, on, _, cx| {
                this.cfg.app.check_updates = on;
                this.kept(Config::edit(|c| c.app.check_updates = on), cx);
                cx.notify();
            }),
            cx,
        );
        let mut rows = vec![group(None, None, vec![title.into_any_element()], &theme), pills.into_any_element()];
        if !update::from_store() {
            rows.push(div().w_full().pt(px(12.)).child(group(None, None, vec![line_noted(t("Updates"), note, button, &theme), line(t("Check automatically"), None, check, &theme)], &theme)).into_any_element());
        }
        let said = |words: SharedString| div().max_w(px(540.)).text_center().child(words);
        rows.push(
            v_flex()
                .w_full()
                .items_center()
                .pt(px(2.))
                .gap(px(5.))
                .text_size(px(11.5))
                .line_height(px(16.))
                .text_color(theme.muted_foreground)
                .child(said(t("We do our best to keep your files safe and correct. Keep a copy of anything important; you use Sekai at your own risk.").into()))
                .child(said(t("Microsoft, Word, Excel and PowerPoint are trademarks of the Microsoft group of companies. Sekai is an independent app and is not affiliated with Microsoft.").into()))
                .into_any_element(),
        );
        rows
    }

    /// The window's language, at the right of General's name: the
    /// system's, or a language by its flag and letters, in a list that
    /// drops down.
    fn language_pill(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let chosen = crate::i18n::chosen(&self.cfg.app.language);
        let (icon, label, picture) = match crate::i18n::CHOICES.iter().find(|(c, _, _)| *c == chosen) {
            Some((_, flag, letters)) => (*flag, letters.to_string(), true),
            None => ("icons/globe.svg", t("System").to_string(), false),
        };
        let mark = if picture { img(icon).w(px(17.)).h(px(12.)).flex_shrink_0().into_any_element() } else { Icon::default().path(icon).with_size(px(14.)).text_color(theme.muted_foreground).into_any_element() };
        // One width for every language it can name: a pick from its list
        // changes its words and moves none of its edges.
        settings_panel::pick(Some(mark), label, lit("language-pill"), &theme)
            .id("language-pill")
            .w(LANG_W)
            .cursor_pointer()
            .child(hover_layer("language-pill"))
            .child(crate::widgets::anchor(&self.anchors, "language-pill"))
            .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                let chosen = crate::i18n::chosen(&this.cfg.app.language);
                let mut entries = vec![Entry::Choice { id: "system".into(), icon: "icons/globe.svg", label: t("System").into(), picture: false, chosen: chosen == "system" }, Entry::Rule];
                entries.extend(crate::i18n::CHOICES.iter().map(|(code, flag, letters)| Entry::Choice { id: (*code).into(), icon: flag, label: (*letters).into(), picture: true, chosen: chosen == *code }));
                match this.anchors.borrow().get("language-pill").copied() {
                    Some(b) => this.menus.show_under("language", b, entries),
                    None => this.menus.show("language", ev.position(), entries),
                }
                cx.notify();
            }))
            .into_any_element()
    }

    /// The section shown from here on, from its top and its first page.
    fn settings_at(&mut self, section: &'static str, cx: &mut Context<Self>) {
        self.settings_section = section;
        self.settings_scroll.set_offset(Point::default());
        (self.set.keys_of, self.set.apps_group) = (Default::default(), sekai_core::kinds::Group::Office);
        cx.notify();
    }

    /// The fields the window holds, made with it.
    fn settings_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.make_font_query(window, cx);
        self.make_any_input(window, cx);
        self.make_name(window, cx);
    }

    /// A field that shows a choice and drops the others under it, as wide as
    /// the choices over it.
    fn drop_control(&self, id: &'static str, words: SharedString, icon: &'static str, live: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        // A flag keeps its colors.
        let mark = if icon.starts_with("icons/flags/") { img(icon).w(px(17.)).h(px(12.)).flex_shrink_0().into_any_element() } else { Icon::default().path(icon).with_size(px(14.)).text_color(theme.muted_foreground).into_any_element() };
        settings_panel::pick(Some(mark), words, if live { lit(id) } else { 0. }, &theme)
            .id(id)
            .w(CONTROL_W)
            .opacity(if live { 1. } else { 0.45 })
            .child(crate::widgets::anchor(&self.anchors, id))
            .when(live, |d| {
                d.cursor_pointer().child(hover_layer(id)).on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                    let entries = if id == "suggest-model" { this.suggest_models() } else { this.writing_languages() };
                    match this.anchors.borrow().get(id).copied() {
                        Some(b) => this.menus.show_under(id, b, entries),
                        None => this.menus.show(id, e.position(), entries),
                    }
                    cx.notify();
                }))
            })
            .into_any_element()
    }

    fn settings_pick(&mut self, what: &'static str, id: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        if what == "writing-language" {
            let language = id.to_string();
            self.change(move |c| c.app.check_language = language.clone(), cx);
        }
        if what == "suggest-model" {
            let model = id.to_string();
            self.change(move |c| { let agent = c.app.suggest.agent.clone(); c.app.suggest.set_model(&agent, &model) }, cx);
        }
        if what == "app" {
            self.pick_app(&id, window, cx);
        }
        if what == "language" {
            let code = id.to_string();
            self.cfg.app.language = code.clone();
            self.kept(Config::edit(|c| c.app.language = code.clone()), cx);
            // On a Mac the app's own `AppleLanguages` is the setting, which
            // System Settings writes too.
            crate::sys::set_own_language(if code == "system" { None } else { crate::i18n::LANGS.iter().find(|(c, _, _)| *c == code).map(|(_, _, bundle)| *bundle).or(Some("en")) });
            crate::i18n::set(&code);
            crate::set_menus(cx);
            self.lang_at = Some(Instant::now());
        }
        self.menus.close(cx);
        cx.refresh_windows();
        cx.notify();
    }
}

/// The window's top and the rail's empty room drag the window.
fn drag_region(el: Div) -> Div {
    el.on_mouse_down(MouseButton::Left, |ev, window, _| {
        if ev.click_count == 2 {
            window.titlebar_double_click();
        }
    })
    .on_mouse_move(|ev, window, _| {
        if ev.pressed_button == Some(MouseButton::Left) {
            window.start_window_move();
        }
    })
}

#[cfg(test)]
mod tests {
    use super::SECTIONS;

    /// The sections every product has are named, drawn and ordered as in the others.
    #[test]
    fn the_sections_are_the_studios() {
        assert_eq!(settings_panel::amiss(SECTIONS), Vec::<String>::new());
    }

    /// What was kept of the section last shown is read over, and written no more.
    #[test]
    fn the_section_last_shown_is_not_kept() {
        let ui: crate::ui_state::UiState = serde_json::from_str(r#"{"settings_section":"shortcuts","tabs":["/a.md"],"contents":true}"#).unwrap();
        assert_eq!((ui.tabs.len(), ui.files.contents), (1, Some(true)));
        assert!(serde_json::to_value(ui).unwrap().get("settings_section").is_none());
    }
}
