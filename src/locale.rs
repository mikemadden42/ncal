//! Safe wrappers around the C library's locale, time and wide-character
//! functions, so that names come out just as in other system utilities.
//!
//! Text is kept as bytes, as the locale's encoding need not be UTF-8.

use std::ffi::{CStr, CString, c_char, c_int};
use std::mem::MaybeUninit;
use std::ptr;

use libc::{size_t, tm, wchar_t};

use crate::calendar::Date;
use unicode_width::UnicodeWidthStr;

#[cfg(target_vendor = "apple")]
#[allow(non_camel_case_types)]
type wint_t = i32;
#[cfg(not(target_vendor = "apple"))]
#[allow(non_camel_case_types)]
type wint_t = std::ffi::c_uint;

// Not (portably) exposed by the libc crate.
unsafe extern "C" {
    fn mbstowcs(dest: *mut wchar_t, src: *const c_char, n: size_t) -> size_t;
    fn towupper(c: wint_t) -> wint_t;
    fn wcswidth(s: *const wchar_t, n: size_t) -> c_int;
}

/// Encoded text, along with the number of terminal columns it takes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Text {
    pub bytes: Vec<u8>,
    pub width: usize,
}

impl From<String> for Text {
    /// For ASCII strings only.
    fn from(s: String) -> Self {
        debug_assert!(s.is_ascii());
        Text {
            width: s.len(),
            bytes: s.into_bytes(),
        }
    }
}

/// Adopt the locale of the environment. On failure returns the reason, and the
/// "C" locale stays in effect.
pub fn init() -> Result<(), String> {
    // SAFETY: called with a valid string, before any other locale use.
    if unsafe { libc::setlocale(libc::LC_ALL, c"".as_ptr()) }.is_null() {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
        // SAFETY: strerror returns a valid string for any number.
        let reason = unsafe { CStr::from_ptr(libc::strerror(errno)) };
        return Err(reason.to_string_lossy().into_owned());
    }
    Ok(())
}

/// Name of the locale used for dates.
pub fn time_locale() -> String {
    // SAFETY: a null locale only queries; the result is null or a string that
    // is valid until the next setlocale.
    unsafe {
        let name = libc::setlocale(libc::LC_TIME, ptr::null());
        if name.is_null() {
            return "C".to_owned();
        }
        CStr::from_ptr(name).to_string_lossy().into_owned()
    }
}

/// Full name of a month (1 to 12), capitalized. This is the form used without
/// a day, which differs from the one in dates in some languages.
pub fn month_name(m: i32) -> Text {
    let mut tm = zeroed_tm();
    tm.tm_mon = m - 1;
    let name = strftime(c"%OB", &tm);
    let Some(mut wide) = to_wide(&name) else {
        return Text {
            width: name.len(),
            bytes: name,
        };
    };
    if let Some(first) = wide.first_mut() {
        // SAFETY: the character came from mbstowcs in the current locale.
        *first = unsafe { towupper(*first as wint_t) } as wchar_t;
    }
    let bytes = to_multibyte(&wide).unwrap_or(name);
    Text {
        width: std::str::from_utf8(&bytes)
            .map(UnicodeWidthStr::width)
            .unwrap_or_else(|_| display_width(&wide).unwrap_or(bytes.len())),
        bytes,
    }
}

/// Keep the usual two-column abbreviations when they distinguish all seven days.
pub fn weekday_names() -> [Text; 7] {
    let abbreviated = weekday_labels(c"%a", true);
    let mut labels = if distinct(&abbreviated) {
        abbreviated
    } else {
        let longer = weekday_labels(c"%a", false);
        if distinct(&longer) {
            longer
        } else {
            weekday_labels(c"%A", false)
        }
    };
    let width = labels.iter().map(|label| label.width).max().unwrap().max(2);
    for label in &mut labels {
        label
            .bytes
            .splice(..0, std::iter::repeat_n(b' ', width - label.width));
        label.width = width;
    }
    labels
}

fn distinct(labels: &[Text; 7]) -> bool {
    labels
        .iter()
        .enumerate()
        .all(|(i, label)| !labels[..i].contains(label))
}

fn weekday_labels(format: &CStr, shorten: bool) -> [Text; 7] {
    std::array::from_fn(|i| {
        let mut tm = zeroed_tm();
        tm.tm_wday = (i as c_int + 1) % 7;
        let name = strftime(format, &tm);
        // LC_CTYPE can treat each byte of an LC_TIME UTF-8 name as a character.
        if let Ok(mut label) = std::str::from_utf8(&name) {
            if shorten {
                for (at, ch) in label.char_indices() {
                    if label[..at + ch.len_utf8()].width() > 2 {
                        label = &label[..at];
                        break;
                    }
                }
            }
            return Text {
                bytes: label.as_bytes().to_vec(),
                width: label.width(),
            };
        }
        if let Some(wide) = to_wide(&name) {
            let mut prefix = wide.as_slice();
            while shorten && display_width(prefix).is_some_and(|w| w > 2) {
                prefix = &prefix[..prefix.len() - 1];
            }
            if let Some(bytes) = to_multibyte(prefix) {
                return Text {
                    width: display_width(prefix).unwrap_or(bytes.len()),
                    bytes,
                };
            }
        }
        Text {
            width: name.len(),
            bytes: name,
        }
    })
}

/// Format a date in the locale's order of day and month.
pub fn long_date(date: Date) -> Vec<u8> {
    let mut tm = zeroed_tm();
    tm.tm_year = date.y - 1900;
    tm.tm_mon = date.m - 1;
    tm.tm_mday = date.d;
    let format = if day_first() {
        c"%e %B %Y"
    } else {
        c"%B %e %Y"
    };
    strftime(format, &tm)
}

#[cfg(any(
    target_vendor = "apple",
    target_os = "freebsd",
    target_os = "dragonfly"
))]
fn day_first() -> bool {
    // SAFETY: nl_langinfo returns a valid, possibly empty string.
    unsafe { *libc::nl_langinfo(libc::D_MD_ORDER) == b'd' as c_char }
}

/// D_MD_ORDER is a BSD extension.
#[cfg(not(any(
    target_vendor = "apple",
    target_os = "freebsd",
    target_os = "dragonfly"
)))]
fn day_first() -> bool {
    // D_FMT describes the locale's numeric date, including year-first formats.
    // SAFETY: copy the comparison result while the locale is stable.
    let format = unsafe { CStr::from_ptr(libc::nl_langinfo(libc::D_FMT)) };
    for directive in format.to_bytes().split(|&byte| byte == b'%').skip(1) {
        let code = directive.strip_prefix(b"O").unwrap_or(directive).first();
        match code {
            Some(b'd' | b'e') => return true,
            Some(b'm' | b'b' | b'B' | b'h' | b'D' | b'F') => return false,
            _ => {}
        }
    }
    false
}

/// Parse a full or abbreviated month name into 1 to 12.
pub fn parse_month_name(s: &[u8]) -> Option<i32> {
    if s.is_empty() {
        return None;
    }
    for m in 1..=12 {
        let mut tm = zeroed_tm();
        tm.tm_mon = m - 1;
        if month_name(m).bytes == s || strftime(c"%OB", &tm) == s {
            return Some(m);
        }
    }
    let s = CString::new(s).ok()?;
    [c"%B", c"%b"].iter().find_map(|format| {
        let mut tm = zeroed_tm();
        // SAFETY: both strings are NUL-terminated and tm is initialized.
        let end = unsafe { libc::strptime(s.as_ptr(), format.as_ptr(), &mut tm) };
        // SAFETY: success points into the NUL-terminated input, possibly at its end.
        (!end.is_null() && unsafe { *end == 0 }).then_some(tm.tm_mon + 1)
    })
}

/// The current local date.
pub fn today() -> Date {
    let mut tm = zeroed_tm();
    // SAFETY: both functions get valid pointers. Should localtime_r fail, tm
    // stays zeroed.
    unsafe {
        let now = libc::time(ptr::null_mut());
        libc::localtime_r(&now, &mut tm);
    }
    Date::new(tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday)
}

fn zeroed_tm() -> tm {
    // SAFETY: tm consists of integers and a nullable pointer.
    unsafe { MaybeUninit::zeroed().assume_init() }
}

fn strftime(format: &CStr, tm: &tm) -> Vec<u8> {
    let mut buf = vec![0u8; 256];
    // SAFETY: at most buf.len() bytes are written.
    let len = unsafe { libc::strftime(buf.as_mut_ptr().cast(), buf.len(), format.as_ptr(), tm) };
    buf.truncate(len);
    buf
}

fn to_wide(s: &[u8]) -> Option<Vec<wchar_t>> {
    let s = CString::new(s).ok()?;
    // There are never more characters than bytes.
    let mut wide = vec![0; s.as_bytes().len() + 1];
    // SAFETY: at most wide.len() characters are written.
    let len = unsafe { mbstowcs(wide.as_mut_ptr(), s.as_ptr(), wide.len()) };
    if len == size_t::MAX {
        return None;
    }
    wide.truncate(len);
    Some(wide)
}

fn to_multibyte(wide: &[wchar_t]) -> Option<Vec<u8>> {
    /// Upper bound of MB_CUR_MAX on all supported systems.
    const MAX_BYTES: usize = 16;
    let mut terminated = wide.to_vec();
    terminated.push(0);
    let mut buf = vec![0u8; terminated.len() * MAX_BYTES];
    // SAFETY: the source is terminated, and at most buf.len() bytes are written.
    let len = unsafe { libc::wcstombs(buf.as_mut_ptr().cast(), terminated.as_ptr(), buf.len()) };
    if len == size_t::MAX {
        return None;
    }
    buf.truncate(len);
    Some(buf)
}

/// Number of columns, or `None` if there are unprintable characters.
fn display_width(wide: &[wchar_t]) -> Option<usize> {
    // SAFETY: at most wide.len() characters are read.
    let width = unsafe { wcswidth(wide.as_ptr(), wide.len()) };
    usize::try_from(width).ok()
}
