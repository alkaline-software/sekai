//! Default apps: which app of the machine's opens each kind of file, for
//! any app and not Sekai alone. A kind is a press from its list of apps, a
//! group goes to Sekai at one, and a field takes any extension there is.
//! The system keeps the choice and may ask the person about it itself, so
//! what is shown is always read back from it.

use super::*;
use std::collections::{HashMap, HashSet};

use gpui_component::input::{Input, InputEvent, InputState};
use sekai_core::kinds::{self, Group, Kind};

use crate::defaults;
use crate::widgets::swallow_click;

const ROW_H: Pixels = px(38.);
/// The app a kind opens with, one width down the page.
const APP_W: Pixels = px(184.);

/// What the section holds between draws: the apps read so far, by the
/// extension asked of.
#[derive(Default)]
pub(crate) struct AppsState {
    read: HashMap<String, Option<defaults::App>>,
    /// Asked of the system and not answered.
    asked: HashSet<String>,
    reading: bool,
    /// What is left of each group to give to Sekai, one extension a box of
    /// the system's.
    left: HashMap<Group, Vec<String>>,
    /// The group being given to Sekai, the box that is out, and of how many.
    run: Option<(Group, usize, usize)>,
    /// The apps the open menu lists, by their place, and what it is for.
    listed: Vec<PathBuf>,
    listed_for: Vec<String>,
    pub(crate) any: Option<Entity<InputState>>,
    /// The Finder is on its way out and back.
    reopening: bool,
}

/// The kinds of a group whose app can be chosen here: all but a web page,
/// whose app is the browser.
fn offered(of: Group) -> impl Iterator<Item = &'static Kind> {
    kinds::of(of).filter(|k| !defaults::is_page(k.exts[0]))
}

/// The extensions of a group's kinds Sekai shows, every kind's first before
/// any kind's second: a run ended part way has done the ones people have.
fn in_turn(of: Group) -> Vec<String> {
    let mut all: Vec<(usize, &str)> = offered(of).filter(|k| k.ours).flat_map(|k| k.exts.iter().copied().enumerate()).collect();
    all.sort_by_key(|(place, _)| *place);
    all.into_iter().map(|(_, ext)| ext.to_string()).collect()
}

/// `in_turn` less what opens with Sekai already, for every group.
fn left_to_give() -> HashMap<Group, Vec<String>> {
    let Some(own) = defaults::own() else { return HashMap::new() };
    Group::ALL.into_iter().map(|of| (of, defaults::due(&in_turn(of), &own))).collect()
}

impl Shell {
    /// Reads, a few at a time between frames, which app each kind opens
    /// with: the icons are drawn by the system as they are read.
    fn read_apps(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.set.apps.reading, true) {
            return;
        }
        cx.spawn(async move |this, cx| {
            let left = cx.background_executor().spawn(async { left_to_give() }).await;
            let _ = this.update(cx, |this, cx| {
                this.set.apps.left = left;
                cx.notify();
            });
            for kind in Group::ALL.into_iter().flat_map(offered) {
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
            return vec![group(None, None, vec![line(t("Default apps"), None, open, &theme)], &theme)];
        }
        let mut out = vec![group(None, None, vec![self.any_row(cx)], &theme)];
        let mut swap = std::mem::take(&mut self.set.apps_swap);
        out.push(swap.drawn(self.set.apps_group, self.set.went_at, |of, _| self.apps_of(of, cx)).into_any_element());
        self.set.apps_swap = swap;
        out
    }

    /// Which group of kinds is shown, across the page.
    pub(super) fn kinds_choice(&self, cx: &mut Context<Self>) -> AnyElement {
        self.motion.segments_of(
            "apps-of",
            Group::ALL.iter().map(|g| (g.key(), crate::fresh::group_icon(*g), t(crate::fresh::group_name(*g)).into())).collect(),
            self.set.apps_group.key(),
            true,
            px(4.),
            Rc::new(|this: &mut Self, key, _, cx| {
                if let Some(g) = Group::ALL.into_iter().find(|g| g.key() == key) {
                    this.set.apps_group = g;
                }
                this.set.went_at = this.settings_scroll.offset().y;
                this.settings_scroll.set_offset(point(px(0.), px(0.)));
                cx.notify();
            }),
            cx,
        )
    }

    /// A group's kinds, each with its app.
    fn apps_of(&self, of: kinds::Group, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let own = defaults::own();
        let list: Vec<&'static Kind> = offered(of).collect();
        let rows = list.iter().map(|kind| self.kind_row(kind, cx)).collect();
        // All of the group's kinds Sekai shows, at one press.
        let all = own.filter(|_| list.iter().any(|k| k.ours)).map(|own| {
            let left = self.set.apps.left.get(&of).map(|l| l.len());
            let run = self.set.apps.run.filter(|run| run.0 == of);
            let done = left == Some(0) || !self.set.apps.asked.is_empty();
            // The system puts every type to the person in a box of its own:
            // how many are coming, said before the press, and which is out.
            let boxes = match (run, left) {
                (Some((_, at, all)), _) => Some(tf("Question {n} of {all}", &[("n", &at), ("all", &all)])),
                (None, Some(n)) if n > 1 && defaults::asks_each() => Some(tf("macOS will ask {n} times", &[("n", &n)])),
                _ => None,
            };
            let pill = small_pill(SharedString::from(format!("apps-all-{}", of.key())), "icons/check.svg", t("Use Sekai"), Press::Quiet, done, &theme)
                .when(!done, |d| {
                    d.on_click(cx.listener(move |this, _, window, cx| {
                        swallow_click(window, cx);
                        this.set_app(in_turn(of), own.clone(), Some(of), cx);
                    }))
                });
            h_flex()
                .gap(px(10.))
                .items_center()
                .children(boxes.map(|words| div().text_size(px(12.)).text_color(theme.muted_foreground).child(words)))
                .child(pill)
                .into_any_element()
        });
        // The choice over the page names the group already.
        group(None, all, rows, &theme)
    }

    /// Any kind there is, by its extension.
    fn any_row(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let words = self.set.apps.any.as_ref().map(|i| i.read(cx).value().to_string()).unwrap_or_default();
        let ext = words.trim().trim_start_matches(['*', '.']).to_string();
        let field = settings_panel::field(&theme).w(CONTROL_W - APP_W - px(8.)).text_size(px(13.)).children(self.set.apps.any.as_ref().map(|i| Input::new(i).appearance(false).bordered(false).px_0()));
        let shown = self.set.apps.read.get(&ext).cloned();
        let control = self.app_control("app-any", vec![ext.clone()], shown.flatten(), !ext.is_empty() && !defaults::is_page(&ext), cx);
        line(t("Any extension"), None, h_flex().gap(px(8.)).items_center().child(field).child(control).into_any_element(), &theme)
    }

    /// The Finder opened again, which goes on showing the icons of the app a
    /// kind had before for as long as it runs. It is for every kind, so it
    /// stands at the right of the section's name.
    pub(super) fn finder_pill(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let off = self.set.apps.reopening;
        let pill = choice_pill("apps-finder", "icons/refresh.svg", t("Reopen Finder"), Press::Quiet, off, &theme).managed_tooltip(|window, cx| tip(t("File icons in Finder"), window, cx)).when(!off, |d| {
            d.on_click(cx.listener(|this, _, window, cx| {
                swallow_click(window, cx);
                this.set.apps.reopening = true;
                cx.notify();
                cx.spawn(async move |this, cx| {
                    #[cfg(target_os = "macos")]
                    cx.background_executor().spawn(async { crate::finder_icons::reopen_finder() }).await;
                    let _ = this.update(cx, |this, cx| {
                        this.set.apps.reopening = false;
                        cx.notify();
                    });
                })
                .detach();
            }))
        });
        pill.into_any_element()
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

    /// A kind: its icon, its name, every extension it has, and its app. One
    /// a row: two side by side left a name 77 points, and half of them were
    /// cut in every language.
    fn kind_row(&self, kind: &'static Kind, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let exts = kind.exts.iter().map(|e| format!(".{}", kinds::written(e))).collect::<Vec<_>>().join("  ");
        let app = self.set.apps.read.get(kind.exts[0]).cloned().flatten();
        h_flex()
            .w_full()
            .h(ROW_H)
            .px(px(14.))
            .gap(px(9.))
            .items_center()
            .child(icons::icon(icons::files::path(&format!("a.{}", kind.exts[0]), theme.mode.is_dark()), px(18.)).flex_shrink_0())
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(10.))
                    .items_baseline()
                    .child(div().flex_shrink_0().text_size(px(13.)).child(t(kind.name)))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(11.5)).text_color(theme.muted_foreground).child(exts)),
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
        let on = live && !asked;
        let mark = app.and_then(|a| a.icon).map(|icon| img(icon).size(px(18.)).flex_shrink_0().into_any_element());
        settings_panel::pick(mark, name, if on { lit(id) } else { 0. }, &theme)
            .id(SharedString::from(format!("app-{id}")))
            .w(APP_W)
            .flex_shrink_0()
            .opacity(if on { 1. } else { 0.45 })
            .child(crate::widgets::anchor(&self.anchors, id))
            .when(on, |d| {
                d.cursor_pointer().child(hover_layer(id)).on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                    swallow_click(window, cx);
                    this.list_apps(id, exts.clone(), e.position(), cx);
                }))
            })
            .into_any_element()
    }

    /// The apps that open such a file, Sekai first among them where it opens
    /// such files, and the way to any other.
    fn list_apps(&mut self, id: &'static str, exts: Vec<String>, at: Point<Pixels>, cx: &mut Context<Self>) {
        let now = defaults::of(&exts[0]);
        let mut paths = defaults::candidates(&exts[0]);
        if let Some(own) = defaults::own() {
            paths.retain(|p| *p != own);
            if kinds::opens(&exts[0]) {
                paths.insert(0, own);
            }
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
            self.set_app(exts, app, None, cx);
            return;
        }
        let ask = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = ask.await else { return };
            let Some(app) = paths.into_iter().next().filter(|p| p.extension().is_some_and(|e| e == "app")) else { return };
            let _ = this.update(cx, |this, cx| this.set_app(exts, app, None, cx));
        })
        .detach();
    }

    /// Asks the system to open these kinds with an app, one after another,
    /// since it puts each to the person in a box of its own, and shows what
    /// it then says it opens them with. A box answered no ends it. `of` is
    /// the group all of these are, when a whole one is given.
    fn set_app(&mut self, exts: Vec<String>, app: PathBuf, of: Option<Group>, cx: &mut Context<Self>) {
        let due = defaults::due(&exts, &app);
        if due.is_empty() || !self.set.apps.asked.is_empty() {
            return;
        }
        self.set.apps.asked.extend(exts.iter().cloned());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (all, mut given) = (due.len(), false);
            for (ix, ext) in due.into_iter().enumerate() {
                let _ = this.update(cx, |this, cx| {
                    this.set.apps.run = of.filter(|_| all > 1).map(|of| (of, ix + 1, all));
                    cx.notify();
                });
                let Some(answer) = defaults::set(&ext, &app) else { continue };
                if !matches!(answer.await, Ok(Ok(()))) {
                    break;
                }
                given = true;
            }
            // The Finder keeps the icons of the app before.
            if given {
                let exts = exts.clone();
                cx.background_executor().spawn(async move { crate::finder_icons::redraw(exts.iter().map(String::as_str)) }).detach();
            }
            let left = cx.background_executor().spawn(async { left_to_give() }).await;
            let _ = this.update(cx, |this, cx| {
                this.set.apps.asked.clear();
                (this.set.apps.run, this.set.apps.left) = (None, left);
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

#[cfg(test)]
mod tests {
    use super::{Group, Kind, in_turn, offered};

    /// Every kind's first extension is asked about before any kind's
    /// second, none is left out, and no web page is among them.
    #[test]
    fn a_group_is_asked_by_what_people_have_most() {
        for of in Group::ALL {
            let ours: Vec<&Kind> = offered(of).filter(|k| k.ours).collect();
            let turn = in_turn(of);
            assert!(!turn.iter().any(|ext| crate::defaults::is_page(ext)));
            assert!(ours.iter().zip(&turn).all(|(k, ext)| k.exts[0] == ext), "{of:?}: {turn:?}");
            assert_eq!(turn.len(), ours.iter().map(|k| k.exts.len()).sum::<usize>());
        }
    }
}
