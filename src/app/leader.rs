//! The leader menu: the leader (`Space` unless `[keys.leader]` says
//! otherwise), then one or two keys, in every panel and, with the vim
//! keymap, in the editor's normal and visual modes. While a sequence is
//! being typed, a popup at the bottom right lists the keys of the level
//! reached ([`Menu::level`]): after the leader the whole menu, its groups
//! marked `+`; after a group's key, that group's commands.
//!
//! [`MENU`] declares the commands: a name (its key in `[keys.leader]`), a
//! default key, the title the popup shows, and either the [`Action`] it
//! runs or its subcommands. [`build`] applies `[keys.leader]` to it: the
//! leader and each command's key are plain characters, and two commands of
//! one level never share a key (a conflict resolves as in the other key
//! tables: against a default the user's key goes, between two user keys
//! the later one in [`MENU`] order goes).

use std::collections::BTreeMap;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::keys::{leader_char, resolve, Action, Clash, Clashes, KeyTable};
use crate::config::keys::KeySpec;
use crate::i18n::{trf, Msg};

/// The name of the leader itself in `[keys.leader]`.
pub const LEADER: &str = "leader";

/// One command of the default menu ([`MENU`]).
pub struct Spec {
    /// Its name in `[keys.leader]`.
    pub name: &'static str,
    /// Its key after the leader (and after its group's key).
    pub key: char,
    /// What the popup calls it.
    pub title: Msg,
    /// What it runs; `None` for a group.
    pub action: Option<Action>,
    /// A group's commands.
    pub children: &'static [Spec],
}

/// A command the popup names by its action.
const fn leaf(name: &'static str, key: char, action: Action) -> Spec {
    Spec {
        name,
        key,
        title: action.title(),
        action: Some(action),
        children: &[],
    }
}

/// A command the popup names `title` rather than by its action: the panel
/// toggles read "Files", not "Files: show, focus, hide".
const fn named(name: &'static str, key: char, title: Msg, action: Action) -> Spec {
    Spec {
        name,
        key,
        title,
        action: Some(action),
        children: &[],
    }
}

/// A group: its key shows its `children`.
const fn group(name: &'static str, key: char, title: Msg, children: &'static [Spec]) -> Spec {
    Spec {
        name,
        key,
        title,
        action: None,
        children,
    }
}

/// The default menu, in the order the popup lists it (down each column,
/// then the next): the five panels first, then the groups and the rest.
pub const MENU: &[Spec] = &[
    named("files", 'e', Msg::FilesTitle, Action::ToggleFiles),
    named("databases", 'd', Msg::DbTreeTitle, Action::ToggleDatabases),
    named("result", 'r', Msg::ResultTitleEmpty, Action::ToggleResult),
    named("output", 'o', Msg::OutputTitle, Action::ToggleOutput),
    named("ai", 'a', Msg::AiTitle, Action::ToggleAi),
    group(
        "connection",
        'c',
        Msg::LeaderConnection,
        &[
            leaf("connect", 'c', Action::ChooseConnection),
            leaf("new_connection", 'a', Action::DbNewConnection),
            leaf("edit_connection", 'e', Action::DbEditConnection),
            leaf("delete_connection", 'd', Action::DbDeleteConnection),
            leaf("reload", 'r', Action::DbReload),
        ],
    ),
    group(
        "tab",
        't',
        Msg::LeaderTab,
        &[
            leaf("new_console", 'n', Action::NewConsole),
            leaf("close_tab", 'x', Action::CloseTab),
            leaf("save", 's', Action::Save),
        ],
    ),
    group(
        "query",
        'q',
        Msg::LeaderQuery,
        &[
            leaf("run", 'r', Action::Run),
            leaf("explain", 'e', Action::Explain),
            leaf("explain_analyze", 'a', Action::ExplainAnalyze),
            leaf("format", 'f', Action::Format),
        ],
    ),
    group(
        "grid",
        'g',
        Msg::LeaderGrid,
        &[
            leaf("export", 'e', Action::ExportResult),
            leaf("copy", 'y', Action::CopySelection),
            leaf("copy_as", 'a', Action::CopyAs),
            leaf("search", '/', Action::ResultSearch),
            leaf("view_cell", 'v', Action::ViewCell),
            leaf("prev_result", '[', Action::PrevResultTab),
            leaf("next_result", ']', Action::NextResultTab),
        ],
    ),
    // The tabs lie left to right: `h` and `l` step through them.
    leaf("prev_tab", 'h', Action::PrevTab),
    leaf("next_tab", 'l', Action::NextTab),
    leaf("find", 'f', Action::Find),
    // `Ctrl+H` moves the focus: replace has no lower-case key left near.
    leaf("replace", 'R', Action::Replace),
    group(
        "transaction",
        'x',
        Msg::LeaderTransaction,
        &[
            leaf("commit", 'c', Action::Commit),
            leaf("rollback", 'r', Action::Rollback),
            leaf("tx_mode", 'm', Action::ToggleTxMode),
        ],
    ),
    named("ai_mode", 'm', Msg::LeaderAiMode, Action::AiToggleMode),
    group(
        "window",
        'w',
        Msg::LeaderWindow,
        &[
            leaf("fullscreen", 'f', Action::Fullscreen),
            leaf("reset_layout", 'r', Action::ResetLayout),
        ],
    ),
    leaf("palette", 'p', Action::CommandPalette),
    leaf("help", '?', Action::Help),
];

/// A command with its effective key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// Its name in `[keys.leader]`.
    pub name: &'static str,
    /// Its key after the leader (and after its group's key).
    pub key: char,
    /// What the popup calls it.
    pub title: Msg,
    /// What it runs; `None` for a group.
    pub action: Option<Action>,
    /// A group's commands.
    pub children: Vec<Node>,
}

impl Node {
    /// Whether its key opens the next level rather than running something.
    pub fn is_group(&self) -> bool {
        self.action.is_none()
    }
}

/// The menu with `[keys.leader]` applied; built once at startup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu {
    /// The leader.
    pub leader: char,
    /// The menu's first level.
    pub top: Vec<Node>,
}

impl Default for Menu {
    fn default() -> Self {
        Menu {
            leader: ' ',
            top: MENU.iter().map(Spec::to_node).collect(),
        }
    }
}

impl Spec {
    fn to_node(&self) -> Node {
        Node {
            name: self.name,
            key: self.key,
            title: self.title,
            action: self.action,
            children: self.children.iter().map(Spec::to_node).collect(),
        }
    }
}

/// The key `c` as the help and the popup write it (the space as `<Space>`).
pub fn notation(c: char) -> String {
    if c == ' ' {
        "<Space>".to_string()
    } else {
        c.to_string()
    }
}

/// The key `c` as the warnings write it (the space as `Space`).
fn key_label(c: char) -> String {
    if c == ' ' {
        "Space".to_string()
    } else {
        c.to_string()
    }
}

/// Every command of `specs` below `prefix`, in menu order (a command, then
/// its subcommands): its path from the top, and the command.
fn flatten<'a>(specs: &'a [Spec], prefix: &[usize], out: &mut Vec<(Vec<usize>, &'a Spec)>) {
    for (i, s) in specs.iter().enumerate() {
        let mut path = prefix.to_vec();
        path.push(i);
        let children = s.children;
        out.push((path.clone(), s));
        flatten(children, &path, out);
    }
}

/// [`MENU`] with the `[keys.leader]` table applied. Every problem gives a
/// warning (in the current locale) and the command keeps its default key:
/// an unknown name, a leader or a key that is not one plain character, and
/// a conflict between two commands of one level.
pub fn build(entries: Option<&BTreeMap<String, KeySpec>>, warnings: &mut Vec<String>) -> Menu {
    let mut menu = Menu::default();
    let Some(entries) = entries else {
        return menu;
    };
    let table = KeyTable::Leader.name();
    let bad = |warnings: &mut Vec<String>, name: &str, (key, why): (String, String)| {
        warnings.push(trf(
            Msg::KeysBadKey,
            &[
                ("key", &key),
                ("table", &table),
                ("name", &name),
                ("why", &why),
            ],
        ));
    };
    let mut specs = Vec::new();
    flatten(MENU, &[], &mut specs);
    for name in entries.keys() {
        if *name != LEADER && !specs.iter().any(|(_, s)| s.name == name) {
            warnings.push(trf(
                Msg::KeysUnknownAction,
                &[("name", name), ("table", &table)],
            ));
        }
    }
    if let Some(spec) = entries.get(LEADER) {
        match leader_char(spec, Msg::KeyWhyLeaderPlain) {
            Ok(c) => menu.leader = c,
            Err(e) => bad(warnings, LEADER, e),
        }
    }
    // The user keys that could be read: the command (its index into
    // `specs`) and its key, in menu order.
    let mut given: Vec<(usize, char)> = Vec::new();
    for (i, (_, s)) in specs.iter().enumerate() {
        if let Some(spec) = entries.get(s.name) {
            match leader_char(spec, Msg::KeyWhyLeaderChar) {
                Ok(c) => given.push((i, c)),
                Err(e) => bad(warnings, s.name, e),
            }
        }
    }
    // The key of command `i` given the user keys that are `on`: its own
    // user key, else its default; with the user entry that gives it.
    let key_of = |i: usize, on: &[bool]| -> (char, Option<usize>) {
        match given.iter().position(|(j, _)| *j == i) {
            Some(e) if on[e] => (given[e].1, Some(e)),
            _ => (specs[i].1.key, None),
        }
    };
    // Each level on its own: a user key clashes with another command of
    // the same level that has it.
    let clashes = |on: &[bool]| -> Clashes {
        let parent = |i: usize| &specs[i].0[..specs[i].0.len() - 1];
        given
            .iter()
            .map(|&(i, c)| {
                let mut found = (None, None);
                for (j, other) in specs.iter().enumerate() {
                    if j == i || parent(j) != parent(i) {
                        continue;
                    }
                    let (other_key, owner) = key_of(j, on);
                    if other_key != c {
                        continue;
                    }
                    let clash = Clash {
                        key: key_label(c),
                        other: owner,
                        other_name: format!("{table}.{}", other.1.name),
                    };
                    match owner {
                        None => found.0 = found.0.or(Some(clash)),
                        Some(_) => found.1 = found.1.or(Some(clash)),
                    }
                }
                found
            })
            .collect()
    };
    let (active, dropped) = resolve(given.len(), clashes);
    for (e, clash) in dropped {
        warnings.push(clash.warning(table, specs[given[e].0].1.name));
    }
    for (e, &(i, c)) in given.iter().enumerate() {
        if active[e] {
            menu.node_mut(&specs[i].0).unwrap().key = c;
        }
    }
    menu
}

/// What a key means to a sequence in progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Runs this action; the sequence is over.
    Action(Action),
    /// A group's key (its index in the level): the sequence goes on with
    /// the group's commands.
    Group(usize),
    /// Not a key of the level.
    Miss,
}

impl Menu {
    /// The commands offered after the sequence `path` (the whole menu
    /// when nothing was typed after the leader).
    pub fn level(&self, path: &[usize]) -> &[Node] {
        path.iter().fold(self.top.as_slice(), |nodes, i| {
            nodes.get(*i).map_or(nodes, |n| n.children.as_slice())
        })
    }

    /// The command the sequence `path` reached.
    pub fn node(&self, path: &[usize]) -> Option<&Node> {
        let (last, parents) = path.split_last()?;
        self.level(parents).get(*last)
    }

    fn node_mut(&mut self, path: &[usize]) -> Option<&mut Node> {
        let (last, parents) = path.split_last()?;
        self.level_mut(parents).get_mut(*last)
    }

    fn level_mut(&mut self, path: &[usize]) -> &mut [Node] {
        path.iter().fold(&mut self.top[..], |nodes, i| {
            let i = *i;
            if i < nodes.len() {
                &mut nodes[i].children[..]
            } else {
                nodes
            }
        })
    }

    /// The path of the command called `name` ([`Spec::name`]).
    pub fn path_of(&self, name: &str) -> Option<Vec<usize>> {
        let mut found = Vec::new();
        fn go(nodes: &[Node], prefix: &[usize], name: &str, found: &mut Vec<usize>) -> bool {
            for (i, n) in nodes.iter().enumerate() {
                let mut path = prefix.to_vec();
                path.push(i);
                if n.name == name {
                    *found = path;
                    return true;
                }
                if go(&n.children, &path, name, found) {
                    return true;
                }
            }
            false
        }
        go(&self.top, &[], name, &mut found).then_some(found)
    }

    /// The index, in [`Menu::level`] of `path`, of the command whose key
    /// is `c`.
    pub fn position(&self, path: &[usize], c: char) -> Option<usize> {
        self.level(path).iter().position(|n| n.key == c)
    }

    /// What `k` means after the sequence `path`: a plain character runs
    /// the command bound to it or opens the group it names; anything else
    /// is a miss.
    pub fn step(&self, path: &[usize], k: &KeyEvent) -> Step {
        let plain = !k
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        match k.code {
            KeyCode::Char(c) if plain => match self.position(path, c) {
                Some(i) => match self.level(path)[i].action {
                    Some(a) => Step::Action(a),
                    None => Step::Group(i),
                },
                None => Step::Miss,
            },
            _ => Step::Miss,
        }
    }

    /// The leader in the help's notation: `<Space>`, or the character.
    pub fn leader_label(&self) -> String {
        notation(self.leader)
    }

    /// The sequence `path` in the help's notation (`<Space>`, `<Space>c`,
    /// `<Space>cc`): the leader and the keys typed after it.
    pub fn sequence(&self, path: &[usize]) -> String {
        let mut s = self.leader_label();
        let mut nodes = self.top.as_slice();
        for i in path {
            match nodes.get(*i) {
                Some(n) => {
                    s.push_str(&notation(n.key));
                    nodes = n.children.as_slice();
                }
                None => break,
            }
        }
        s
    }

    /// Every command that runs something, in menu order: its sequence and
    /// the title the help gives its action (the help and the shortcuts
    /// reference list them).
    pub fn help(&self) -> Vec<(String, Msg)> {
        let mut out = Vec::new();
        fn go(menu: &Menu, path: &[usize], out: &mut Vec<(String, Msg)>) {
            for (i, n) in menu.level(path).iter().enumerate() {
                let mut p = path.to_vec();
                p.push(i);
                match n.action {
                    Some(a) => out.push((menu.sequence(&p), a.help_title())),
                    None => go(menu, &p, out),
                }
            }
        }
        go(self, &[], &mut out);
        out
    }

    /// Every action the menu runs, in menu order.
    pub fn actions(&self) -> Vec<Action> {
        let mut out = Vec::new();
        fn go(nodes: &[Node], out: &mut Vec<Action>) {
            for n in nodes {
                match n.action {
                    Some(a) => out.push(a),
                    None => go(&n.children, out),
                }
            }
        }
        go(&self.top, &mut out);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{init, Locale};

    fn build(toml: &str) -> (Menu, Vec<String>) {
        init(Locale::En);
        let mut warnings = Vec::new();
        let table: toml::Table = toml.parse().unwrap();
        let keys = table
            .get("keys")
            .map(crate::config::keys::KeySettings::from_value)
            .unwrap_or_default();
        (
            super::build(keys.tables.get(KeyTable::Leader.name()), &mut warnings),
            warnings,
        )
    }

    fn ev(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)
    }

    #[test]
    fn the_default_menu_is_space_then_one_or_two_keys() {
        let m = Menu::default();
        assert_eq!(m.leader, ' ');
        assert_eq!(m.leader_label(), "<Space>");
        assert_eq!(m.sequence(&[]), "<Space>");
        // `Space e` toggles the Files panel; `Space c` opens the group.
        assert_eq!(m.step(&[], &ev('e')), Step::Action(Action::ToggleFiles));
        let c = m.position(&[], 'c').unwrap();
        assert_eq!(m.step(&[], &ev('c')), Step::Group(c));
        assert_eq!(m.sequence(&[c]), "<Space>c");
        assert_eq!(
            m.step(&[c], &ev('c')),
            Step::Action(Action::ChooseConnection)
        );
        assert_eq!(
            m.step(&[c], &ev('a')),
            Step::Action(Action::DbNewConnection)
        );
        // A miss, and a chord never matches.
        assert_eq!(m.step(&[], &ev('z')), Step::Miss);
        let ctrl = KeyEvent::new(KeyCode::Char('e'), KeyModifiers::CONTROL);
        assert_eq!(m.step(&[], &ctrl), Step::Miss);
        // `?` and `/` are keys like any other.
        assert_eq!(m.step(&[], &ev('?')), Step::Action(Action::Help));
        let g = m.position(&[], 'g').unwrap();
        assert_eq!(m.step(&[g], &ev('/')), Step::Action(Action::ResultSearch));
    }

    #[test]
    fn names_are_unique_and_keys_distinct_per_level() {
        let m = Menu::default();
        let mut specs = Vec::new();
        flatten(MENU, &[], &mut specs);
        for (i, (path, s)) in specs.iter().enumerate() {
            assert!(
                !specs[i + 1..].iter().any(|(_, o)| o.name == s.name),
                "{} twice",
                s.name
            );
            assert_eq!(
                m.path_of(s.name).as_deref(),
                Some(path.as_slice()),
                "{}",
                s.name
            );
            let level = m.level(&path[..path.len() - 1]);
            let same = level.iter().filter(|n| n.key == s.key).count();
            assert_eq!(same, 1, "{:?}: {} twice", &path[..path.len() - 1], s.key);
        }
        // Every action runs once at most, and the five panels are there.
        let actions = m.actions();
        for (i, a) in actions.iter().enumerate() {
            assert!(!actions[i + 1..].contains(a), "{a:?} twice");
        }
        for a in [
            Action::ToggleFiles,
            Action::ToggleDatabases,
            Action::ToggleResult,
            Action::ToggleOutput,
            Action::ToggleAi,
            Action::ChooseConnection,
            Action::ExportResult,
            Action::Help,
        ] {
            assert!(actions.contains(&a), "{a:?}");
        }
    }

    #[test]
    fn help_lists_every_command_with_its_sequence() {
        let m = Menu::default();
        let help = m.help();
        assert!(help.contains(&("<Space>e".to_string(), Msg::KeyToggleFiles)));
        assert!(help.contains(&("<Space>cc".to_string(), Msg::KeyConnection)));
        assert!(help.contains(&("<Space>ge".to_string(), Msg::KeyExport)));
        assert!(help.contains(&("<Space>?".to_string(), Msg::KeyHelp)));
        // As many rows as commands that run something.
        assert_eq!(help.len(), m.actions().len());
    }

    #[test]
    fn user_keys_remap_and_conflicts_drop_the_later_one() {
        let (m, w) = build("[keys.leader]\nleader = \",\"\nconnect = \"x\"\n");
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(m.leader, ',');
        assert_eq!(m.sequence(&[]), ",");
        let c = m.position(&[], 'c').unwrap();
        assert_eq!(
            m.step(&[c], &ev('x')),
            Step::Action(Action::ChooseConnection)
        );
        assert_eq!(m.step(&[c], &ev('c')), Step::Miss);

        // Two user keys on one level: the later command in the menu goes
        // (`help`, after `files`) and keeps its default.
        let (m, w) = build("[keys.leader]\nfiles = \"z\"\nhelp = \"z\"\n");
        assert_eq!(m.step(&[], &ev('z')), Step::Action(Action::ToggleFiles));
        assert_eq!(m.step(&[], &ev('?')), Step::Action(Action::Help));
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].contains("keys.leader.help"), "{w:?}");

        // Against a default: the user's key goes.
        let (m, w) = build("[keys.leader]\nhelp = \"e\"\n");
        assert_eq!(m.step(&[], &ev('?')), Step::Action(Action::Help));
        assert_eq!(m.step(&[], &ev('e')), Step::Action(Action::ToggleFiles));
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].contains("keys.leader.help"), "{w:?}");
    }

    #[test]
    fn bad_entries_warn_and_keep_the_defaults() {
        let (m, w) = build("[keys.leader]\nleader = \"Ctrl+A\"\nfoo = \"x\"\nrun = \"Alt+r\"\n");
        assert_eq!(m, Menu::default());
        assert_eq!(w.len(), 3, "{w:?}");
        assert!(w.iter().any(|x| x.contains("foo")), "{w:?}");
        assert!(w.iter().any(|x| x.contains("Ctrl+A")), "{w:?}");
        // Two keys for one command.
        let (m, w) = build("[keys.leader]\nrun = [\"a\", \"b\"]\n");
        assert_eq!(m, Menu::default());
        assert_eq!(w.len(), 1, "{w:?}");
    }

    #[test]
    fn a_space_as_a_key_shows_as_space() {
        let (m, w) = build("[keys.leader]\nhelp = \"Space\"\n");
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(m.step(&[], &ev(' ')), Step::Action(Action::Help));
        assert!(
            m.help().iter().any(|(k, _)| k == "<Space><Space>"),
            "{:?}",
            m.help()
        );
    }
}
