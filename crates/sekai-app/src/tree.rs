//! The folder in the sidebar, as a tree: its folders first, each opened
//! and closed by a press and read off the disk the first time it is, and
//! its files, each a press from its tab. The folders showing are read
//! again every couple of seconds while the tree is there to see, off the
//! main thread, so a file another program makes is there.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::*;

use crate::shell::Shell;

/// How tall a row stands, and how far a level is in.
pub const ROW_H: f32 = 26.;
pub const LEVEL: f32 = 16.;
/// How often the folders showing are read again.
const AGAIN: Duration = Duration::from_secs(2);
/// The most of one folder's entries that are listed.
const MOST: usize = 5000;

#[derive(Clone, PartialEq)]
pub struct Node {
    pub path: PathBuf,
    pub name: String,
    pub folder: bool,
}

#[derive(Default)]
pub struct Tree {
    pub root: Option<PathBuf>,
    open: HashSet<PathBuf>,
    listed: HashMap<PathBuf, Rc<Vec<Node>>>,
    asked: Option<Instant>,
    asking: bool,
    /// The row a right click or a press was last on.
    pub picked: Option<PathBuf>,
}

/// A folder's entries: folders first, each by name in the order a person
/// counts in, what begins with a dot left out.
fn list(dir: &Path) -> Vec<Node> {
    let mut all: Vec<Node> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            (!name.starts_with('.')).then(|| Node { folder: e.path().is_dir(), path: e.path(), name })
        })
        .take(MOST)
        .collect();
    all.sort_by_cached_key(|n| (!n.folder, sekai_core::files::name_order(&n.name)));
    all
}

impl Tree {
    /// Another folder in the sidebar.
    pub fn set_root(&mut self, root: Option<PathBuf>) {
        if self.root != root {
            *self = Self { root, ..Self::default() };
        }
    }

    pub fn is_open(&self, dir: &Path) -> bool {
        self.open.contains(dir)
    }

    pub fn toggle(&mut self, dir: &Path) {
        if !self.open.remove(dir) {
            self.open.insert(dir.to_path_buf());
        }
        self.asked = None;
    }

    /// The folders showing are read at the next look, not when they are due.
    pub fn read_again(&mut self) {
        self.asked = None;
    }

    pub fn any_open(&self) -> bool {
        !self.open.is_empty()
    }

    pub fn collapse(&mut self) {
        self.open.clear();
    }

    /// The rows that show, in order, each with how deep it is. None until
    /// the folder has been read.
    pub fn rows(&self) -> Option<Vec<(Node, usize)>> {
        let root = self.root.as_ref()?;
        self.listed.get(root)?;
        let mut out = Vec::new();
        self.walk(root, 0, &mut out);
        Some(out)
    }

    fn walk(&self, dir: &Path, depth: usize, out: &mut Vec<(Node, usize)>) {
        let Some(nodes) = self.listed.get(dir) else { return };
        for n in nodes.iter() {
            out.push((n.clone(), depth));
            if n.folder && self.open.contains(&n.path) {
                self.walk(&n.path, depth + 1, out);
            }
        }
    }
}

impl Shell {
    /// The folders showing read again when they are due.
    pub(crate) fn sync_tree(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.tree.root.clone() else { return };
        if self.tree.asking || self.tree.asked.is_some_and(|at| at.elapsed() < AGAIN) {
            return;
        }
        self.tree.asking = true;
        let dirs: Vec<PathBuf> = std::iter::once(root.clone()).chain(self.tree.open.iter().cloned()).collect();
        cx.spawn(async move |this, cx| {
            let read = cx.background_executor().spawn(async move { dirs.into_iter().map(|d| (list(&d), d)).collect::<Vec<_>>() }).await;
            let _ = this.update(cx, |this, cx| {
                this.tree.asking = false;
                if this.tree.root.as_ref() != Some(&root) {
                    return cx.notify();
                }
                this.tree.asked = Some(Instant::now());
                let mut changed = false;
                for (nodes, dir) in read {
                    if this.tree.listed.get(&dir).is_none_or(|was| **was != nodes) {
                        this.tree.listed.insert(dir, Rc::new(nodes));
                        changed = true;
                    }
                }
                if changed {
                    cx.notify();
                }
            });
        })
        .detach();
    }
}
