//! Console output: ordinary lines, plus one live line at the bottom that ordinary lines never run into.
//! And what the ball at the top of the screen is told, if the program was started with its interface.
use crate::config::Lang;
use crate::overlay::Bar;
use crate::trouble::Trouble;
use std::io::{IsTerminal, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, OnceLock};

static LIVE: Mutex<String> = Mutex::new(String::new());
static TERMINAL: LazyLock<bool> = LazyLock::new(|| std::io::stdout().is_terminal());

/// Console columns; Chinese characters and full-width punctuation take two.
fn columns(s: &str) -> usize {
    s.chars().map(|c| if (c as u32) < 0x1100 { 1 } else { 2 }).sum()
}

/// The end of a text that still fits into this many columns.
pub fn tail(s: &str, max: usize) -> String {
    let mut from = s.len();
    for (i, _) in s.char_indices().rev() {
        if columns(&s[i..]) > max {
            break;
        }
        from = i;
    }
    s[from..].into()
}

/// Old consoles have no escape codes, so the live line is wiped with spaces.
fn wipe(old: &str) -> String {
    if old.is_empty() { String::new() } else { format!("\r{}\r", " ".repeat(columns(old))) }
}

pub fn line(s: &str) {
    let live = LIVE.lock().unwrap();
    let mut out = std::io::stdout().lock();
    let _ = write!(out, "{}{s}\n{live}", wipe(&live));
    let _ = out.flush();
}

/// Replaces the live line; an empty text removes it. Does nothing when the output goes to a file.
pub fn live(s: String) {
    let mut live = LIVE.lock().unwrap();
    if !*TERMINAL || *live == s {
        return;
    }
    let mut out = std::io::stdout().lock();
    let _ = write!(out, "{}{s}", wipe(&live));
    let _ = out.flush();
    *live = s;
}

/// What there is to know about the work besides the bar. All of it is seen from the agent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Face {
    pub bar: Option<Bar>,
    /// A session is there; and it has got so far that something can be said or typed.
    pub open: bool,
    pub up: bool,
    /// It listens all the time, not only while the key is held.
    pub live: bool,
    /// The user is talking.
    pub hears: bool,
    /// At this moment the microphone is open and what it hears is listened to.
    pub mic: bool,
    /// There is nobody who could write down what is said.
    pub typed_only: bool,
    /// The user has taken mouse and keyboard, and the work rests.
    pub paused: bool,
    /// What the user has to confirm.
    pub question: Option<String>,
    /// What the model is thinking right now, streamed as it is written; empty unless `[model] show_thinking` is on.
    pub thinking: String,
    /// The connection is gone, and it waits before it tries again.
    pub lost: bool,
    /// The task has a name, which stands in the bar.
    pub named: bool,
    /// The display in use: x, y, width, height; and its scaling.
    pub place: Option<([i32; 4], f32)>,
}

pub enum Front {
    Face(Face),
    /// Something the user wanted is done.
    Done,
    /// A few words for the user. They go away by themselves.
    Note(String),
    /// Something is wrong that the user can do something about; None: not any more.
    Trouble(Option<Trouble>),
}

static ENGLISH: AtomicBool = AtomicBool::new(false);

/// The language of everything the interface says from now on.
pub fn speak(lang: Lang) {
    ENGLISH.store(lang == Lang::En, Ordering::Relaxed);
}

/// The one of the two that the user reads.
pub fn t<T>(zh: T, en: T) -> T {
    if ENGLISH.load(Ordering::Relaxed) { en } else { zh }
}

type Told = Box<dyn Fn(Front) + Send + Sync>;

static FRONT: OnceLock<Told> = OnceLock::new();

/// From now on there is an interface that wants to know.
pub fn set_front(f: impl Fn(Front) + Send + Sync + 'static) {
    let _ = FRONT.set(Box::new(f));
}

pub fn has_front() -> bool {
    FRONT.get().is_some()
}

/// Nothing happens without an interface.
pub fn front(f: Front) {
    if let Some(tell) = FRONT.get() {
        tell(f);
    }
}

pub fn note(text: &str) {
    front(Front::Note(text.into()));
}

#[macro_export]
macro_rules! say {
    ($($t:tt)*) => { $crate::ui::line(&format!($($t)*)) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths() {
        assert_eq!(columns("ab 打开"), 7);
        assert_eq!(tail("打开记事本", 6), "记事本");
        assert_eq!(tail("ab", 6), "ab");
        assert_eq!(wipe("打a"), "\r   \r");
    }
}
