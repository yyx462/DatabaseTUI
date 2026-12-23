//! The palette follows the terminal's background while `[theme] name` names
//! none (`auto`, or no name).

mod common;

use common::app::TestApp;
use databasetui::config::settings::Settings;
use databasetui::ui::background::Background;
use databasetui::ui::theme::{ColorMode, Theme};

fn table(text: &str) -> Option<toml::Value> {
    Some(toml::Value::Table(text.parse().unwrap()))
}

/// The theme `[theme]` built from `text` resolves to in `mode`.
fn resolved(text: &str, mode: ColorMode) -> Theme {
    Theme::resolve(table(text).as_ref(), mode, Background::Unknown).0
}

fn settings(s: &mut Settings, mode: ColorMode, theme: Option<&str>) {
    s.color_mode = mode;
    s.theme = theme.and_then(table);
}

#[test]
fn the_theme_follows_the_terminal_until_a_name_holds() {
    for mode in [ColorMode::Indexed256, ColorMode::TrueColor] {
        let dark = resolved("name = \"dark\"", mode);
        let light = resolved("name = \"light\"", mode);
        // No `[theme]` at all.
        let mut t = TestApp::with_settings(|s| settings(s, mode, None));
        assert!(t.app.theme_follows_terminal());
        assert_eq!(*t.app.theme(), dark);
        t.app.set_background(Background::Light);
        assert_eq!(*t.app.theme(), light);
        t.app.set_background(Background::Dark);
        assert_eq!(*t.app.theme(), dark);
        // A terminal that did not answer changes nothing.
        t.app.set_background(Background::Unknown);
        assert_eq!(*t.app.theme(), dark);

        // `auto`, with an override that stays through the change.
        let overrides = "keyword = \"#123456\"";
        let mut t = TestApp::with_settings(|s| {
            settings(s, mode, Some(&format!("name = \"auto\"\n{overrides}")))
        });
        assert!(t.app.theme_follows_terminal());
        t.app.set_background(Background::Light);
        assert_eq!(
            *t.app.theme(),
            resolved(&format!("name = \"light\"\n{overrides}"), mode)
        );
        t.app.set_background(Background::Dark);
        assert_eq!(
            *t.app.theme(),
            resolved(&format!("name = \"dark\"\n{overrides}"), mode)
        );

        // Overrides alone do not name a palette: the terminal still decides.
        let mut t = TestApp::with_settings(|s| settings(s, mode, Some(overrides)));
        assert!(t.app.theme_follows_terminal());
        t.app.set_background(Background::Light);
        assert_eq!(
            *t.app.theme(),
            resolved(&format!("name = \"light\"\n{overrides}"), mode)
        );

        // A name holds, whatever the terminal says.
        for (name, want) in [("dark", dark), ("light", light)] {
            let mut t =
                TestApp::with_settings(|s| settings(s, mode, Some(&format!("name = \"{name}\""))));
            assert!(!t.app.theme_follows_terminal());
            t.app.set_background(Background::Light);
            assert_eq!(*t.app.theme(), want);
            t.app.set_background(Background::Dark);
            assert_eq!(*t.app.theme(), want);
        }
    }
}
