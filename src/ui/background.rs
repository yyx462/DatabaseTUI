//! Whether the terminal's background is light or dark, which
//! `[theme] name = "auto"` picks the palette from. `COLORFGBG` says it in
//! the terminals that set it; every other terminal is asked, once at
//! startup. The question (OSC 11) is written before the one about the
//! keyboard protocol, so its answer lands while that one is waited for,
//! and it is taken before the input thread reads. An answer arrives as
//! input, which crossterm parses into key events: `Alt+]`, its text, then
//! `Alt+\` or `Ctrl+g`. [`Pending::answer`] collects them from there and
//! hands back every other event, so no key is lost.

use std::io::Write as _;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

/// What the terminal's background is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Background {
    /// The terminal did not say: the dark palette, as before.
    #[default]
    Unknown,
    /// A light background: the light palette.
    Light,
    /// A dark background: the dark palette.
    Dark,
}

impl Background {
    /// The background of the color `rgb`: light from a relative luminance
    /// (as WCAG defines it) of a fifth up.
    pub fn of(rgb: [u8; 3]) -> Background {
        let lin = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        let l = 0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2]);
        if l >= 0.2 {
            Background::Light
        } else {
            Background::Dark
        }
    }
}

/// The background `COLORFGBG` names (`"15;0"`: white text on black): its
/// last field is the background among the first 16 colors; `Unknown`
/// without the variable or with a value of another kind.
pub fn from_colorfgbg(value: Option<&str>) -> Background {
    let Some(bg) = value
        .and_then(|v| v.rsplit(';').next())
        .and_then(|last| last.trim().parse::<u8>().ok())
    else {
        return Background::Unknown;
    };
    if bg > 15 {
        Background::Unknown
    } else if matches!(bg, 7 | 15) {
        Background::Light
    } else {
        Background::Dark
    }
}

/// The question written to the terminal (OSC 11), ended with BEL.
const QUERY: &[u8] = b"\x1b]11;?\x07";

/// How long the answer may take once the question about the keyboard
/// protocol is over (it has had that whole wait already).
pub const WAIT: Duration = Duration::from_millis(100);

/// The most characters an answer holds.
const ANSWER_MAX: usize = 64;

/// A question on its way: what was read of the answer so far.
#[derive(Debug, Default)]
pub struct Pending {
    stage: Stage,
}

#[derive(Debug, Default)]
enum Stage {
    #[default]
    Idle,
    Text {
        text: Vec<char>,
        seen: Vec<Event>,
    },
}

/// What an event did to a pending question.
#[derive(Debug, PartialEq, Eq)]
enum Step {
    /// It is part of the answer so far.
    Waiting,
    /// It ended the answer: the background it names.
    Done(Background),
    /// Not an answer: the events to hand back, these included.
    Other(Vec<Event>),
}

/// What a key is to an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Start,
    Char(char),
    End,
    No,
}

fn part(k: &KeyEvent) -> Part {
    match (k.code, k.modifiers) {
        (KeyCode::Char(']'), KeyModifiers::ALT) => Part::Start,
        (KeyCode::Char(c), m) if m.is_empty() => Part::Char(c),
        (KeyCode::Char('\\'), KeyModifiers::ALT) => Part::End,
        (KeyCode::Char('g'), m) if m == KeyModifiers::CONTROL => Part::End,
        _ => Part::No,
    }
}

/// The background the answer `text` names (`11;` and the color); `None`
/// when it is no answer to the question.
fn answer(text: &[char]) -> Option<Background> {
    let text: String = text.iter().collect();
    let spec = text.strip_prefix("11;")?;
    Some(color(spec).map_or(Background::Unknown, Background::of))
}

/// The color of an OSC answer: `rgb:rrrr/gggg/bbbb` (1 to 4 hex digits
/// each), `rgba:` with a fourth, `#rrggbb` or `#rrrrggggbbbb`.
fn color(spec: &str) -> Option<[u8; 3]> {
    fn part(s: &str) -> Option<u8> {
        if !(1..=4).contains(&s.len()) || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let v = u16::from_str_radix(s, 16).ok()?;
        Some(match s.len() {
            1 => v as u8 * 17,
            2 => v as u8,
            3 => (v >> 4) as u8,
            _ => (v >> 8) as u8,
        })
    }
    if let Some(rgb) = spec
        .strip_prefix("rgb:")
        .or_else(|| spec.strip_prefix("rgba:"))
    {
        let f: Vec<&str> = rgb.split('/').collect();
        if !(3..=4).contains(&f.len()) {
            return None;
        }
        return Some([part(f[0])?, part(f[1])?, part(f[2])?]);
    }
    let hex = spec.strip_prefix('#')?;
    let parts_of = |n: usize| (hex.len() % n == 0).then_some(hex.len() / n);
    let width = (1..=4)
        .find(|d| parts_of(3 * d) == Some(1))
        .or_else(|| (1..=4).find(|d| parts_of(4 * d) == Some(1)))?;
    Some([
        part(&hex[..width])?,
        part(&hex[width..2 * width])?,
        part(&hex[2 * width..3 * width])?,
    ])
}

impl Pending {
    /// Writes the question to the terminal: `None` when it cannot answer
    /// (not a terminal, or a write that failed).
    pub fn ask() -> Option<Pending> {
        let mut out = std::io::stdout();
        out.write_all(QUERY).and_then(|()| out.flush()).ok()?;
        Some(Pending::default())
    }

    /// Waits up to `wait` for the answer and names the background; every
    /// other event read meanwhile goes to `forward`, as does the start of
    /// an answer that never ended. `Unknown` when the terminal did not
    /// answer.
    pub fn answer(mut self, wait: Duration, mut forward: impl FnMut(Event)) -> Background {
        let deadline = Instant::now() + wait;
        while let Some(left) = deadline.checked_duration_since(Instant::now()) {
            if !event::poll(left).unwrap_or(false) {
                break;
            }
            let Ok(ev) = event::read() else {
                break;
            };
            match self.feed(&ev) {
                Step::Waiting => {}
                Step::Done(bg) => return bg,
                Step::Other(events) => events.into_iter().for_each(&mut forward),
            }
        }
        match std::mem::take(&mut self.stage) {
            Stage::Text { seen, .. } => seen.into_iter().for_each(forward),
            Stage::Idle => {}
        }
        Background::Unknown
    }

    fn feed(&mut self, ev: &Event) -> Step {
        let Event::Key(k) = ev else {
            return self.not_answer(Some(ev));
        };
        let part = if k.kind == KeyEventKind::Press {
            part(k)
        } else {
            Part::No
        };
        match (&mut self.stage, part) {
            (Stage::Idle, Part::Start) => {
                self.stage = Stage::Text {
                    text: Vec::new(),
                    seen: vec![ev.clone()],
                };
                Step::Waiting
            }
            (Stage::Idle, _) => Step::Other(vec![ev.clone()]),
            (Stage::Text { text, seen }, Part::Char(c)) if text.len() < ANSWER_MAX => {
                text.push(c);
                seen.push(ev.clone());
                Step::Waiting
            }
            (Stage::Text { text, .. }, Part::End) => match answer(text) {
                Some(bg) => Step::Done(bg),
                None => self.not_answer(Some(ev)),
            },
            _ => self.not_answer(Some(ev)),
        }
    }

    /// Hands back what was taken for an answer that is none, with `ev`.
    fn not_answer(&mut self, ev: Option<&Event>) -> Step {
        let mut events = match std::mem::take(&mut self.stage) {
            Stage::Text { seen, .. } => seen,
            Stage::Idle => Vec::new(),
        };
        events.extend(ev.cloned());
        Step::Other(events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode, modifiers: KeyModifiers) -> Event {
        Event::Key(KeyEvent::new(code, modifiers))
    }

    fn alt(c: char) -> Event {
        key(KeyCode::Char(c), KeyModifiers::ALT)
    }

    fn plain(c: char) -> Event {
        key(KeyCode::Char(c), KeyModifiers::NONE)
    }

    /// The events crossterm makes of an OSC answer: the start, one event
    /// per character, then `ESC \` as `Alt+\` or BEL as `Ctrl+g`.
    fn reply(text: &str, bel: bool) -> Vec<Event> {
        let mut v = vec![alt(']')];
        v.extend(text.chars().map(plain));
        v.push(if bel {
            key(KeyCode::Char('g'), KeyModifiers::CONTROL)
        } else {
            alt('\\')
        });
        v
    }

    #[test]
    fn light_and_dark_by_luminance() {
        assert_eq!(Background::of([0xff; 3]), Background::Light);
        assert_eq!(Background::of([0xef, 0xf1, 0xf5]), Background::Light);
        assert_eq!(Background::of([0xfd, 0xf6, 0xe3]), Background::Light);
        assert_eq!(Background::of([0xfb, 0xf1, 0xc7]), Background::Light);
        assert_eq!(Background::of([0x28, 0x2c, 0x34]), Background::Dark);
        assert_eq!(Background::of([0, 0, 0]), Background::Dark);
        assert_eq!(Background::of([0x00, 0x2b, 0x36]), Background::Dark);
        assert_eq!(Background::of([0x2e, 0x34, 0x40]), Background::Dark);
        assert_eq!(Background::of([0x3f, 0x3f, 0x3f]), Background::Dark);
        // Mid-grays go where the text has the better contrast.
        assert_eq!(Background::of([0x66, 0x66, 0x66]), Background::Dark);
        assert_eq!(Background::of([0x88, 0x88, 0x88]), Background::Light);
    }

    #[test]
    fn colorfgbg_names_the_last_field() {
        assert_eq!(
            from_colorfgbg(Some("15;0")),
            Background::Dark,
            "white text on black"
        );
        assert_eq!(
            from_colorfgbg(Some("0;15")),
            Background::Light,
            "black text on white"
        );
        assert_eq!(from_colorfgbg(Some("15;7")), Background::Light);
        assert_eq!(from_colorfgbg(Some("default;default;0")), Background::Dark);
        assert_eq!(from_colorfgbg(Some("0;default")), Background::Unknown);
        assert_eq!(from_colorfgbg(Some("15;250")), Background::Unknown);
        assert_eq!(from_colorfgbg(Some("x")), Background::Unknown);
        assert_eq!(from_colorfgbg(None), Background::Unknown);
    }

    #[test]
    fn answers_in_their_forms() {
        let sixteen = reply("11;rgb:ffff/ffff/ffff", false);
        let mut p = Pending::default();
        for ev in &sixteen[..sixteen.len() - 1] {
            assert!(matches!(p.feed(ev), Step::Waiting));
        }
        assert_eq!(
            p.feed(sixteen.last().unwrap()),
            Step::Done(Background::Light)
        );
        // Two-digit parts, BEL at the end, a dark color.
        let p = fed(reply("11;rgb:28/2c/34", true));
        assert_eq!(p, Step::Done(Background::Dark));
        assert_eq!(color("rgba:1e1e/2e2e/3e3e/ffff"), Some([0x1e, 0x2e, 0x3e]));
        assert_eq!(color("rgb:f/f/f"), Some([0xff; 3]));
        assert_eq!(color("rgb:fff/eee/ddd"), Some([0xff, 0xee, 0xdd]));
        assert_eq!(color("#24292f"), Some([0x24, 0x29, 0x2f]));
        assert_eq!(color("#1ff2ee3dd"), Some([0x1f, 0x2e, 0x3d]));
        assert_eq!(color("#1234"), Some([0x11, 0x22, 0x33]));
        assert_eq!(color("#12345"), None);
        assert_eq!(color("#123456"), Some([0x12, 0x34, 0x56]));
        assert_eq!(color("rgb:#ff/0/0"), None);
        assert_eq!(color("rgb:ff"), None);
        assert_eq!(color("rgb:zz/00/00"), None);
        assert_eq!(color("?"), None);
        assert_eq!(
            answer(&"10;rgb:ffff/ffff/ffff".chars().collect::<Vec<_>>()),
            None
        );
        assert_eq!(
            answer(&"11;?".chars().collect::<Vec<_>>()),
            Some(Background::Unknown)
        );
    }

    /// What the last of `events` did to a fresh question.
    fn fed(events: Vec<Event>) -> Step {
        let mut p = Pending::default();
        let (last, rest) = events.split_last().unwrap();
        for ev in rest {
            assert!(matches!(p.feed(ev), Step::Waiting), "{ev:?}");
        }
        p.feed(last)
    }

    #[test]
    fn other_keys_go_back_in_order() {
        let mut p = Pending::default();
        let a = plain('a');
        assert_eq!(p.feed(&a), Step::Other(vec![a.clone()]));
        // `Alt+]` then something that is no answer: both go back.
        assert!(matches!(p.feed(&alt(']')), Step::Waiting));
        let up = key(KeyCode::Up, KeyModifiers::NONE);
        assert_eq!(p.feed(&up), Step::Other(vec![alt(']'), up.clone()]));
        // A resize, and a key release, are no part of an answer.
        let mut p = Pending::default();
        assert!(matches!(p.feed(&alt(']')), Step::Waiting));
        let resize = Event::Resize(80, 24);
        assert_eq!(p.feed(&resize), Step::Other(vec![alt(']'), resize.clone()]));
        let mut release = KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE);
        release.kind = KeyEventKind::Release;
        let release = Event::Key(release);
        assert_eq!(p.feed(&release), Step::Other(vec![release]));
    }

    #[test]
    fn a_too_long_answer_is_no_answer() {
        let mut p = Pending::default();
        assert!(matches!(p.feed(&alt(']')), Step::Waiting));
        for c in "11;rgb:"
            .chars()
            .chain(std::iter::repeat_n('f', ANSWER_MAX))
        {
            let step = p.feed(&plain(c));
            if !matches!(step, Step::Waiting) {
                // The 65th character ends the attempt with everything read.
                assert!(matches!(step, Step::Other(events) if events.len() == ANSWER_MAX + 2));
                return;
            }
        }
        panic!("the answer was never cut off");
    }
}
