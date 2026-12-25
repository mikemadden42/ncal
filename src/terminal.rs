//! Highlighting, using the system's terminal database.

use std::ffi::{CStr, c_char, c_int};
use std::ptr;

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
        // The traditional buffer sizes; ncurses ignores the first one.
        let mut entry: [c_char; 1024] = [0; 1024];
        let mut strings: [c_char; 512] = [0; 512];
        let mut area = strings.as_mut_ptr();
        // SAFETY: the buffers outlive all uses, and tgetstr returns null or a
        // terminated string, which is copied right away.
        unsafe {
            if tgetent(entry.as_mut_ptr(), ptr::null()) != 1 {
                return Highlighter::Overstrike;
            }
            let mut capability = |id: &CStr| {
                let s = tgetstr(id.as_ptr(), &mut area);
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
