//! Highlighting, using the system's terminal database.

use std::ffi::{CStr, c_char, c_int};
use std::ptr;
use std::sync::Mutex;

#[link(name = "ncurses")]
unsafe extern "C" {
    fn tgetent(buffer: *mut c_char, name: *const c_char) -> c_int;
    fn tgetstr(id: *const c_char, area: *mut *mut c_char) -> *mut c_char;
}

/// How to make text stand out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Highlighter {
    /// Control sequences to turn highlighting on and off.
    Standout { on: Vec<u8>, off: Vec<u8> },
    /// Underline by overstriking, for terminals without highlighting.
    Overstrike,
}

impl Highlighter {
    /// The highlighter for the terminal named by `$TERM`.
    pub fn from_env() -> Self {
        // Keep the current terminal and its strings stable across both lookups.
        static TERMCAP: Mutex<()> = Mutex::new(());
        let _guard = TERMCAP.lock().unwrap_or_else(|e| e.into_inner());

        // SAFETY: ncurses ignores the entry buffer and reads TERM for a null
        // name. A null tgetstr area leaves storage with ncurses. Copy each
        // non-null, NUL-terminated result before the next ncurses call.
        unsafe {
            if tgetent(ptr::null_mut(), ptr::null()) != 1 {
                return Highlighter::Overstrike;
            }
            let capability = |id: &CStr| {
                let s = tgetstr(id.as_ptr(), ptr::null_mut());
                (!s.is_null()).then(|| CStr::from_ptr(s).to_bytes().to_vec())
            };
            match (capability(c"so"), capability(c"se")) {
                (Some(on), Some(off)) => Highlighter::Standout { on, off },
                _ => Highlighter::Overstrike,
            }
        }
    }

    /// Highlight ASCII text.
    pub fn apply(&self, text: &str) -> Vec<u8> {
        match self {
            Highlighter::Standout { on, off } => [on, text.as_bytes(), off].concat(),
            Highlighter::Overstrike => text.bytes().flat_map(|b| [b'_', b'\x08', b]).collect(),
        }
    }
}
