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

use crate::widgets::{chosen, hover_layer, lit, mix, weighted, Lights as _};
use crate::i18n::{phrase, t, tf, weave};
use crate::menu::Entry;
use crate::shell::{Escape, OpenSettings, Outcome, Shell};
use crate::mark::{kanji, wordmark};
use crate::widgets::{choice_pill, page_in, small_pill, tip, Press};

/// The window's size as it opens, and the least it is dragged to. It is
/// never narrower than it opens: the rows are laid out for that width,
/// and narrower, names broke mid-word. Shorter, the page scrolls.
pub const SETTINGS_W: Pixels = px(860.);
pub const SETTINGS_H: Pixels = px(600.);
/// About's name in kanji.
const KANJI: Option<&str> = Some("世界");
/// The product's site, for About's first pill, once it has one.
const SITE: Option<&str> = None;
const SETTINGS_MIN: Size<Pixels> = Size { width: SETTINGS_W, height: px(460.) };
const RAIL_W: Pixels = px(190.);
/// How long the settings take to fade into a new language.
const LANG_FADE: Duration = Duration::from_millis(240);
const PAGE_X: Pixels = px(36.);
/// The window's top, clear for the traffic lights and dragged by.
const TOP_H: Pixels = px(52.);
/// What the widest controls at a row's right take, so those on a page
/// start and end together.
const CONTROL_W: Pixels = px(336.);
const CONTROL_H: Pixels = px(28.);
/// Controls whose words change with their state, each in one width that
/// holds its longest words in every language, so a press that changes the
/// words moves no edge (`docs/design.md`, A press moves nothing).
const UPDATE_W: Pixels = px(224.);
const LANG_W: Pixels = px(128.);
const CARD_R: Pixels = px(12.);
/// How long a note a press leaves stands before it goes, and how long it
/// takes to come and to go (`passing`).
pub const NOTE_FOR: Duration = Duration::from_secs(6);
const NOTE_FADE: Duration = Duration::from_millis(400);
pub const SETTINGS_CONTEXT: &str = "Settings";

/// What the settings hold between draws.
pub(crate) struct State {
    /// The window's own focus, where the keyboard goes back to.
    pub(crate) focus: Option<FocusHandle>,
    fonts: fonts::FontState,
    formatters: files::FormatterState,
    suggest: suggest::SuggestState,
    apps: default_apps::AppsState,
    /// The group of kinds Default Apps shows, and whether Shortcuts shows
    /// the editor's.
    apps_group: sekai_core::kinds::Group,
    keys_editor: bool,
    /// What a choice beside the title shows, as it is changed for another,
    /// and how far down the one before was scrolled.
    keys_swap: crate::widgets::Swap<bool>,
    apps_swap: crate::widgets::Swap<sekai_core::kinds::Group>,
    went_at: Pixels,
    /// The command waiting for its new keys, the modifiers held meanwhile,
    /// and what was said of keys it would not take.
    shortcut_rec: Option<&'static str>,
    shortcut_held: Modifiers,
    shortcut_refused: Option<(&'static str, String, Instant)>,
    /// The person's name, as it is typed, and why the picture last chosen
    /// was not taken.
    pub(crate) name: Option<Entity<gpui_component::input::InputState>>,
    pub(crate) picture_bad: Option<String>,
    pub(crate) picture_said: Cell<Said>,
}

impl Default for State {
    fn default() -> Self {
        Self { focus: None, fonts: Default::default(), formatters: Default::default(), suggest: Default::default(), apps: Default::default(), apps_group: sekai_core::kinds::Group::Office, keys_editor: false, keys_swap: Default::default(), apps_swap: Default::default(), went_at: px(0.), shortcut_rec: None, shortcut_held: Modifiers::default(), shortcut_refused: None, name: None, picture_bad: None, picture_said: Default::default() }
    }
}

/// The sections in the rail's order: key, name, icon. About is last.
pub const SECTIONS: &[(&str, &str, &str)] = &[
    ("appearance", phrase("Appearance"), "icons/palette.svg"),
    ("fonts", phrase("Fonts"), "icons/typography.svg"),
    ("files", phrase("Files"), "icons/files.svg"),
    ("writing", phrase("Writing"), "icons/pencil.svg"),
    ("code", phrase("Code"), "icons/code.svg"),
    ("shortcuts", phrase("Shortcuts"), "icons/keyboard.svg"),
    ("apps", phrase("Default Apps"), "icons/app-window.svg"),
    ("about", phrase("About"), "icons/info.svg"),
];

/// A section by its key, the first when there is none of that name.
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

/// Show the settings, at a section or where they were left: the window
/// comes forward, or opens, centered as a Mac's settings window opens. There
/// is one for the whole app, whichever window asks.
pub fn open(shell: WeakEntity<Shell>, section: Option<&'static str>, cx: &mut App) {
    let there = crate::windows::all(cx).into_iter().map(|(s, _)| s).find(|s| s.read(cx).settings.is_some_and(|w| cx.windows().contains(&w)));
    let Some(s) = there.or_else(|| shell.upgrade()) else { return };
    if let Some(section) = section {
        s.update(cx, |s, cx| {
            s.settings_section = section;
            cx.notify();
        });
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
    let bounds = Bounds::centered(None, size(SETTINGS_W, SETTINGS_H), cx);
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
            window_min_size: Some(SETTINGS_MIN),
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
                            s.suggest_ask(cx);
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

/// A group of the settings: its name over it, what belongs to the whole
/// group at the name's right, and its rows on one card.
fn group(title: Option<SharedString>, aside: Option<AnyElement>, rows: Vec<AnyElement>, theme: &gpui_component::Theme) -> AnyElement {
    let head = (title.is_some() || aside.is_some()).then(|| {
        h_flex()
            .min_h(px(20.))
            // In line with the rows' names and controls under it.
            .px(px(14.))
            .gap(px(12.))
            .items_center()
            .justify_between()
            .child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(theme.muted_foreground).children(title))
            .children(aside)
    });
    v_flex().gap(px(6.)).children(head).child(card(rows, theme)).into_any_element()
}

/// The ground of a group: a card a shade off the page, with a hairline
/// between its rows. A row that paints its own ground rounds it where it
/// meets the card's corners, by the card's radius less its border: a clip
/// in gpui is a rectangle.
fn card(rows: Vec<AnyElement>, theme: &gpui_component::Theme) -> Div {
    v_flex().w_full().rounded(CARD_R).border_1().border_color(theme.border).bg(card_ground(theme)).children(rows.into_iter().enumerate().map(|(i, row)| div().when(i > 0, |d| d.border_t_1().border_color(theme.border)).child(row)))
}

/// A card's ground: the muted shade thinned in the light appearance, the
/// sidebar's in the dark.
pub(crate) fn card_ground(theme: &gpui_component::Theme) -> Hsla {
    if theme.mode.is_dark() { theme.sidebar } else { theme.muted.opacity(0.4) }
}

/// A row of a card: its name, under it a line only where the name does
/// not say it all, and its control at the right. Every row is made here,
/// never laid out by hand.
fn line(title: SharedString, detail: Option<SharedString>, control: AnyElement, theme: &gpui_component::Theme) -> AnyElement {
    h_flex()
        .min_h(px(46.))
        .px(px(14.))
        .py(px(8.))
        .gap(px(16.))
        .items_center()
        .child(v_flex().flex_1().min_w_0().gap(px(1.)).child(div().text_size(px(13.)).child(title)).children(detail.map(|d| div().text_size(px(11.5)).line_height(px(15.)).text_color(theme.muted_foreground).child(d))))
        .child(div().flex_shrink_0().child(control))
        .into_any_element()
}

/// A row whose name has a note beside it, on the name's own line, in room
/// the row has in every state: the row is one height with the note or
/// without it. A line that came under the name after a press grew the row
/// and moved the card under it (`docs/design.md`, A press moves nothing).
fn line_noted(title: SharedString, note: Option<AnyElement>, control: AnyElement, theme: &gpui_component::Theme) -> AnyElement {
    h_flex()
        .min_h(px(46.))
        .px(px(14.))
        .py(px(8.))
        .gap(px(16.))
        .items_center()
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .gap(px(10.))
                .items_baseline()
                .child(div().flex_shrink_0().text_size(px(13.)).child(title))
                .children(note.map(|n| div().min_w_0().flex().text_size(px(11.5)).text_color(theme.muted_foreground).child(n))),
        )
        .child(div().flex_shrink_0().child(control))
        .into_any_element()
}

/// Where a note a press left is in its time (`passing`): not drawn yet,
/// drawn since an instant, or fading out since one. `New` again at each
/// new saying.
#[derive(Clone, Copy, Default)]
pub(crate) enum Said {
    #[default]
    New,
    Since(Instant),
    Going(Instant),
}

/// A note a press left, fading in where it stands as it is first drawn,
/// standing `NOTE_FOR`, then fading out over `NOTE_FADE` from the first
/// frame after that; none once it has gone. A frame is asked for at each
/// end, since nothing else moves then. The fade out is timed from the
/// frame that starts it: the system wakes a timer of six seconds up to a
/// tenth of its wait late, to gather wakeups, and a fade timed from the
/// note's first drawing was cut to a frame or two.
fn passing(id: &str, note: impl IntoElement, said: &Cell<Said>, cx: &mut Context<Shell>) -> Option<AnyElement> {
    fn wake(wait: Duration, cx: &mut Context<Shell>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            this.update(cx, |_, cx| cx.notify()).ok();
        })
        .detach();
    }
    let now = Instant::now();
    let out = match said.get() {
        Said::New => {
            said.set(Said::Since(now));
            wake(NOTE_FOR, cx);
            false
        }
        Said::Since(t) if now.duration_since(t) < NOTE_FOR => false,
        Said::Since(_) => {
            said.set(Said::Going(now));
            wake(NOTE_FADE, cx);
            true
        }
        Said::Going(t) if now.duration_since(t) < NOTE_FADE => true,
        Said::Going(_) => return None,
    };
    let key = ElementId::Name(format!("{id}-{}", if out { "out" } else { "in" }).into());
    // It may shrink, so words cut to the room there is end in an ellipsis.
    Some(div().min_w_0().child(note).with_animation(key, Animation::new(NOTE_FADE).with_easing(ease_out_quint()), move |d, t| d.opacity(if out { 1. - t } else { t })).into_any_element())
}

impl Shell {
    pub(crate) fn render_settings(&mut self, focus: FocusHandle, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let lang_fade = self.lang_at.map(|at| crate::widgets::run(at, LANG_FADE)).filter(|(_, moving)| *moving).map(|(t, _)| t);
        let section = self.settings_section;
        let rows = match section {
            "fonts" => {
                let size = self.size_row(cx);
                let mut rows = self.fonts_rows(cx);
                rows.push(group(None, None, vec![size], &theme));
                rows
            }
            "files" => self.files_rows(cx),
            "writing" => self.writing_rows(cx),
            "code" => self.code_rows(cx),
            "shortcuts" => self.shortcut_rows(cx),
            "apps" => self.apps_rows(cx),
            "about" => self.about_rows(cx),
            _ => self.appearance_rows(window, cx),
        };
        let title = SECTIONS.iter().find(|(k, _, _)| *k == section).map(|(_, name, _)| t(name)).unwrap_or(t("Appearance"));
        let aside = match section {
            "appearance" => Some(self.language_pill(cx)),
            "fonts" => self.fetch_all_pill(cx),
            "shortcuts" => Some(self.motion.segmented(
                "shortcuts-of",
                vec![("window", "icons/app-window.svg", t("Window").into()), ("editor", "icons/pencil.svg", t("Editor").into())],
                if self.set.keys_editor { "editor" } else { "window" },
                false,
                Rc::new(|this: &mut Self, key, _, cx| {
                    (this.set.keys_editor, this.set.shortcut_rec) = (key == "editor", None);
                    this.set.went_at = this.settings_scroll.offset().y;
                    this.settings_scroll.set_offset(point(px(0.), px(0.)));
                    cx.notify();
                }),
                cx,
            )),
            "apps" if crate::defaults::CAN_SET => Some(self.motion.segments_of(
                "apps-of",
                sekai_core::kinds::Group::ALL.iter().map(|g| (g.key(), crate::fresh::group_icon(*g), t(crate::fresh::group_name(*g)).into())).collect(),
                self.set.apps_group.key(),
                false,
                px(7.),
                Rc::new(|this: &mut Self, key, _, cx| {
                    if let Some(g) = sekai_core::kinds::Group::ALL.into_iter().find(|g| g.key() == key) {
                        this.set.apps_group = g;
                    }
                    this.set.went_at = this.settings_scroll.offset().y;
                    this.settings_scroll.set_offset(point(px(0.), px(0.)));
                    cx.notify();
                }),
                cx,
            )),
            _ => None,
        };
        // A press on it is no drag of the window's top.
        let aside = aside.map(|a| div().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(a));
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
                            // The title, and at its right what the section offers. Where a
                            // language's words leave no room for both, what is offered goes
                            // under the title whole: it never meets the title, and never
                            // leaves the page.
                            .child(
                                drag_region(h_flex().min_h(TOP_H).flex_wrap().flex_shrink_0().w_full().pl(PAGE_X).pr(PAGE_X + crate::csd::room(window, cx).1).items_center())
                                    .child(page_in(format!("title-{section}"), h_flex().h(TOP_H).flex_shrink_0().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(title)))
                                    .when_some(aside, |d, l| d.child(div().flex_1().min_w(px(20.))).child(h_flex().h(px(40.)).flex_shrink_0().child(l))),
                            )
                            // One pane: the settings have no gesture to route.
                            .child({
                                v_flex()
                                    .relative()
                                    .flex_1()
                                    .min_h_0()
                                    .child(v_flex().id("settings-body").flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.settings_scroll).px(PAGE_X).pt(px(2.)).pb(px(24.)).child(page_in(format!("page-{section}"), v_flex().gap(px(18.)).children(rows))))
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
        drag_region(v_flex().w(RAIL_W).h_full().flex_shrink_0().pt(TOP_H).px(px(10.)).gap(px(2.)).bg(if theme.mode.is_dark() { theme.sidebar } else { theme.muted.opacity(0.5) }).border_r_1().border_color(theme.border))
            .children(SECTIONS.iter().map(|(key, label, icon)| {
                let active = *key == current;
                let key: &'static str = key;
                let there = chosen(&format!("settings-nav-{key}"), active);
                h_flex()
                    .id(SharedString::from(format!("settings-nav-{key}")))
                    .h(px(30.))
                    .px(px(10.))
                    .gap(px(9.))
                    .items_center()
                    .rounded(px(8.))
                    .cursor_pointer()
                    .lights_or(format!("settings-nav-{key}"), active, theme.sidebar_accent.opacity(0.6), theme.sidebar_accent)
                    // A press on a section is not a drag of the window.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if this.settings_section != key {
                            this.settings_section = key;
                            this.settings_scroll.set_offset(point(px(0.), px(0.)));
                            this.menus.close(cx);
                            this.set.shortcut_rec = None;
                            this.save_ui_now(window, cx);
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

    fn appearance_rows(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme().clone();
        let looks = div().w(px(CONTROL_W.into())).child(self.motion.segmented(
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
        let ground = card_ground(&theme);
        let swatches = h_flex().gap(px(10.)).children(crate::look::offered().map(|a| {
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
                .when(key == chosen, |d| d.child(div().size(px(14.)).rounded_full().border_2().border_color(ground)))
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
        let face = h_flex()
            .gap(px(8.))
            .items_center()
            .child(self.me.face(28., &theme))
            .child(small_pill("picture-choose", "icons/photo.svg", t("Choose…"), Press::Quiet, false, &theme).h(CONTROL_H).on_click(cx.listener(|this, _, _, cx| this.pick_picture(cx))))
            .when(self.me.you.picture.is_some(), |d| d.child(small_pill("picture-remove", "icons/trash.svg", t("Remove"), Press::Danger, false, &theme).h(CONTROL_H).on_click(cx.listener(|this, _, _, cx| this.use_picture(None, cx)))));
        let bad = self.set.picture_bad.clone().and_then(|why| {
            let words = div().id("picture-bad").min_w_0().truncate().text_color(theme.danger).managed_tooltip(move |window, cx| tip(why.clone(), window, cx)).child(t("This picture could not be read."));
            passing("picture-note", words, &self.set.picture_said, cx)
        });
        let name = div()
            .w(px(220.))
            .h(CONTROL_H)
            .flex()
            .items_center()
            .rounded(px(7.))
            .bg(gpui_component::input::ground(&theme))
            .text_size(px(13.))
            .children(self.set.name.as_ref().map(|i| gpui_component::input::Input::new(i).appearance(false).bordered(false)));
        let you = vec![line_noted(t("Avatar").into(), bad, face.into_any_element(), &theme), line(t("Your name").into(), None, name.into_any_element(), &theme)];
        vec![group(Some(t("You").into()), None, you, &theme), group(
            None,
            None,
            vec![line(t("Appearance").into(), None, looks.into_any_element(), &theme), line(t("Accent").into(), Some(accent_name.into()), swatches.into_any_element(), &theme)],
            &theme,
        )]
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
            Some(n) => passing("update-note", n, &u.said, cx),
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
            rows.push(div().w_full().pt(px(12.)).child(group(None, None, vec![line_noted(t("Updates").into(), note, button, &theme), line(t("Check automatically").into(), None, check, &theme)], &theme)).into_any_element());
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

    /// The window's language, at the right of Appearance's name: the
    /// system's, or a language by its flag and letters, in a list that
    /// drops down.
    fn language_pill(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let chosen = crate::i18n::chosen(&self.cfg.app.language);
        let (icon, label, picture) = match crate::i18n::CHOICES.iter().find(|(c, _, _)| *c == chosen) {
            Some((_, flag, letters)) => (*flag, letters.to_string(), true),
            None => ("icons/globe.svg", t("System").to_string(), false),
        };
        // One width for every language it can name: a pick from its list
        // changes its words and moves none of its edges.
        h_flex()
            .id("language-pill")
            .w(LANG_W)
            .justify_center()
            .h(CONTROL_H)
            .px(px(12.))
            .gap(px(7.))
            .items_center()
            .rounded_full()
            .border_1()
            .border_color(theme.foreground.opacity(0.16))
            .text_size(px(12.5))
            .cursor_pointer()
            .lights("language-pill", theme.foreground.opacity(0.06))
            // A press on it is not a drag of the window's top.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .relative()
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
            .map(|d| if picture { d.child(img(icon).w(px(17.)).h(px(12.))) } else { d.child(Icon::default().path(icon).with_size(px(14.))) })
            .child(label)
            .child(Icon::default().path("icons/chevron-down.svg").with_size(px(12.)).text_color(theme.muted_foreground))
            .into_any_element()
    }

    /// The fields the window holds, made with it.
    fn settings_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.make_font_query(window, cx);
        self.make_any_input(window, cx);
        self.make_name(window, cx);
    }

    /// A control that shows a choice and drops the others under it.
    fn drop_control(&self, id: &'static str, words: SharedString, icon: Option<&'static str>, live: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let wash = theme.foreground.opacity(0.06);
        h_flex()
            .id(id)
            .relative()
            .map(|d| if id == "suggest-model" { d.w_full() } else { d.w(LANG_W + px(40.)) })
            .h(CONTROL_H)
            .px(px(12.))
            .gap(px(7.))
            .items_center()
            .rounded_full()
            .border_1()
            .border_color(theme.foreground.opacity(0.16))
            .text_size(px(12.5))
            .opacity(if live { 1. } else { 0.45 })
            .child(crate::widgets::anchor(&self.anchors, id))
            .children(icon.map(|i| Icon::default().path(i).with_size(px(14.))))
            .child(div().flex_1().min_w_0().truncate().child(words))
            .child(Icon::default().path("icons/chevron-down.svg").with_size(px(12.)).text_color(theme.muted_foreground))
            .when(live, |d| {
                d.cursor_pointer().lights(id, wash).on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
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
            self.change(move |c| c.app.writing_language = language.clone(), cx);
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

    fn save_ui_now(&self, _window: &mut Window, cx: &mut Context<Self>) {
        let mut ui = crate::ui_state::UiState::load();
        ui.settings_section = Some(self.settings_section.to_string());
        ui.save();
        let _ = cx;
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
