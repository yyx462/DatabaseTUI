//! End-to-end flows of the leader menu in the `App`: where `Space` is the
//! leader, the popup, the groups, and the `Ctrl+h/j/k/l` focus moves.

mod common;

use crossterm::event::{KeyCode, KeyModifiers};
use databasetui::app::layout::{BottomTab, Focus};
use databasetui::config::settings::Keymap;
use databasetui::editor::vim::Mode;
use databasetui::i18n::{tr, Msg};
use databasetui::ui::modal::Modal;

use common::app::TestApp;

const SPACE: KeyCode = KeyCode::Char(' ');
const CTRL: KeyModifiers = KeyModifiers::CONTROL;
const ALT: KeyModifiers = KeyModifiers::ALT;

/// The active tab's text.
fn text(t: &TestApp) -> String {
    t.app.tabs().active().buffer.text()
}

/// Whether the popup of the leader menu is on screen.
fn popup_shown(t: &mut TestApp) -> bool {
    let s = t.screen();
    s.contains("<Space>") && s.contains(&format!("+{}", tr(Msg::LeaderConnection)))
}

#[test]
fn space_shows_the_menu_and_a_key_runs_its_command() {
    let mut t = TestApp::vim();
    t.keys("ihello<Esc>");
    t.plain(SPACE);
    assert!(popup_shown(&mut t), "{}", t.screen());
    // The five panels, the groups marked `+`, the rest.
    let s = t.screen_sized(100, 30);
    for word in [
        tr(Msg::FilesTitle),
        tr(Msg::DbTreeTitle),
        tr(Msg::ResultTitleEmpty),
        tr(Msg::OutputTitle),
        tr(Msg::AiTitle),
        tr(Msg::LeaderQuery),
        tr(Msg::KeyCommandPalette),
    ] {
        assert!(s.contains(word), "{word:?} missing: {s}");
    }
    // Bottom right, right above the status bar (two columns of nine).
    let lines: Vec<&str> = s.lines().collect();
    assert!(lines[28].ends_with('╯'), "{:?}", &lines[17..]);
    assert!(
        lines[18].contains("╭ <Space>") && lines[18].ends_with('╮'),
        "{:?}",
        lines[18]
    );
    // Over the editor and the dock, not over the left column.
    assert!(
        lines[18].starts_with("│") && lines[18].contains("│╭"),
        "{:?}",
        lines[18]
    );
    // `d`: the Databases panel, shown and focused; the popup is gone.
    t.plain(KeyCode::Char('d'));
    assert_eq!(t.app.focus(), Focus::Databases);
    assert!(t.app.visibility().databases);
    assert!(!popup_shown(&mut t), "{}", t.screen());
    // Again: the panel had the focus, so it hides.
    t.plain(SPACE);
    assert!(popup_shown(&mut t));
    t.plain(KeyCode::Char('d'));
    assert!(!t.app.visibility().databases);
    assert_eq!(t.app.focus(), Focus::Editor);
    // `e`, `r`, `o`, `a`: the other panels.
    t.keys("<Space>e");
    assert_eq!(
        (t.app.focus(), t.app.visibility().files),
        (Focus::Files, true)
    );
    t.keys("<Space>r");
    assert_eq!(
        (t.app.focus(), t.app.visibility().bottom),
        (Focus::Bottom, Some(BottomTab::Result))
    );
    t.keys("<Space>o");
    assert_eq!(t.app.visibility().bottom, Some(BottomTab::Output));
    t.keys("<Space>a");
    assert_eq!(t.app.visibility().bottom, Some(BottomTab::Ai));
    // Nothing was typed into the editor.
    assert_eq!(text(&t), "hello");
}

#[test]
fn a_group_shows_its_commands_and_runs_them() {
    let mut t = TestApp::vim();
    t.keys("<Space>c");
    let s = t.screen_sized(100, 30);
    assert!(s.contains("<Space>c"), "{s}");
    assert!(s.contains(tr(Msg::LeaderConnection)), "{s}");
    assert!(s.contains(tr(Msg::KeyConnection)), "{s}");
    assert!(s.contains(tr(Msg::KeyNewConnection)), "{s}");
    assert!(!s.contains(tr(Msg::KeyCommandPalette)), "{s}");
    // `Space c c`: the connection picker for this tab.
    t.plain(KeyCode::Char('c'));
    assert!(matches!(
        t.app.modal(),
        Some(Modal::ConnectionPicker { .. })
    ));
    t.plain(KeyCode::Esc);
    assert!(t.app.modal().is_none());
    // `Space c a`: a new connection; `Space t n`: a new console tab.
    t.keys("<Space>ca");
    assert!(matches!(t.app.modal(), Some(Modal::ConnectionForm(_))));
    t.plain(KeyCode::Esc);
    let tabs = t.app.tabs().len();
    t.keys("<Space>tn");
    assert_eq!(t.app.tabs().len(), tabs + 1);
    // `Space ?`: the help, with the menu's own section.
    t.keys("<Space>?");
    assert!(matches!(t.app.modal(), Some(Modal::Help { .. })));
    let s = t.screen_sized(120, 200);
    assert!(s.contains(tr(Msg::HelpLeader)), "{s}");
    assert!(s.contains("<Space>c"), "{s}");
    t.plain(KeyCode::Esc);
    // `Space g e` with nothing to export says so, and nothing else happens.
    t.keys("<Space>ge");
    assert!(t.app.modal().is_none());
    assert_eq!(
        t.app.status_message().map(|(m, _)| m),
        Some(tr(Msg::NothingToExport))
    );
}

#[test]
fn esc_gives_the_sequence_up_and_an_unknown_key_is_swallowed() {
    let mut t = TestApp::vim();
    t.keys("ihello<Esc>");
    // An unknown plain key ends the sequence and does nothing (in normal
    // mode `z` would... do nothing either, but `x` would delete).
    t.keys("<Space>z");
    assert_eq!(text(&t), "hello");
    assert_eq!(t.app.leader_pending(), None);
    assert!(!popup_shown(&mut t));
    // `Esc` too.
    t.plain(SPACE);
    assert!(popup_shown(&mut t));
    t.plain(KeyCode::Esc);
    assert!(!popup_shown(&mut t));
    assert_eq!(text(&t), "hello");
    // Inside a group as well (`x` is the Transaction group's key).
    t.keys("<Space>x");
    assert_eq!(t.app.leader_pending().as_deref(), Some("<Space>x"));
    t.plain(KeyCode::Esc);
    assert_eq!(t.app.leader_pending(), None);
    assert!(!popup_shown(&mut t));
    assert!(!t.screen().contains("<Space>x"));
    // Any other key goes on as usual: `Ctrl+S` saves nothing here but is
    // not swallowed... `Ctrl+T` opens a console while the popup is up.
    let tabs = t.app.tabs().len();
    t.plain(SPACE);
    t.key(KeyCode::Char('t'), CTRL);
    assert_eq!(t.app.tabs().len(), tabs + 1);
    assert!(!popup_shown(&mut t));
}

#[test]
fn the_leader_works_in_every_panel_and_in_vim_normal_and_visual() {
    // Panels, with the standard keymap too.
    let mut t = TestApp::new();
    t.type_str("hello");
    t.plain(SPACE);
    // In the editor with the standard keymap `Space` is a space.
    assert_eq!(text(&t), "hello ");
    assert!(!popup_shown(&mut t));
    t.plain(KeyCode::F(1));
    assert_eq!(t.app.focus(), Focus::Files);
    t.keys("<Space>d");
    assert_eq!(t.app.focus(), Focus::Databases);
    t.keys("<Space>r");
    assert_eq!(t.app.focus(), Focus::Bottom);
    // The editor in insert mode (vim) types it.
    let mut t = TestApp::vim();
    t.keys("ia<CR>b<CR>c<CR>d<CR>e");
    assert_eq!(text(&t), "a\nb\nc\nd\ne");
    assert!(!popup_shown(&mut t));
    // A count before the leader does not carry past it.
    t.keys("<Esc>gg3<Space>d");
    assert_eq!(t.app.focus(), Focus::Databases);
    t.plain(KeyCode::F(2));
    assert_eq!(t.app.focus(), Focus::Editor);
    t.keys("j");
    assert_eq!(
        t.app.tabs().active().buffer.cursor().line,
        1,
        "one line down, not three"
    );
}

#[test]
fn the_query_group_runs_explains_and_formats() {
    let mut t = TestApp::vim();
    t.pick_connection();
    t.keys("iselect 1;");
    // Normal mode.
    t.keys("<Esc><Space>qr");
    t.pump_until("the statement ran", common::app::TIMEOUT, |a| {
        a.tabs().active().running.is_none() && a.tabs().active().results.len() == 1
    });
    assert_eq!(
        t.app
            .tabs()
            .active()
            .results
            .active()
            .map(|r| r.rs.row_count()),
        Some(1)
    );
    // Visual mode runs the selection again and stays visual.
    t.keys("ggV");
    assert_eq!(t.app.tabs().active().vim.mode(), Mode::VisualLine);
    let before = t.app.tabs().active().running;
    t.keys("<Space>qr");
    assert_ne!(t.app.tabs().active().running, before);
    t.pump_until("the selection ran", common::app::TIMEOUT, |a| {
        a.tabs().active().running.is_none() && !a.tabs().active().results.is_empty()
    });
    assert_eq!(t.app.tabs().active().vim.mode(), Mode::VisualLine);
    // `Space q f` formats the file.
    t.keys("<Esc><Space>qf");
    assert_eq!(text(&t), "SELECT 1;");
}

#[test]
fn ctrl_hjkl_move_the_focus() {
    let mut t = TestApp::vim();
    // From the editor: left is the Files panel, below the dock, back up.
    t.key(KeyCode::Char('h'), CTRL);
    assert_eq!(t.app.focus(), Focus::Files);
    t.key(KeyCode::Char('j'), CTRL);
    assert_eq!(t.app.focus(), Focus::Databases);
    t.key(KeyCode::Char('k'), CTRL);
    assert_eq!(t.app.focus(), Focus::Files);
    t.key(KeyCode::Char('l'), CTRL);
    assert_eq!(t.app.focus(), Focus::Editor);
    t.key(KeyCode::Char('j'), CTRL);
    assert_eq!(t.app.focus(), Focus::Bottom);
    t.key(KeyCode::Char('k'), CTRL);
    assert_eq!(t.app.focus(), Focus::Editor);
    // The letters typed with Ctrl never reach the editor.
    assert_eq!(text(&t), "");
    // In insert mode too (a chord, not a typing key).
    t.keys("i");
    t.key(KeyCode::Char('h'), CTRL);
    assert_eq!(t.app.focus(), Focus::Files);
    // The arrows with Alt still work.
    t.key(KeyCode::Right, ALT);
    assert_eq!(t.app.focus(), Focus::Editor);
}

#[test]
fn replace_is_alt_h_or_space_capital_r() {
    let mut t = TestApp::new();
    t.type_str("select a from t;");
    t.key(KeyCode::Char('h'), ALT);
    assert!(t
        .app
        .tabs()
        .active()
        .find
        .as_ref()
        .is_some_and(|f| f.replace_mode));
    t.plain(KeyCode::Esc);
    // In a panel the leader works with the standard keymap.
    t.plain(KeyCode::F(1));
    t.keys("<Space>R");
    assert_eq!(t.app.focus(), Focus::Editor);
    assert!(t
        .app
        .tabs()
        .active()
        .find
        .as_ref()
        .is_some_and(|f| f.replace_mode));
    t.plain(KeyCode::Esc);
    // `Space f` is the plain find bar.
    t.plain(KeyCode::F(1));
    t.keys("<Space>f");
    let find = t.app.tabs().active().find.as_ref().expect("bar open");
    assert!(!find.replace_mode);
}

#[test]
fn the_ai_tab_takes_the_leader_while_its_question_is_empty() {
    let mut t = TestApp::vim();
    // `Space m` with no connection: the AI tab opens and says why.
    t.keys("<Space>m");
    assert_eq!(
        (t.app.focus(), t.app.visibility().bottom),
        (Focus::Bottom, Some(BottomTab::Ai))
    );
    assert!(t.app.status_message().is_some());
    // With the question empty the leader works there: `Space a` toggles
    // the tab off, as `Alt+5` does.
    t.keys("<Space>a");
    assert_eq!(t.app.visibility().bottom, None);
    // Once there is text, `Space` is a space in the question.
    t.key(KeyCode::Char('5'), ALT);
    assert_eq!(t.app.visibility().bottom, Some(BottomTab::Ai));
    t.type_str("how many");
    t.plain(SPACE);
    t.plain(KeyCode::Char('a'));
    assert_eq!(t.app.visibility().bottom, Some(BottomTab::Ai));
    // `Ctrl+h` leaves the tab to the Databases panel, as from any panel.
    t.key(KeyCode::Char('h'), CTRL);
    assert_eq!(t.app.focus(), Focus::Databases);
    assert_eq!(t.app.keymap(), Keymap::Vim);
}

#[test]
fn a_click_ends_the_sequence() {
    let mut t = TestApp::vim();
    t.plain(SPACE);
    assert!(popup_shown(&mut t));
    // A click on the editor text.
    let (x, y) = t.find_on_screen("╭");
    let (x, y) = (x + 4, y + 1);
    t.click(x, y);
    assert!(!popup_shown(&mut t));
    // A scroll does too.
    t.plain(SPACE);
    assert!(popup_shown(&mut t));
    t.wheel(10, 5, true);
    assert!(!popup_shown(&mut t));
}

#[test]
fn the_leader_does_not_shadow_a_vim_motion_or_operator() {
    let mut t = TestApp::vim();
    t.keys("iabc<Esc>");
    // With an operator pending the space is the motion `l`: `d` + `Space`
    // deletes one character, as `dl`.
    t.keys("0d<Space>");
    assert_eq!(text(&t), "bc");
    t.keys("u");
    assert_eq!(text(&t), "abc");
    // After `g`, as in vim: the space cancels it (nothing moves).
    t.keys("$g<Space>");
    assert_eq!(text(&t), "abc");
    assert_eq!(t.app.tabs().active().vim.mode(), Mode::Normal);
    // On the command line it is a space.
    t.keys(":");
    t.keys("<Space>");
    assert!(t.app.tabs().active().vim.cmdline().is_some());
    t.keys("<Esc>");
    assert!(!popup_shown(&mut t));
}

#[test]
fn every_key_of_the_menu_is_configurable() {
    use databasetui::config::keys::KeySettings;
    let mut t = TestApp::with_settings(|s| {
        s.keymap = Keymap::Vim;
        let table: toml::Table = "[keys.leader]\nleader = \",\"\nfiles = \"b\"\nconnect = \"z\"\n"
            .parse()
            .unwrap();
        s.keys = KeySettings::from_value(&table["keys"]);
    });
    assert_eq!(t.app.status_message(), None);
    t.keys(",b");
    assert_eq!(t.app.focus(), Focus::Files);
    t.keys(",cz");
    assert!(matches!(
        t.app.modal(),
        Some(Modal::ConnectionPicker { .. })
    ));
    t.plain(KeyCode::Esc);
    // The help shows the configured leader and the Files key.
    t.plain(KeyCode::F(12));
    let s = t.screen_sized(120, 200);
    assert!(s.contains(",b") && s.contains(",c"), "{s}");
    assert!(!s.contains("<Space>e"), "{s}");
}
