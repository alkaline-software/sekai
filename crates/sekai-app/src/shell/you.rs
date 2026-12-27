//! The person's name: in the first page's greeting, and on what they say in a
//! document, a table, a deck and a PDF, until they give another there. It is the
//! studio's, kept once for every app in `~/.alkaline/you/` (`sekai_core::you`):
//! typed here, every app shows it, and typed in another app, it is here when a
//! window of Sekai next comes to the front. The picture kept beside it is the
//! other apps' to show.

use super::*;
use gpui_component::input::{InputEvent, InputState};
use sekai_core::you::{self, You};

thread_local! {
    static ACCOUNT: String = crate::sys::user_first_name();
}

/// The person, looked for once and not at a draw.
#[derive(Clone, Default)]
pub(crate) struct Me {
    pub you: You,
}

impl Me {
    pub fn of(you: You) -> Self {
        file_view::set_author(&you.name);
        Self { you }
    }

    /// The name they gave, or the first of the account's.
    pub fn name(&self) -> String {
        if self.you.name.is_empty() { ACCOUNT.with(|a| a.clone()) } else { self.you.name.clone() }
    }
}

impl Shell {
    /// The person read again, as another app may have changed them.
    pub(super) fn read_you(&mut self, cx: &mut Context<Self>) {
        let you = you::read();
        if you != self.me.you {
            self.take_you(you, cx);
        }
    }

    pub(super) fn take_you(&mut self, you: You, cx: &mut Context<Self>) {
        self.me = Me::of(you);
        // The field is the settings window's; its words change only when
        // they differ from what it holds.
        if let (Some(input), Some(handle)) = (self.set.name.clone(), self.settings) {
            let name = self.me.you.name.clone();
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, cx| {
                    input.update(cx, |s, cx| {
                        if s.value().trim() != name {
                            s.set_value(name, window, cx);
                        }
                    })
                });
            });
        }
        cx.notify();
    }

    /// The name's field, made with the settings' window, which it belongs
    /// to; each change is kept as it is typed.
    pub(crate) fn make_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (account, given) = (ACCOUNT.with(|a| a.clone()), self.me.you.name.clone());
        let input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder(if account.is_empty() { t("Your name").to_string() } else { account });
            s.set_value(given, window, cx);
            s
        });
        cx.subscribe_in(&input, window, |this, input, ev: &InputEvent, _, cx| {
            if let InputEvent::Change = ev {
                let name = input.read(cx).value().trim().to_string();
                if name != this.me.you.name {
                    if let Err(e) = you::set_name(&name) {
                        this.say(tf("The settings could not be written: {e}", &[("e", &e)]), true, cx);
                    }
                    file_view::set_author(&name);
                    this.me.you.name = name;
                    cx.notify();
                }
            }
        })
        .detach();
        self.set.name = Some(input);
    }
}
