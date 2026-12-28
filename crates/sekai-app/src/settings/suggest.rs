//! What comes next as a person writes: whether it is suggested, by which AI of theirs, and which of its models. What is wrong with an AI, not here, not signed in, a limit reached, is said beside the group's name with what to do.

use super::*;

use std::collections::HashMap;

use ::copilot::{fast_model, Agent, Failure, Offer};

use crate::copilot::{agent_of, pool, trouble};

/// What each AI last said of itself, asked off the window's thread, and which is being asked.
#[derive(Default)]
pub(crate) struct SuggestState {
    said: HashMap<Agent, Result<Offer, Failure>>,
    asking: Option<Agent>,
}

/// The mark an AI is known by.
fn mark_of(agent: Agent) -> &'static str {
    match agent {
        Agent::Claude => "icons/agents/claude.svg",
        Agent::Codex => "icons/agents/codex.svg",
    }
}

impl Shell {
    pub(super) fn suggest_group(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let set = &self.cfg.app.suggest;
        let agent = agent_of(set);
        let on = self.motion.switch(
            "suggest",
            set.on,
            Rc::new(|this: &mut Self, on, _, cx| {
                // The first time, the one of the two that is on this machine.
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
        let whose = div().w(CONTROL_W).child(self.motion.segmented(
            "suggest-agent",
            Agent::ALL.map(|a| (a.key(), mark_of(a), a.name().into())).to_vec(),
            agent.key(),
            true,
            Rc::new(|this: &mut Self, key, _, cx| {
                this.change(|c| c.app.suggest.agent = key.to_string(), cx);
                this.suggest_ask(cx);
            }),
            cx,
        ));
        let model = self.drop_control("suggest-model", self.suggest_model(agent), "icons/cube.svg", set.on, cx);
        let bad = self.suggest_trouble(agent).map(|why| div().id("suggest-trouble").min_w_0().truncate().text_size(px(11.5)).text_color(theme.danger).child(why).into_any_element());
        group(
            Some(t("Suggestions").into()),
            // Beside the group's name, where there is room for it in every state.
            bad,
            vec![
                // Where the words go is the one thing a person has to know before they turn it on.
                line(t("Suggest what comes next"), Some(tf("The words around the caret are sent to {maker}.", &[("maker", &agent.maker())]).into_any_element()), on, &theme),
                line(t("Written by"), None, whose.into_any_element(), &theme),
                line(t("Model"), None, model, &theme),
            ],
            &theme,
        )
    }

    /// What stands in the way of an AI's suggestions, with what to do about it.
    fn suggest_trouble(&self, agent: Agent) -> Option<SharedString> {
        if !self.cfg.app.suggest.on {
            return None;
        }
        let why = match self.set.suggest.said.get(&agent) {
            Some(Err(why)) => Some(why.clone()),
            Some(Ok(offer)) if !offer.signed_in => Some(Failure::SignedOut),
            _ => trouble(),
        }?;
        Some(match why {
            Failure::Missing => tf("{name} is not installed.", &[("name", &agent.name())]).into(),
            Failure::SignedOut => tf("Not signed in. Run {command} in a terminal.", &[("command", &agent.sign_in())]).into(),
            Failure::Old => tf("Update {name} to use it here.", &[("name", &agent.name())]).into(),
            Failure::Refused(words) if !words.trim().is_empty() => words.into(),
            Failure::Refused(_) | Failure::Ended | Failure::Slow | Failure::Stopped => tf("{name} did not answer.", &[("name", &agent.name())]).into(),
        })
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

    /// The AI chosen asked who is signed in and which models it has, as the page is shown, as its window comes to the front and as another is chosen. No model is called, and nothing is asked while it is off.
    pub(crate) fn suggest_ask(&mut self, cx: &mut Context<Self>) {
        let agent = agent_of(&self.cfg.app.suggest);
        if !self.cfg.app.suggest.on || self.settings_section != "writing" || self.set.suggest.asking == Some(agent) {
            return;
        }
        self.set.suggest.asking = Some(agent);
        let said = cx.background_spawn(async move { pool().offer(agent, true) });
        cx.spawn(async move |this, cx| {
            let said = said.await;
            let _ = this.update(cx, |this, cx| {
                if this.set.suggest.asking == Some(agent) {
                    this.set.suggest.asking = None;
                }
                this.set.suggest.said.insert(agent, said);
                cx.notify();
            });
        })
        .detach();
    }
}
