//! Layout of months and years.
//!
//! `ncal` shows one weekday per line, `cal` one week per line.

use crate::calendar::{week, weekday};
use crate::locale::{self, Text};
use crate::reform::Reform;

/// What to put into the cells, whatever the layout.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub reform: Reform,
    /// Number days from January 1st rather than from the first of the month.
    pub day_of_year: bool,
}

impl Style {
    /// Width of a day, including the leading blanks.
    fn cell_width(self) -> usize {
        if self.day_of_year { 4 } else { 3 }
    }

    fn cell(self, n: i32) -> String {
        format!("{n:>width$}", width = self.cell_width())
    }

    fn blank(self) -> String {
        " ".repeat(self.cell_width())
    }
}

/// The days of a month as day numbers, `first..end`.
struct Month {
    style: Style,
    jan1: i32,
    first: i32,
    end: i32,
}

impl Month {
    fn new(y: i32, m: i32, style: Style) -> Self {
        let start = |y, m| style.reform.first_of_month(y, m);
        Month {
            style,
            jan1: start(y, 1),
            first: start(y, m),
            end: if m == 12 {
                start(y + 1, 1)
            } else {
                start(y, m + 1)
            },
        }
    }

    /// The cells of some days, blank for those before the month.
    fn cells(&self, days: impl Iterator<Item = i32>) -> String {
        days.map(|nd| {
            if nd < self.first {
                self.style.blank()
            } else if self.style.day_of_year {
                self.style.cell(nd - self.jan1 + 1)
            } else {
                self.style.cell(self.style.reform.to_date(nd).d)
            }
        })
        .collect()
    }

    /// The Monday on or before the first of the month.
    fn first_monday(&self) -> i32 {
        self.first - weekday(self.first)
    }

    /// Lines for `ncal`: one per weekday, from Monday.
    fn weekday_lines(&self) -> [String; 7] {
        std::array::from_fn(|i| self.cells((self.first_monday() + i as i32..self.end).step_by(7)))
    }

    /// The line of week numbers for `ncal -w`, blank for Julian weeks.
    fn week_numbers(&self) -> String {
        (self.first_monday()..self.end)
            .step_by(7)
            .map(|monday| {
                if self.style.reform.is_julian(monday) {
                    self.style.blank()
                } else {
                    self.style.cell(week(monday))
                }
            })
            .collect()
    }

    /// Lines for `cal`: one per week, from Sunday, and always six.
    fn week_lines(&self) -> [String; 6] {
        let first_sunday = self.first - (weekday(self.first) + 1) % 7;
        std::array::from_fn(|i| {
            let sunday = first_sunday + 7 * i as i32;
            let mut line = self.cells(sunday..self.end.min(sunday + 7));
            // The first column has no separating blank.
            line.drain(..line.len().min(1));
            line
        })
    }
}

fn blanks(n: usize) -> impl Iterator<Item = u8> {
    std::iter::repeat_n(b' ', n)
}

/// Append text, padded on the right to `width` columns.
fn left(out: &mut Vec<u8>, text: &Text, width: usize) {
    out.extend(&text.bytes);
    out.extend(blanks(width.saturating_sub(text.width)));
}

/// Append text centered in `width` columns, without padding on the right.
/// Returns the number of columns left over there.
fn center(out: &mut Vec<u8>, text: &Text, width: usize) -> usize {
    let space = width.saturating_sub(text.width);
    out.extend(blanks(space / 2));
    out.extend(&text.bytes);
    space - space / 2
}

/// One month for `ncal`.
pub fn ncal_month(y: i32, m: i32, style: Style, weeks: bool) -> Vec<u8> {
    let month = Month::new(y, m, style);
    let mut out = b"    ".to_vec();
    out.extend(locale::month_name(m).bytes);
    out.extend(format!(" {y}\n").bytes());
    for (name, line) in locale::weekday_names().iter().zip(month.weekday_lines()) {
        out.extend(name);
        out.extend(line.bytes());
        out.push(b'\n');
    }
    if weeks {
        out.extend(format!("  {}\n", month.week_numbers()).bytes());
    }
    out
}

/// A whole year for `ncal`.
pub fn ncal_year(y: i32, style: Style, weeks: bool) -> Vec<u8> {
    let (per_row, width) = if style.day_of_year { (3, 24) } else { (4, 18) };
    let weekdays = locale::weekday_names();

    let mut out = Vec::new();
    center(&mut out, &y.to_string().into(), per_row * width);
    out.push(b'\n');

    // Append one line across adjacent months; only the last is not padded.
    let mut across = |label: &[u8], parts: Vec<Text>| {
        out.extend(label);
        for (i, part) in parts.iter().enumerate() {
            left(&mut out, part, if i + 1 < parts.len() { width } else { 0 });
        }
        out.push(b'\n');
    };

    let numbers: Vec<i32> = (1..=12).collect();
    for row in numbers.chunks(per_row) {
        across(
            b"    ",
            row.iter().map(|&m| locale::month_name(m)).collect(),
        );
        let months: Vec<Month> = row.iter().map(|&m| Month::new(y, m, style)).collect();
        let lines: Vec<_> = months.iter().map(Month::weekday_lines).collect();
        for (i, name) in weekdays.iter().enumerate() {
            across(name, lines.iter().map(|l| l[i].clone().into()).collect());
        }
        if weeks {
            across(
                b"  ",
                months.iter().map(|m| m.week_numbers().into()).collect(),
            );
        }
    }
    out
}

/// Width of a month for `cal`.
fn cal_width(style: Style) -> usize {
    7 * style.cell_width() - 1
}

/// The line of weekday names for `cal`.
fn cal_header(style: Style) -> Vec<u8> {
    let mut names = locale::weekday_names();
    names.rotate_right(1); // Sunday first
    if style.day_of_year {
        [b" ", names.join(&b"  "[..]).as_slice()].concat()
    } else {
        names.join(&b' ')
    }
}

/// One month for `cal`.
pub fn cal_month(y: i32, m: i32, style: Style) -> Vec<u8> {
    let mut title = locale::month_name(m);
    let year = format!(" {y}");
    title.width += year.len();
    title.bytes.extend(year.bytes());

    let mut out = Vec::new();
    center(&mut out, &title, cal_width(style));
    out.push(b'\n');
    out.extend(cal_header(style));
    out.push(b'\n');
    for line in Month::new(y, m, style).week_lines() {
        out.extend(line.bytes());
        out.push(b'\n');
    }
    out
}

/// A whole year for `cal`.
pub fn cal_year(y: i32, style: Style) -> Vec<u8> {
    let per_row = if style.day_of_year { 2 } else { 3 };
    let width = cal_width(style);
    let header = vec![cal_header(style); per_row].join(&b"  "[..]);

    let mut out = Vec::new();
    center(&mut out, &y.to_string().into(), per_row * (width + 1));
    out.extend(b"\n\n");

    let numbers: Vec<i32> = (1..=12).collect();
    for row in numbers.chunks(per_row) {
        let mut pending = 0;
        for &m in row {
            out.extend(blanks(pending));
            pending = center(&mut out, &locale::month_name(m), width) + 2;
        }
        out.push(b'\n');
        out.extend(&header);
        out.push(b'\n');

        let lines: Vec<_> = row
            .iter()
            .map(|&m| Month::new(y, m, style).week_lines())
            .collect();
        for i in 0..6 {
            let (last, others) = lines.split_last().expect("rows are not empty");
            for month in others {
                out.extend(format!("{:width$}  ", month[i]).bytes());
            }
            out.extend(last[i].bytes());
            out.push(b'\n');
        }
    }
    out
}
