//! What comes next as a person writes, from the AI they have: the studio's copilot (`crates/copilot`) set by the settings and handed to the files' panes (`file_view::suggest`).

use std::path::Path;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use ::copilot::{Agent, Choice, Copilot, House, Pool};
use futures::channel::oneshot;
use sekai_core::config::Suggest;

struct Whole {
    pool: Arc<Pool>,
    copilot: Copilot,
}

fn whole() -> &'static Whole {
    static WHOLE: OnceLock<Whole> = OnceLock::new();
    WHOLE.get_or_init(|| {
        let pool = Pool::new(House::usual("Sekai", env!("CARGO_PKG_VERSION"), sekai_core::paths::root().join("run").join("copilot")));
        Whole { copilot: Copilot::new(pool.clone()), pool }
    })
}

/// The agents' processes, for the settings to ask who is signed in.
pub fn pool() -> Arc<Pool> {
    whole().pool.clone()
}

/// Whether an AI is ready, asked of it anew. It waits for the AI: off the window's thread.
pub fn look(agent: Agent) -> Result<::copilot::Offer, ::copilot::Failure> {
    whole().copilot.look(agent)
}

/// Why nothing came the last time something was asked, while that stands.
pub fn trouble() -> Option<::copilot::Failure> {
    whole().copilot.trouble()
}

/// The settings as they are now. Off, nothing of it is made.
pub fn take(set: &Suggest) {
    thread_local! {
        static ON: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    let agent = agent_of(set);
    if set.on {
        whole().copilot.set(Some(Choice { agent, model: Some(set.model(agent.key()).to_string()).filter(|m| !m.is_empty()) }));
    } else if ON.get() {
        whole().copilot.set(None);
    }
    if ON.replace(set.on) != set.on {
        file_view::suggest::set(set.on.then(|| Rc::new(Next(whole().copilot.clone())) as Rc<dyn file_view::suggest::Suggest>));
    }
}

pub fn agent_of(set: &Suggest) -> Agent {
    Agent::of(&set.agent).unwrap_or(Agent::Claude)
}

struct Next(Copilot);

impl file_view::suggest::Suggest for Next {
    fn takes(&self, path: &Path, bytes: usize) -> bool {
        bytes <= ::copilot::FILE_MOST && ::copilot::sent(path)
    }

    fn next(&self, p: file_view::suggest::Place) -> oneshot::Receiver<Option<String>> {
        let (tell, said) = oneshot::channel();
        self.0.next(::copilot::Place { name: p.name, lang: p.lang, before: p.before, after: p.after }, move |found| {
            let _ = tell.send(found);
        });
        said
    }

    fn leave(&self) {
        self.0.cancel();
    }

    fn ready(&self) {
        self.0.warm();
    }
}
