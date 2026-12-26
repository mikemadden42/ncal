//! Command line handling.

use std::ffi::OsString;
use std::io::{self, IsTerminal, Write};
use std::os::unix::ffi::OsStringExt;
use std::process::ExitCode;

use crate::calendar::{Date, day_to_gregorian, day_to_julian};
use crate::reform::{self, COUNTRIES, Country, Reform};
use crate::render::{self, Layout, MonthIndex, Style};
use crate::terminal::Highlighter;
use crate::{easter, locale};

const USAGE: &str = "\
Usage: cal [general options] [-hjy] [[month] year]
       cal [general options] [-hj] [-m month] [year]
       ncal [general options] [-hJjpwy] [-s country_code] [[month] year]
       ncal [general options] [-hJeo] [year]
General options: [-NC3] [-A months] [-B months]
For debug the highlighting: [-H yyyy-mm-dd] [-d yyyy-mm]
";

/// The range of months that can be shown. Day numbers start in March of year
/// zero; the end is arbitrary.
const FIRST_MONTH: MonthIndex = MonthIndex::new(0, 3);
const LAST_MONTH: MonthIndex = MonthIndex::new(99999, 12);

/// EX_USAGE from sysexits.h.
const EX_USAGE: u8 = 64;

/// Entry point of both `cal` and `ncal`.
pub fn main() -> ExitCode {
    let mut args = std::env::args_os().map(OsString::into_vec);
    let argv0 = args.next().unwrap_or_else(|| b"ncal".to_vec());
    let args: Vec<Vec<u8>> = args.collect();
    let progname = argv0.rsplit(|&b| b == b'/').next().unwrap_or(&argv0);

    static LOCALE: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();
    if let Err(reason) = LOCALE.get_or_init(locale::init) {
        complain(progname, format!("setlocale: {reason}").as_bytes());
    }

    let layout = if progname.starts_with(b"cal") {
        Layout::Cal
    } else {
        Layout::Ncal
    };
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    let result =
        run(layout, &args, &mut stdout).and_then(|()| stdout.flush().map_err(Error::Output));

    match result {
        Ok(()) => return ExitCode::SUCCESS,
        Err(Error::Output(e)) if e.kind() == io::ErrorKind::BrokenPipe => {
            return ExitCode::SUCCESS;
        }
        Err(Error::Output(e)) => {
            complain(progname, format!("stdout: {e}").as_bytes());
            return ExitCode::FAILURE;
        }
        Err(Error::Value(message)) => {
            complain(progname, &message);
            return ExitCode::from(EX_USAGE);
        }
        // getopt(3) shows the program's name as it was invoked.
        Err(Error::Option(message)) => complain(&argv0, &message),
        Err(Error::Usage) => {}
    }
    let _ = io::stderr().write_all(USAGE.as_bytes());
    ExitCode::from(EX_USAGE)
}

fn complain(name: &[u8], message: &[u8]) {
    let line = [name, b": ", message, b"\n"].concat();
    let _ = io::stderr().write_all(&line);
}

#[derive(Debug)]
enum Error {
    /// Wrong usage, without further explanation.
    Usage,
    /// Unknown option or missing option argument.
    Option(Vec<u8>),
    /// Bad value or combination of options; the usage is not shown.
    Value(Vec<u8>),
    /// The output could not be written.
    Output(io::Error),
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Output(e)
    }
}

fn value_error<T>(message: &str) -> Result<T, Error> {
    Err(Error::Value(message.into()))
}

struct Flags<'a> {
    layout: Layout,
    reform: Reform,
    julian_calendar: bool,
    day_of_year: bool,
    whole_year: bool,
    weeks: bool,
    show_easter: bool,
    orthodox: bool,
    no_highlight: bool,
    three_months: bool,
    before: Option<i32>,
    after: Option<i32>,
    month_option: Option<&'a [u8]>,
    current_month: Option<(i32, i32)>,
    highlight_date: Option<Date>,
}

enum Request {
    Easter {
        year: i32,
        julian_calendar: bool,
        orthodox: bool,
    },
    Months {
        first: MonthIndex,
        last: MonthIndex,
        style: Style,
        highlight_date: Option<Date>,
        no_highlight: bool,
    },
}

fn run(layout: Layout, args: &[Vec<u8>], out: &mut impl Write) -> Result<(), Error> {
    let country = reform::by_locale(&locale::time_locale());
    let mut options = Options::new(args);
    let Some(flags) = parse_options(layout, country, &mut options)? else {
        return Ok(out.write_all(&country_table(country))?);
    };
    match resolve(flags, options.operands())? {
        Request::Easter {
            year,
            julian_calendar,
            orthodox,
        } => out.write_all(&easter_line(year, julian_calendar, orthodox))?,
        Request::Months {
            first,
            last,
            mut style,
            highlight_date,
            no_highlight,
        } => {
            if !no_highlight && io::stdout().is_terminal() {
                let date = highlight_date.unwrap_or_else(locale::today);
                style.highlight = Some((Reform::BRITISH.to_day(date), Highlighter::from_env()));
            }
            render::months(out, first, last, &style)?;
        }
    }
    Ok(())
}

/// -p terminates option processing immediately and requests the country table.
fn parse_options<'a>(
    layout: Layout,
    country: &Country,
    options: &mut Options<'a>,
) -> Result<Option<Flags<'a>>, Error> {
    let mut flags = Flags {
        layout,
        reform: country.reform(),
        julian_calendar: false,
        day_of_year: false,
        whole_year: false,
        weeks: false,
        show_easter: false,
        orthodox: false,
        no_highlight: false,
        three_months: false,
        before: None,
        after: None,
        month_option: None,
        current_month: None,
        highlight_date: None,
    };
    while let Some((option, value)) = options.next(b"3A:B:Cd:eH:hjJm:Nops:wy")? {
        match option {
            b'3' => flags.three_months = true,
            b'A' if flags.after.is_some() => return value_error("Double -A specified"),
            b'A' => flags.after = Some(parse_count(value, "-A")?),
            b'B' if flags.before.is_some() => return value_error("Double -B specified"),
            b'B' => flags.before = Some(parse_count(value, "-B")?),
            b'C' => flags.layout = Layout::Cal,
            b'N' => flags.layout = Layout::Ncal,
            b'd' => flags.current_month = Some(parse_current_month(value)?),
            b'H' => flags.highlight_date = Some(parse_date(value)?),
            b'h' => flags.no_highlight = true,
            b'j' => flags.day_of_year = true,
            b'm' if flags.month_option.is_some() => return value_error("Double -m specified"),
            b'm' => flags.month_option = Some(value),
            b'y' => flags.whole_year = true,
            // The others are for ncal only.
            _ if flags.layout == Layout::Cal => return Err(Error::Usage),
            b'J' => {
                flags.reform = Reform::NEVER;
                flags.julian_calendar = true;
            }
            b'e' => flags.show_easter = true,
            b'o' => {
                flags.show_easter = true;
                flags.orthodox = true;
            }
            b'p' => return Ok(None),
            b's' => {
                flags.reform = reform::by_code(value)
                    .ok_or_else(|| Error::Value([value, b": invalid country code"].concat()))?
                    .reform();
            }
            b'w' => flags.weeks = true,
            _ => unreachable!("option not in the option string"),
        }
    }

    Ok(Some(flags))
}

fn resolve(flags: Flags<'_>, operands: &[Vec<u8>]) -> Result<Request, Error> {
    let Flags {
        layout,
        reform,
        julian_calendar,
        day_of_year,
        whole_year,
        weeks,
        show_easter,
        orthodox,
        no_highlight,
        three_months,
        before,
        after,
        month_option,
        current_month,
        highlight_date,
    } = flags;
    // `m` is the month that a relative month is compared to.
    let (y, m, given_year, given_month) = match operands {
        [] => {
            let (y, m) = match current_month {
                Some(date) => date,
                None => {
                    let today = locale::today();
                    (today.y, today.m)
                }
            };
            (y, m, false, None)
        }
        [year] => (parse_year(year)?, 0, true, None),
        [month, year] if !show_easter => (parse_year(year)?, 0, true, Some(month.as_slice())),
        _ => return Err(Error::Usage),
    };
    let (y, m) = match given_month.or(month_option) {
        Some(arg) => parse_month(arg, y, m)?,
        None => (y, m),
    };

    let one_month = given_month.is_some() || month_option.is_some();
    if three_months && (after.is_some() || before.is_some()) {
        return value_error("-3 together with -A and -B is not supported.");
    }
    if three_months && whole_year {
        return value_error("-3 together with -y is not supported.");
    }
    if three_months && given_year && !one_month {
        return value_error("-3 together with a given year but no given month is not supported.");
    }
    if month_option.is_some() && given_month.is_some() {
        return value_error("-m together with a given month is not supported.");
    }
    if whole_year && month_option.is_some() {
        return value_error("-y together with -m is not supported.");
    }
    if whole_year && given_month.is_some() {
        return value_error("-y together a given month is not supported.");
    }
    if whole_year && (after.is_some() || before.is_some()) {
        return value_error("-y together a -A or -B is not supported.");
    }

    if show_easter {
        if !(1..=9999).contains(&y) {
            return value_error("Easter year not in range 1..9999");
        }
        return Ok(Request::Easter {
            year: y,
            julian_calendar,
            orthodox,
        });
    }

    let (m, default_before, default_after) = if whole_year || (given_year && !one_month) {
        (1, 0, 11)
    } else if three_months {
        (m, 1, 1)
    } else {
        (m, 0, 0)
    };
    let index = MonthIndex::new(y, m).0;
    let first = MonthIndex(index.saturating_sub(before.unwrap_or(default_before)));
    let last = MonthIndex(index.saturating_add(after.unwrap_or(default_after)));
    if first < FIRST_MONTH || last > LAST_MONTH {
        return value_error("months not in range 0-03..99999-12");
    }

    let style = Style {
        layout,
        reform: match layout {
            Layout::Cal => Reform::BRITISH,
            Layout::Ncal => reform,
        },
        day_of_year,
        weeks,
        highlight: None,
    };
    Ok(Request::Months {
        first,
        last,
        style,
        highlight_date,
        no_highlight,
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

/// The number of a `-A` or `-B` option.
fn parse_count(s: &[u8], option: &str) -> Result<i32, Error> {
    match parse_int(s) {
        Some((n, b"")) if (1..=i64::from(i32::MAX)).contains(&n) => Ok(n as i32),
        _ => value_error(&format!("Argument to {option} must be positive")),
    }
}

fn parse_year(s: &[u8]) -> Result<i32, Error> {
    match parse_int(s) {
        Some((y, b"")) if (1..=9999).contains(&y) => Ok(y as i32),
        _ => Err(Error::Value(
            [b"year `", s, b"' not in range 1..9999"].concat(),
        )),
    }
}

/// Parse a month's name or number into a year and month. After a number, `f`
/// or `p` stand for the following or preceding such month, relative to `m`.
fn parse_month(s: &[u8], y: i32, m: i32) -> Result<(i32, i32), Error> {
    let parsed = match parse_int(s) {
        Some((n, suffix)) if (1..=12).contains(&n) => {
            let n = n as i32;
            // With an explicit year, move to the adjacent year in either syntax.
            let reference = if m == 0 { n } else { m };
            match suffix {
                b"" => Some((y, n)),
                [b'f' | b'F'] => Some((y + i32::from(n <= reference), n)),
                [b'p' | b'P'] => Some((y - i32::from(n >= reference), n)),
                _ => None,
            }
        }
        _ => None,
    };
    parsed
        .or_else(|| locale::parse_month_name(s).map(|n| (y, n)))
        .ok_or_else(|| Error::Value([s, b" is neither a month number (1..12) nor a name"].concat()))
}

fn field(s: &[u8]) -> Option<i32> {
    if s.is_empty() || !s.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some(
        s.iter()
            .fold(0, |n, digit| n * 10 + i32::from(digit - b'0')),
    )
}

fn year_month(s: &[u8]) -> Option<(i32, i32)> {
    if !matches!(s.len(), 6 | 7) || s[4] != b'-' {
        return None;
    }
    let year = field(&s[..4])?;
    let month = field(&s[5..])?;
    (year > 0 && (1..=12).contains(&month)).then_some((year, month))
}

fn parse_current_month(s: &[u8]) -> Result<(i32, i32), Error> {
    year_month(s).ok_or_else(|| Error::Value([s, b": invalid month, expected yyyy-mm"].concat()))
}

fn parse_date(s: &[u8]) -> Result<Date, Error> {
    let date = || {
        if s.len() != 10 || s[7] != b'-' {
            return None;
        }
        let (y, m) = year_month(&s[..7])?;
        let date = Date::try_new(y, m, field(&s[8..])?)?;
        Reform::BRITISH.checked_day(date)?;
        Some(date)
    };
    date().ok_or_else(|| Error::Value([s, b": invalid date, expected yyyy-mm-dd"].concat()))
}

/// Parse a leading decimal number like strtol(3): skip white space, and
/// saturate. Returns the number and the rest, or `None` without any digits.
fn parse_int(s: &[u8]) -> Option<(i64, &[u8])> {
    let start = s.iter().position(|b| !matches!(b, b' ' | b'\t'..=b'\r'))?;
    let (negative, s) = match &s[start..] {
        [b'-', rest @ ..] => (true, rest),
        [b'+', rest @ ..] => (false, rest),
        rest => (false, rest),
    };
    let len = s.iter().take_while(|b| b.is_ascii_digit()).count();
    if len == 0 {
        return None;
    }
    let (digits, rest) = s.split_at(len);
    let n = digits.iter().fold(0i64, |n, b| {
        let digit = i64::from(b - b'0');
        let n = n.saturating_mul(10);
        if negative {
            n.saturating_sub(digit)
        } else {
            n.saturating_add(digit)
        }
    });
    Some((n, rest))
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
        assert_eq!(parse_int(b" \t+12x"), Some((12, &b"x"[..])));
        assert_eq!(parse_int(b"-3"), Some((-3, &b""[..])));
        assert_eq!(
            parse_int(b"99999999999999999999"),
            Some((i64::MAX, &b""[..]))
        );
        assert_eq!(
            parse_int(b"-99999999999999999999"),
            Some((i64::MIN, &b""[..]))
        );
        assert_eq!(parse_int(b"-"), None);
        assert_eq!(parse_int(b""), None);
        assert_eq!(parse_int(b"may"), None);
    }

    #[test]
    fn relative_months() {
        let parse = |s: &str| parse_month(s.as_bytes(), 2026, 6).ok();
        assert_eq!(parse("3"), Some((2026, 3)));
        assert_eq!(parse("3f"), Some((2027, 3)));
        assert_eq!(parse("9F"), Some((2026, 9)));
        assert_eq!(parse("3p"), Some((2026, 3)));
        assert_eq!(parse("6p"), Some((2025, 6)));
        assert_eq!(parse("3x"), None);
        assert_eq!(parse("13p"), None);
    }

    #[test]
    fn dates() {
        assert_eq!(
            parse_date(b"2026-12-25").ok(),
            Some(Date::new(2026, 12, 25))
        );
        assert!(parse_date(b"2026-12").is_err());
        assert!(parse_date(b"").is_err());
        assert_eq!(parse_current_month(b"2020-2").ok(), Some((2020, 2)));
        assert!(parse_current_month(b"2020-13").is_err());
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
