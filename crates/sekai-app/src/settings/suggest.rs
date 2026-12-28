//! What comes next as a person writes: whether it is suggested, by which AI of theirs, and which of its models. One that is not here or not signed in says so in the place of its models, with what to do; anything else that is wrong with it (a limit reached) is said beside the group's name.

use super::*;

use std::collections::HashMap;

use ::copilot::{fast_model, Agent, Failure, Offer};

use crate::copilot::{agent_of, look, pool, trouble};
use crate::widgets::Swap;

/// What each AI last said of itself, asked off the window's thread, and which is being asked.
#[derive(Default)]
pub(crate) struct SuggestState {
    said: HashMap<Agent, Result<Offer, Failure>>,
    asking: Option<Agent>,
    /// The one last found ready, and when.
    ready: Option<(Agent, Instant)>,
    /// What stands at the third row, as it changes.
    stands: Swap<Stands>,
    /// The command to sign in was copied, a moment ago.
    copied: Option<Instant>,
}

/// What stands under the choice of an AI: its models, or why there are none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Stands {
    Models,
    Missing(Agent),
    SignedOut(Agent),
}

impl Stands {
    fn of(agent: Agent, why: Option<&Failure>) -> Stands {
        match why {
            Some(Failure::Missing) => Stands::Missing(agent),
            Some(Failure::SignedOut) => Stands::SignedOut(agent),
            _ => Stands::Models,
        }
    }
}

/// How long the check mark stands on what was copied.
const COPIED: Duration = Duration::from_millis(1500);

/// How long an AI found ready is taken to be so as the window comes to the front: asking starts its program, some 130 MB of one, and a sign-in that ends meanwhile is said by the next question.
const READY: Duration = Duration::from_secs(60);

/// The mark an AI is known by.
fn mark_of(agent: Agent) -> &'static str {
    match agent {
        Agent::Claude => "icons/agents/claude.svg",
        Agent::Codex => "icons/agents/codex.svg",
        Agent::Antigravity => "icons/agents/antigravity.svg",
    }
}

/// What is wrong with an AI that is here and signed in, in a line.
fn suggest_trouble(agent: Agent, why: Failure) -> Option<SharedString> {
    Some(match why {
        Failure::Missing | Failure::SignedOut => return None,
        Failure::Old => tf("Update {name} to use it here.", &[("name", &agent.name())]).into(),
        Failure::Refused(words) if !words.trim().is_empty() => words.into(),
        Failure::Refused(_) | Failure::Ended | Failure::Slow | Failure::Stopped => tf("{name} did not answer.", &[("name", &agent.name())]).into(),
    })
}

/// A word in the place of a choice, and what to do about it at the right end, where the choices end.
fn stands_row(words: &'static str, does: impl IntoElement, theme: &gpui_component::Theme) -> AnyElement {
    h_flex().w(CONTROL_W).h(CONTROL_H).items_center().justify_between().child(div().text_size(px(12.5)).text_color(theme.muted_foreground).child(words)).child(does).into_any_element()
}

impl Shell {
    pub(super) fn suggest_group(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let set = self.cfg.app.suggest.clone();
        let agent = agent_of(&set);
        let on = self.motion.switch(
            "suggest",
            set.on,
            Rc::new(|this: &mut Self, on, _, cx| {
                // The first time, the one of them that is on this machine.
                let other = Agent::ALL.into_iter().find(|a| on && *a != agent_of(&this.cfg.app.suggest) && pool().has(*a)).filter(|_| !pool().has(agent_of(&this.cfg.app.suggest)));
                this.change(
                    |c| {
                        c.app.suggest.on = on;
                        if let Some(a) = other {
                            c.app.suggest.agent = a.key().into();
                        }
                    },
                    cx,
                );
                this.suggest_ask(cx);
            }),
            cx,
        );
        let whose = div().w(CONTROL_W).child(self.motion.segments_inked(
            "suggest-agent",
            Agent::ALL.map(|a| (a.key(), mark_of(a), a.name().into())).to_vec(),
            agent.key(),
            true,
            px(11.),
            &|key| Agent::of(key).map(|a| rgb(a.color(theme.mode.is_dark())).into()),
            Rc::new(|this: &mut Self, key, _, cx| {
                this.change(|c| c.app.suggest.agent = key.to_string(), cx);
                this.suggest_ask(cx);
            }),
            cx,
        ));
        let why = self.suggest_why(agent);
        let to = Stands::of(agent, why.as_ref());
        let mut stands = std::mem::take(&mut self.set.suggest.stands);
        let model = div().w(CONTROL_W).child(stands.drawn(to, px(0.), |s, _| match s {
            Stands::Models => self.drop_control("suggest-model", self.suggest_model(agent), "icons/cube.svg", set.on, cx),
            Stands::Missing(who) => self.suggest_missing(who, cx),
            Stands::SignedOut(who) => self.suggest_signed_out(who, cx),
        }));
        self.set.suggest.stands = stands;
        let bad = why.and_then(|why| suggest_trouble(agent, why)).map(|why| div().id("suggest-trouble").min_w_0().truncate().text_size(px(11.5)).text_color(theme.danger).child(why).into_any_element());
        group(
            Some(t("Suggestions").into()),
            // Beside the group's name, where there is room for it in every state.
            bad,
            vec![
                // Where the words go is the one thing a person has to know before they turn it on.
                line(t("Suggest what comes next"), Some(tf("The words around the caret are sent to {maker}.", &[("maker", &agent.maker())]).into_any_element()), on, &theme),
                line(t("Written by"), None, whose.into_any_element(), &theme),
                line(t("Model"), None, model.into_any_element(), &theme),
            ],
            &theme,
        )
    }

    /// What stands in the way of an AI's suggestions.
    fn suggest_why(&self, agent: Agent) -> Option<Failure> {
        if !self.cfg.app.suggest.on {
            return None;
        }
        match self.set.suggest.said.get(&agent) {
            Some(Err(why)) => Some(why.clone()),
            Some(Ok(offer)) if !offer.signed_in => Some(Failure::SignedOut),
            _ => trouble(),
        }
    }

    /// An AI that is not on this machine, and the way to its maker's page on installing it.
    fn suggest_missing(&self, agent: Agent, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let page = agent.install_page();
        let pill = choice_pill("suggest-install", "icons/external-link.svg", t("Install"), Press::Quiet, false, &theme).on_click(move |_, _, cx| crate::sys::go(page, cx));
        stands_row(t("Not installed"), pill, &theme)
    }

    /// Nobody signed in to an AI, and the command that signs in: a press copies it.
    fn suggest_signed_out(&self, agent: Agent, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let command = agent.sign_in();
        let done = self.set.suggest.copied.is_some_and(|at| at.elapsed() < COPIED);
        let plate = h_flex()
            .id("suggest-sign-in")
            .relative()
            .h(CONTROL_H)
            .px(px(10.))
            .gap(px(8.))
            .items_center()
            .rounded(px(8.))
            .cursor_pointer()
            .bg(gpui_component::input::ground(&theme))
            .child(div().absolute().inset_0().rounded(px(8.)).bg(theme.foreground.opacity(0.05 * lit("suggest-sign-in"))))
            .child(hover_layer("suggest-sign-in"))
            .child(div().font_family(theme.mono_font_family.clone()).text_size(px(12.)).child(command))
            .child(Icon::default().path(if done { "icons/check.svg" } else { "icons/copy.svg" }).with_size(px(14.)).flex_shrink_0().text_color(if done { theme.link } else { theme.muted_foreground }))
            .managed_tooltip(move |window, cx| tip(if done { t("Copied") } else { t("Copy") }, window, cx))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(command.into()));
                this.set.suggest.copied = Some(Instant::now());
                cx.notify();
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(COPIED).await;
                    let _ = this.update(cx, |_, cx| cx.notify());
                })
                .detach();
            }));
        stands_row(t("Not signed in"), plate, &theme)
    }

    fn suggest_offer(&self, agent: Agent) -> &[::copilot::Model] {
        self.set.suggest.said.get(&agent).and_then(|s| s.as_ref().ok()).map_or(&[], |o| o.models.as_slice())
    }

    /// The fast model an AI is asked of while none is chosen, by its name on the list.
    fn suggest_fast(&self, agent: Agent) -> Option<String> {
        let models = self.suggest_offer(agent);
        let fast = fast_model(agent, models.iter().map(|m| (m.key.as_str(), m.resolved.as_str(), m.detail.as_str())))?;
        models.iter().find(|m| m.key == fast || m.resolved.starts_with(&fast)).map(|m| m.label.clone())
    }

    fn suggest_model(&self, agent: Agent) -> SharedString {
        let chosen = self.cfg.app.suggest.model(agent.key());
        if !chosen.is_empty() {
            return self.suggest_offer(agent).iter().find(|m| m.key == chosen).map_or_else(|| chosen.to_string(), |m| m.label.clone()).into();
        }
        match self.suggest_fast(agent) {
            Some(fast) => format!("{} ({fast})", t("Default")).into(),
            None => t("Default").into(),
        }
    }

    pub(super) fn suggest_models(&self) -> Vec<Entry> {
        let agent = agent_of(&self.cfg.app.suggest);
        let chosen = self.cfg.app.suggest.model(agent.key());
        let fast = self.suggest_fast(agent).map_or_else(|| t("Default").to_string(), |fast| format!("{} ({fast})", t("Default")));
        let one = |id: &str, label: String| Entry::Choice { id: id.to_string().into(), icon: "icons/cube.svg", label: label.into(), picture: false, chosen: chosen == id };
        // Claude Code's `default` is the person's own for long work.
        let rest: Vec<Entry> = self.suggest_offer(agent).iter().filter(|m| m.key != "default").map(|m| one(&m.key, m.label.clone())).collect();
        std::iter::once(one("", fast)).chain((!rest.is_empty()).then_some(Entry::Rule)).chain(rest).collect()
    }

    /// `suggest_ask` as the settings come to the front, but of one found ready a moment ago that nothing has gone wrong with since.
    pub(crate) fn suggest_ask_again(&mut self, cx: &mut Context<Self>) {
        let ready = |(agent, at): (Agent, Instant)| agent == agent_of(&self.cfg.app.suggest) && at.elapsed() < READY;
        if self.cfg.app.suggest.on && !(self.set.suggest.ready.is_some_and(ready) && trouble().is_none()) {
            self.suggest_ask(cx);
        }
    }

    /// The AI chosen asked who is signed in and which models it has, as the page is shown, as its window comes to the front and as another is chosen. No model is called, and nothing is asked while it is off.
    pub(crate) fn suggest_ask(&mut self, cx: &mut Context<Self>) {
        let agent = agent_of(&self.cfg.app.suggest);
        if !self.cfg.app.suggest.on || self.settings_section != "writing" || self.set.suggest.asking == Some(agent) {
            return;
        }
        self.set.suggest.asking = Some(agent);
        let said = cx.background_spawn(async move { look(agent) });
        cx.spawn(async move |this, cx| {
            let said = said.await;
            let _ = this.update(cx, |this, cx| {
                if this.set.suggest.asking == Some(agent) {
                    this.set.suggest.asking = None;
                }
                this.set.suggest.ready = said.as_ref().is_ok_and(|o| o.signed_in).then(|| (agent, Instant::now()));
                this.set.suggest.said.insert(agent, said);
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use gpui::AssetSource as _;

    use super::{agent_of, mark_of, suggest_trouble, Agent, Failure, Stands};

    /// A model chosen is one AI's, and stays chosen while another writes.
    #[test]
    fn each_ai_keeps_the_model_chosen_for_it() {
        let mut set = sekai_core::config::Suggest::default();
        for agent in Agent::ALL {
            set.set_model(agent.key(), agent.name());
        }
        for agent in Agent::ALL {
            assert_eq!(set.model(agent.key()), agent.name());
            assert_eq!(agent_of(&sekai_core::config::Suggest { agent: agent.key().into(), ..set.clone() }), agent);
        }
    }

    /// What is wrong is said once: in the place of the models, or beside the group's name with the models left to choose from.
    #[test]
    fn what_is_wrong_with_an_ai_is_said_in_one_place() {
        let limit = Failure::Refused("You've hit your limit".into());
        for agent in Agent::ALL {
            for why in [Failure::Missing, Failure::SignedOut, Failure::Old, Failure::Ended, limit.clone()] {
                let instead = Stands::of(agent, Some(&why)) != Stands::Models;
                assert_ne!(instead, suggest_trouble(agent, why.clone()).is_some(), "{agent:?} {why:?}");
            }
            assert_eq!(Stands::of(agent, None), Stands::Models);
            assert!(crate::assets::Assets.load(mark_of(agent)).unwrap().is_some(), "{agent:?} has its mark");
        }
    }
}
