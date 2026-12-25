//! Command line handling.

use std::ffi::OsString;
use std::io::{self, Write};
use std::os::unix::ffi::OsStringExt;
use std::process::ExitCode;

use crate::calendar::{day_to_gregorian, day_to_julian};
use crate::reform::{self, COUNTRIES, Country, Reform};
use crate::render::{self, Style};
use crate::{easter, locale};

const USAGE: &str = "\
usage: cal [-jy] [[month] year]
       cal [-j] [-m month] [year]
       ncal [-Jjpwy] [-s country_code] [[month] year]
       ncal [-Jeo] [year]
";

/// EX_USAGE from sysexits.h.
const EX_USAGE: u8 = 64;

/// Entry point of both `cal` and `ncal`.
pub fn main() -> ExitCode {
    let mut args = std::env::args_os().map(OsString::into_vec);
    let argv0 = args.next().unwrap_or_else(|| b"ncal".to_vec());
    let args: Vec<Vec<u8>> = args.collect();
    let progname = argv0.rsplit(|&b| b == b'/').next().unwrap_or(&argv0);

    if let Err(reason) = locale::init() {
        complain(progname, format!("setlocale: {reason}").as_bytes());
    }

    match run(progname == b"cal", &args) {
        Ok(out) => {
            let mut stdout = io::stdout().lock();
            match stdout.write_all(&out).and_then(|()| stdout.flush()) {
                Err(e) if e.kind() != io::ErrorKind::BrokenPipe => {
                    complain(progname, format!("stdout: {e}").as_bytes());
                    ExitCode::FAILURE
                }
                _ => ExitCode::SUCCESS,
            }
        }
        Err(error) => {
            match error {
                Error::Usage => {}
                // getopt(3) shows the program's name as it was invoked.
                Error::Option(message) => complain(&argv0, &message),
                Error::Value(message) => {
                    complain(progname, &message);
                    return ExitCode::from(EX_USAGE);
                }
            }
            let _ = io::stderr().write_all(USAGE.as_bytes());
            ExitCode::from(EX_USAGE)
        }
    }
}

fn complain(name: &[u8], message: &[u8]) {
    let line = [name, b": ", message, b"\n"].concat();
    let _ = io::stderr().write_all(&line);
}

#[derive(Debug, PartialEq, Eq)]
enum Error {
    /// Wrong usage, without further explanation.
    Usage,
    /// Unknown option or missing option argument.
    Option(Vec<u8>),
    /// Bad value; the usage is not shown.
    Value(Vec<u8>),
}

/// Produce the output for the given arguments (excluding the program name).
fn run(is_cal: bool, args: &[Vec<u8>]) -> Result<Vec<u8>, Error> {
    let country = reform::by_locale(&locale::time_locale());
    let mut reform = if is_cal {
        Reform::BRITISH
    } else {
        country.reform()
    };
    let mut julian_calendar = false;
    let mut day_of_year = false;
    let mut whole_year = false;
    let mut weeks = false;
    let mut show_easter = false;
    let mut orthodox = false;
    let mut month_arg: Option<&[u8]> = None;

    let mut options = Options::new(args);
    while let Some((option, value)) = options.next(b"Jejm:ops:wy")? {
        match option {
            b'j' => day_of_year = true,
            b'm' => month_arg = Some(value),
            b'y' => whole_year = true,
            _ if is_cal => return Err(Error::Usage),
            b'J' => {
                reform = Reform::NEVER;
                julian_calendar = true;
            }
            b'e' => show_easter = true,
            b'o' => {
                show_easter = true;
                orthodox = true;
            }
            b'p' => return Ok(country_table(country)),
            b's' => {
                reform = reform::by_code(value)
                    .ok_or_else(|| Error::Value([value, b": invalid country code"].concat()))?
                    .reform();
            }
            b'w' => weeks = true,
            _ => unreachable!("option not in the option string"),
        }
    }

    let operands = options.operands();
    let (y, current_m) = match operands {
        [] => locale::current_month(),
        [year] => (parse_year(year)?, 0),
        [month, year] if !show_easter => {
            month_arg = Some(month);
            (parse_year(year)?, 0)
        }
        _ => return Err(Error::Usage),
    };
    let m = match month_arg {
        Some(arg) => parse_month(arg)?,
        None => current_m,
    };

    if show_easter {
        return Ok(easter_line(y, julian_calendar, orthodox));
    }

    let style = Style {
        reform,
        day_of_year,
    };
    // As in the original, a lone year shows the whole year even with -m.
    whole_year |= operands.len() == 1;
    Ok(match (is_cal, whole_year) {
        (true, true) => render::cal_year(y, style),
        (true, false) => render::cal_month(y, m, style),
        (false, true) => render::ncal_year(y, style, weeks),
        (false, false) => render::ncal_month(y, m, style, weeks),
    })
}

fn easter_line(y: i32, julian_calendar: bool, orthodox: bool) -> Vec<u8> {
    // Before 1583 there was only the orthodox easter.
    let date = if !orthodox && y >= 1583 {
        easter::western(y)
    } else if julian_calendar {
        day_to_julian(easter::orthodox(y))
    } else {
        day_to_gregorian(easter::orthodox(y))
    };
    let mut out = locale::long_date(date);
    out.push(b'\n');
    out
}

/// All countries in two columns, with the default marked by an asterisk.
fn country_table(default: &Country) -> Vec<u8> {
    let entry = |c: &Country| {
        let mark = if c == default { '*' } else { ' ' };
        let d = c.last_julian;
        format!(
            "{mark}{} {:<15}{:4}-{:02}-{:02}",
            c.code, c.name, d.y, d.m, d.d
        )
    };
    let (left, right) = COUNTRIES.split_at(COUNTRIES.len().div_ceil(2));
    let mut out = String::new();
    for (i, country) in left.iter().enumerate() {
        out += &entry(country);
        if let Some(other) = right.get(i) {
            out += "     ";
            out += &entry(other);
        }
        out.push('\n');
    }
    out.into_bytes()
}

fn parse_year(s: &[u8]) -> Result<i32, Error> {
    // Truncate like atoi(3).
    let y = parse_int(s).unwrap_or(0) as i32;
    if (1..=9999).contains(&y) {
        Ok(y)
    } else {
        Err(Error::Value(
            format!("year {y} not in range 1..9999").into_bytes(),
        ))
    }
}

fn parse_month(s: &[u8]) -> Result<i32, Error> {
    let m = match parse_int(s) {
        Some(m) => Some(m as i32),
        None => locale::parse_month_name(s),
    };
    m.filter(|m| (1..=12).contains(m))
        .ok_or_else(|| Error::Value([s, b" is neither a month number (1..12) nor a name"].concat()))
}

/// Parse a leading decimal number like strtol(3): skip white space, ignore
/// anything after the digits, and saturate. `None` if there are no digits.
fn parse_int(s: &[u8]) -> Option<i64> {
    let start = s.iter().position(|b| !matches!(b, b' ' | b'\t'..=b'\r'))?;
    let (negative, digits) = match &s[start..] {
        [b'-', rest @ ..] => (true, rest),
        [b'+', rest @ ..] => (false, rest),
        rest => (false, rest),
    };
    if !digits.first()?.is_ascii_digit() {
        return None;
    }
    let digits = digits.iter().take_while(|b| b.is_ascii_digit());
    Some(digits.fold(0i64, |n, b| {
        let digit = i64::from(b - b'0');
        let n = n.saturating_mul(10);
        if negative {
            n.saturating_sub(digit)
        } else {
            n.saturating_add(digit)
        }
    }))
}

/// A minimal getopt(3): options stop at the first operand or after `--`.
struct Options<'a> {
    args: &'a [Vec<u8>],
    /// The rest of the current group of options, e.g. `w` after the `j` of `-jw`.
    group: &'a [u8],
}

impl<'a> Options<'a> {
    fn new(args: &'a [Vec<u8>]) -> Self {
        Options { args, group: &[] }
    }

    /// The next option and its argument, which is empty for plain flags.
    /// In `spec`, options that take an argument are followed by a colon.
    fn next(&mut self, spec: &[u8]) -> Result<Option<(u8, &'a [u8])>, Error> {
        if self.group.is_empty() {
            match self.args.first().map(Vec::as_slice) {
                Some(b"--") => {
                    self.args = &self.args[1..];
                    return Ok(None);
                }
                Some([b'-', group @ ..]) if !group.is_empty() => {
                    self.args = &self.args[1..];
                    self.group = group;
                }
                _ => return Ok(None),
            }
        }

        let option = self.group[0];
        self.group = &self.group[1..];
        let at = spec.iter().position(|&b| b == option && b != b':');
        let Some(at) = at else {
            return Err(Error::Option(
                [b"illegal option -- ", &[option][..]].concat(),
            ));
        };
        if spec.get(at + 1) != Some(&b':') {
            return Ok(Some((option, &[])));
        }
        if !self.group.is_empty() {
            return Ok(Some((option, std::mem::take(&mut self.group))));
        }
        let Some((value, rest)) = self.args.split_first() else {
            return Err(Error::Option(
                [b"option requires an argument -- ", &[option][..]].concat(),
            ));
        };
        self.args = rest;
        Ok(Some((option, value)))
    }

    fn operands(&self) -> &'a [Vec<u8>] {
        self.args
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integers() {
        assert_eq!(parse_int(b" \t+12x"), Some(12));
        assert_eq!(parse_int(b"-3"), Some(-3));
        assert_eq!(parse_int(b"0x10"), Some(0));
        assert_eq!(parse_int(b"99999999999999999999"), Some(i64::MAX));
        assert_eq!(parse_int(b"-99999999999999999999"), Some(i64::MIN));
        assert_eq!(parse_int(b"-"), None);
        assert_eq!(parse_int(b""), None);
        assert_eq!(parse_int(b"may"), None);
    }

    #[test]
    fn options() {
        let args = ["-jm5", "-s", "DE", "--", "-w"].map(|s| s.as_bytes().to_vec());
        let mut options = Options::new(&args);
        let mut next = || options.next(b"jm:s:w").unwrap();
        assert_eq!(next(), Some((b'j', &b""[..])));
        assert_eq!(next(), Some((b'm', &b"5"[..])));
        assert_eq!(next(), Some((b's', &b"DE"[..])));
        assert_eq!(next(), None);
        assert_eq!(options.operands(), [b"-w".to_vec()]);
    }
}
