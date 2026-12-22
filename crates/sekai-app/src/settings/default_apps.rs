//! Default Apps: which app of the machine's opens each kind of file, for
//! any app and not Sekai alone. A kind is a press from its list of apps, a
//! group goes to Sekai at one, and a field takes any extension there is.
//! The system keeps the choice and may ask the person about it itself, so
//! what is shown is always read back from it.

use super::*;
use std::collections::{HashMap, HashSet};

use gpui_component::input::{Input, InputEvent, InputState};
use sekai_core::kinds::{self, Kind};

use crate::widgets::Lights as _;
use crate::defaults;
use crate::widgets::swallow_click;

const CELL_H: f32 = 42.;

/// What the section holds between draws: the apps read so far, by the
/// extension asked of.
#[derive(Default)]
pub(crate) struct AppsState {
    read: HashMap<String, Option<defaults::App>>,
    /// Asked of the system and not answered.
    asked: HashSet<String>,
    reading: bool,
    /// The apps the open menu lists, by their place, and what it is for.
    listed: Vec<PathBuf>,
    listed_for: Vec<String>,
    pub(crate) any: Option<Entity<InputState>>,
}

impl Shell {
    /// Reads, a few at a time between frames, which app each kind opens
    /// with: the icons are drawn by the system as they are read.
    fn read_apps(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.set.apps.reading, true) {
            return;
        }
        cx.spawn(async move |this, cx| {
            for kind in kinds::KINDS {
                let ext = kind.exts[0];
                let path = cx.background_executor().spawn(async move { defaults::of(ext) }).await;
                let done = this.update(cx, |this, cx| {
                    let known = path.as_ref().and_then(|p| this.set.apps.read.values().flatten().find(|a| a.path == *p).cloned());
                    let app = known.or_else(|| path.map(defaults::app));
                    if this.set.apps.read.get(ext) != Some(&app) {
                        this.set.apps.read.insert(ext.to_string(), app);
                        cx.notify();
                    }
                });
                if done.is_err() {
                    return;
                }
            }
            let _ = this.update(cx, |this, _| this.set.apps.reading = false);
        })
        .detach();
    }

    /// Read again: the window came forward, or the section was opened.
    pub(crate) fn apps_due(&mut self, cx: &mut Context<Self>) {
        if defaults::CAN_SET && self.settings_section == "apps" {
            self.read_apps(cx);
        }
    }

    pub(super) fn apps_rows(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme().clone();
        if !defaults::CAN_SET {
            let open = choice_pill("apps-system", "icons/external-link.svg", t("Open System Settings"), Press::Quiet, false, &theme).on_click(|_, _, _| defaults::open_system()).into_any_element();
            return vec![group(None, None, vec![line(t("Default apps").into(), None, open, &theme)], &theme)];
        }
        let mut out = vec![group(None, None, vec![self.any_row(cx)], &theme)];
        let own = defaults::own();
        let of = self.set.apps_group;
        let list: Vec<&'static Kind> = kinds::of(of).collect();
        let rows = list
            .chunks(2)
            .map(|pair| {
                let mut row = h_flex().w_full();
                for (ix, kind) in pair.iter().enumerate() {
                    row = row.child(self.kind_cell(kind, ix > 0, cx));
                }
                row.when(pair.len() == 1, |d| d.child(div().flex_1().min_w_0().h(px(CELL_H)).px(px(14.)).border_l_1().border_color(theme.border))).into_any_element()
            })
            .collect();
        // All of the group's kinds Sekai shows, at one press.
        let ours: Vec<&'static Kind> = list.iter().copied().filter(|k| k.ours).collect();
        let all = own.clone().filter(|_| !ours.is_empty()).map(|own| {
            let done = ours.iter().all(|k| self.set.apps.read.get(k.exts[0]).is_some_and(|a| a.as_ref().is_some_and(|a| a.path == own)));
            small_pill(SharedString::from(format!("apps-all-{}", of.key())), "icons/check.svg", t("Use Sekai"), Press::Quiet, done, &theme)
                .when(!done, |d| {
                    d.on_click(cx.listener(move |this, _, window, cx| {
                        swallow_click(window, cx);
                        let exts = ours.iter().flat_map(|k| k.exts.iter().map(|e| e.to_string())).collect();
                        this.set_app(exts, own.clone(), cx);
                    }))
                })
                .into_any_element()
        });
        out.push(group(Some(t(group_name(of)).into()), all, rows, &theme));
        out
    }

    /// Any kind there is, by its extension.
    fn any_row(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let words = self.set.apps.any.as_ref().map(|i| i.read(cx).value().to_string()).unwrap_or_default();
        let ext = words.trim().trim_start_matches(['*', '.']).to_string();
        let field = div()
            .w(px(120.))
            .h(CONTROL_H)
            .flex()
            .items_center()
            .rounded(px(7.))
            .border_1()
            .border_color(theme.border)
            .bg(if theme.mode.is_dark() { theme.muted } else { theme.popover })
            .text_size(px(13.))
            .children(self.set.apps.any.as_ref().map(|i| Input::new(i).appearance(false).bordered(false)));
        let shown = self.set.apps.read.get(&ext).cloned();
        let control = self.app_control("app-any", vec![ext.clone()], shown.flatten(), !ext.is_empty(), cx);
        line(t("Any extension").into(), None, h_flex().gap(px(12.)).items_center().child(field).child(control).into_any_element(), &theme)
    }

    /// The field's words changed: what opens such a file is read.
    pub(super) fn any_changed(&mut self, cx: &mut Context<Self>) {
        let words = self.set.apps.any.as_ref().map(|i| i.read(cx).value().to_string()).unwrap_or_default();
        let ext = words.trim().trim_start_matches(['*', '.']).to_string();
        if !ext.is_empty() {
            let app = defaults::of(&ext).map(defaults::app);
            self.set.apps.read.insert(ext, app);
        }
        cx.notify();
    }

    fn kind_cell(&self, kind: &'static Kind, right: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let exts: SharedString = kind.exts.iter().map(|e| format!(".{e}")).collect::<Vec<_>>().join("  ").into();
        let all = exts.clone();
        let app = self.set.apps.read.get(kind.exts[0]).cloned().flatten();
        h_flex()
            .flex_1()
            .min_w_0()
            .h(px(CELL_H))
            .pl(px(14.))
            .pr(px(8.))
            .gap(px(9.))
            .items_center()
            .when(right, |d| d.border_l_1().border_color(theme.border))
            .child(img(crate::file_icons::path(&format!("a.{}", kind.exts[0]), false, false, theme.mode.is_dark())).size(px(18.)).flex_shrink_0())
            .child(
                v_flex()
                    .id(SharedString::from(format!("kind-{}", kind.key)))
                    .flex_1()
                    .min_w_0()
                    .when(kind.exts.len() > 3, |d| d.managed_tooltip(move |window, cx| tip(all.clone(), window, cx)))
                    .child(div().truncate().text_size(px(13.)).child(t(kind.name)))
                    .child(div().truncate().text_size(px(11.)).text_color(theme.muted_foreground).child(exts)),
            )
            .child(self.app_control(kind.key, kind.exts.iter().map(|e| e.to_string()).collect(), app, true, cx))
            .into_any_element()
    }

    /// The app a kind opens with, its icon and its name, which drops the
    /// apps it may be given to.
    fn app_control(&self, id: &'static str, exts: Vec<String>, app: Option<defaults::App>, live: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let asked = exts.iter().any(|e| self.set.apps.asked.contains(e));
        let name: SharedString = app.as_ref().map(|a| a.name.clone().into()).unwrap_or_else(|| t("None").into());
        let wash = theme.foreground.opacity(0.06);
        h_flex()
            .id(SharedString::from(format!("app-{id}")))
            .relative()
            .w(px(164.))
            .h(CONTROL_H)
            .flex_shrink_0()
            .px(px(8.))
            .gap(px(7.))
            .items_center()
            .rounded(px(7.))
            .border_1()
            .border_color(theme.foreground.opacity(0.12))
            .text_size(px(12.5))
            .opacity(if !live || asked { 0.5 } else { 1. })
            .child(crate::widgets::anchor(&self.anchors, id))
            .children(app.and_then(|a| a.icon).map(|icon| img(icon).size(px(18.)).flex_shrink_0()))
            .child(div().flex_1().min_w_0().truncate().child(name))
            .child(Icon::default().path("icons/chevron-down.svg").with_size(px(11.)).flex_shrink_0().text_color(theme.muted_foreground))
            .when(live && !asked, |d| {
                d.cursor_pointer().lights(id, wash).on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                    swallow_click(window, cx);
                    this.list_apps(id, exts.clone(), e.position(), cx);
                }))
            })
            .into_any_element()
    }

    /// The apps that open such a file, Sekai first among them, and the way
    /// to any other.
    fn list_apps(&mut self, id: &'static str, exts: Vec<String>, at: Point<Pixels>, cx: &mut Context<Self>) {
        let now = defaults::of(&exts[0]);
        let mut paths = defaults::candidates(&exts[0]);
        let ours = kinds::KINDS.iter().find(|k| k.exts.contains(&exts[0].as_str())).is_none_or(|k| k.ours);
        if let Some(own) = defaults::own().filter(|_| ours) {
            paths.retain(|p| *p != own);
            paths.insert(0, own);
        }
        // The one it has is there though the system does not list it.
        if let Some(now) = now.clone().filter(|n| !paths.contains(n)) {
            paths.push(now);
        }
        let mut seen = HashSet::new();
        paths.retain(|p| seen.insert(p.clone()));
        let mut entries: Vec<Entry> = paths
            .iter()
            .enumerate()
            .map(|(ix, path)| {
                let app = defaults::app(path.clone());
                Entry::App { id: ix.to_string().into(), icon: app.icon, label: app.name.into(), chosen: now.as_ref() == Some(path) }
            })
            .collect();
        if !entries.is_empty() {
            entries.push(Entry::Rule);
        }
        entries.push(Entry::choice("other", "icons/folder-open.svg", t("Other App…")));
        (self.set.apps.listed, self.set.apps.listed_for) = (paths, exts);
        match self.anchors.borrow().get(id).copied() {
            Some(under) => self.menus.show_under("app", under, entries),
            None => self.menus.show("app", at, entries),
        }
        cx.notify();
    }

    pub(super) fn pick_app(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let exts = self.set.apps.listed_for.clone();
        if let Some(app) = id.parse::<usize>().ok().and_then(|ix| self.set.apps.listed.get(ix).cloned()) {
            self.set_app(exts, app, cx);
            return;
        }
        let ask = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = ask.await else { return };
            let Some(app) = paths.into_iter().next().filter(|p| p.extension().is_some_and(|e| e == "app")) else { return };
            let _ = this.update(cx, |this, cx| this.set_app(exts, app, cx));
        })
        .detach();
    }

    /// Asks the system to open these kinds with an app, one after another,
    /// since it puts each to the person in a box of its own, and shows what
    /// it then says it opens them with. A box answered no ends it.
    fn set_app(&mut self, exts: Vec<String>, app: PathBuf, cx: &mut Context<Self>) {
        let due = defaults::due(&exts, &app);
        if due.is_empty() || !self.set.apps.asked.is_empty() {
            return;
        }
        self.set.apps.asked.extend(exts.iter().cloned());
        cx.notify();
        cx.spawn(async move |this, cx| {
            for ext in due {
                let Some(answer) = defaults::set(&ext, &app) else { continue };
                if !matches!(answer.await, Ok(Ok(()))) {
                    break;
                }
            }
            let _ = this.update(cx, |this, cx| {
                this.set.apps.asked.clear();
                for ext in exts {
                    let app = defaults::of(&ext).map(defaults::app);
                    this.set.apps.read.insert(ext, app);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn make_any_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(".log"));
        cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.any_changed(cx);
            }
        })
        .detach();
        self.set.apps.any = Some(input);
    }
}
