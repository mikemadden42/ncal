//! Layout of consecutive months.

use std::io::{self, Write};
use std::iter;

use crate::calendar::{week, weekday};
use crate::locale::{self, Text};
use crate::reform::Reform;
use crate::terminal::Highlighter;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// One line per week, from Sunday.
    Cal,
    /// One line per weekday, from Monday.
    Ncal,
}

#[derive(Clone, Debug)]
pub struct Style {
    pub layout: Layout,
    pub reform: Reform,
    /// Number days from January 1st rather than from the first of the month.
    pub day_of_year: bool,
    /// Show week numbers (`Ncal` only).
    pub weeks: bool,
    /// The day number to highlight, and how to do it.
    pub highlight: Option<(i32, Highlighter)>,
}

impl Style {
    /// Width of a day, including at least one leading blank.
    fn cell_width(&self) -> usize {
        if self.day_of_year { 4 } else { 3 }
    }

    fn cell(&self, n: i32) -> String {
        format!("{n:>width$}", width = self.cell_width())
    }

    fn blank(&self) -> String {
        " ".repeat(self.cell_width())
    }

    fn months_per_row(&self) -> usize {
        match (self.layout, self.day_of_year) {
            (Layout::Cal, true) => 2,
            (Layout::Cal, false) | (Layout::Ncal, true) => 3,
            (Layout::Ncal, false) => 4,
        }
    }

    /// Width of a month, excluding the gap between months.
    fn month_width(&self, label_width: usize) -> usize {
        match self.layout {
            // Seven days; the first one has no leading blank.
            Layout::Cal => 7 * self.cell_width().max(label_width + 1) - 1,
            // Up to six weeks.
            Layout::Ncal => 6 * self.cell_width(),
        }
    }
}

/// A month of a year, as the number of months since January of year zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MonthIndex(pub i32);

impl MonthIndex {
    pub const fn new(y: i32, m: i32) -> Self {
        MonthIndex(y * 12 + m - 1)
    }

    fn year(self) -> i32 {
        self.0 / 12
    }

    fn month(self) -> i32 {
        self.0 % 12 + 1
    }
}

/// The days of a month as day numbers, `first..end`.
struct Month<'a> {
    style: &'a Style,
    jan1: i32,
    first: i32,
    end: i32,
}

impl<'a> Month<'a> {
    fn new(index: MonthIndex, style: &'a Style) -> Self {
        let start = |i: MonthIndex| style.reform.first_of_month(i.year(), i.month());
        Month {
            style,
            jan1: start(MonthIndex::new(index.year(), 1)),
            first: start(index),
            end: start(MonthIndex(index.0 + 1)),
        }
    }

    /// The cells of some days, blank for those before the month.
    fn cells(&self, days: impl Iterator<Item = i32>, extra: usize) -> Text {
        let mut line = Text::default();
        for nd in days {
            let cell = if nd < self.first {
                self.style.blank()
            } else if self.style.day_of_year {
                self.style.cell(nd - self.jan1 + 1)
            } else {
                self.style.cell(self.style.reform.to_date(nd).d)
            };
            line.bytes.extend(iter::repeat_n(b' ', extra));
            line.width += extra + cell.len();
            match &self.style.highlight {
                Some((day, highlighter)) if *day == nd && nd >= self.first => {
                    // Keep the separating blank as it is.
                    line.bytes.push(b' ');
                    line.bytes.extend(highlighter.apply(&cell[1..]));
                }
                _ => line.bytes.extend(cell.bytes()),
            }
        }
        line
    }

    /// The Monday on or before the first of the month.
    fn first_monday(&self) -> i32 {
        self.first - weekday(self.first)
    }

    /// The days of a weekday, from 0 (Monday), for `ncal`.
    fn weekday_line(&self, wd: i32) -> Text {
        self.cells((self.first_monday() + wd..self.end).step_by(7), 0)
    }

    /// The week numbers for `ncal`, blank for Julian weeks.
    fn week_numbers(&self) -> Text {
        (self.first_monday()..self.end)
            .step_by(7)
            .map(|monday| {
                if self.style.reform.is_julian(monday) {
                    self.style.blank()
                } else {
                    self.style.cell(week(monday))
                }
            })
            .collect::<String>()
            .into()
    }

    /// The days of a week, counted from 0, for `cal`.
    fn week_line(&self, i: i32, extra: usize) -> Text {
        let first_sunday = self.first - (weekday(self.first) + 1) % 7;
        let sunday = first_sunday + 7 * i;
        let mut line = self.cells(sunday..self.end.min(sunday + 7), extra);
        if !line.bytes.is_empty() {
            // The first column has no separating blank.
            line.bytes.remove(0);
            line.width -= 1;
        }
        line
    }
}

fn center(text: Text, width: usize) -> Text {
    let leading = width.saturating_sub(text.width) / 2;
    let mut bytes = vec![b' '; leading];
    bytes.extend(text.bytes);
    Text {
        bytes,
        width: leading + text.width,
    }
}

/// Lines with a label, and one column for each month.
struct Lines {
    buf: Vec<u8>,
    width: usize,
    gap: &'static [u8],
}

impl Lines {
    fn push(&mut self, label: &[u8], columns: impl IntoIterator<Item = Text>) {
        self.buf.extend(label);
        for text in columns {
            let padding = self.width.saturating_sub(text.width);
            self.buf.extend(text.bytes);
            self.buf.extend(iter::repeat_n(b' ', padding));
            self.buf.extend(self.gap);
        }
        self.buf.push(b'\n');
    }
}

/// Write the months from `first` to `last`, inclusive.
pub fn months(
    out: &mut impl Write,
    first: MonthIndex,
    last: MonthIndex,
    style: &Style,
) -> io::Result<()> {
    let per_row = style.months_per_row();
    let weekdays = locale::weekday_names();
    let label_width = weekdays[0].width;
    let width = style.month_width(label_width);
    let extra = (label_width + 1).saturating_sub(style.cell_width());

    // With at least one full row, starting where a row would start in a whole
    // year, years are shown above the months. Otherwise they follow each name.
    let year_above =
        last.0 - first.0 + 1 >= per_row as i32 && (first.month() - 1) % per_row as i32 == 0;
    let mut year_shown = None;

    for start in (first.0..=last.0).step_by(per_row) {
        let row: Vec<MonthIndex> = (start..=last.0).take(per_row).map(MonthIndex).collect();
        let year = row[0].year();
        let titles: Vec<_> = row
            .iter()
            .map(|index| {
                let mut title = locale::month_name(index.month());
                if !year_above {
                    let year = format!(" {}", index.year());
                    title.width += year.len();
                    title.bytes.extend(year.bytes());
                }
                title
            })
            .collect();
        // Use the same expanded column width for headings and dates.
        let title_gap = usize::from(style.layout == Layout::Ncal && row.len() > 1);
        let width = titles
            .iter()
            .map(|title| title.width + title_gap)
            .max()
            .unwrap()
            .max(width);
        let mut lines = Lines {
            buf: Vec::new(),
            width,
            gap: if style.layout == Layout::Cal {
                b"  "
            } else {
                b""
            },
        };

        if start != first.0 {
            lines.buf.push(b'\n');
        }
        if year_above && year_shown != Some(year) {
            let title = center(year.to_string().into(), per_row * width);
            lines.buf.extend(title.bytes);
            lines.buf.push(b'\n');
            year_shown = Some(year);
        }

        let months: Vec<Month> = row.iter().map(|&i| Month::new(i, style)).collect();

        match style.layout {
            Layout::Cal => {
                lines.push(b"", titles.into_iter().map(|title| center(title, width)));
                let header = cal_header(&weekdays, style);
                lines.push(b"", iter::repeat_n(header, row.len()));
                for i in 0..6 {
                    lines.push(b"", months.iter().map(|m| m.week_line(i, extra)));
                }
            }
            Layout::Ncal => {
                lines.push(&vec![b' '; label_width + 2], titles);
                for (wd, name) in (0..).zip(&weekdays) {
                    lines.push(&name.bytes, months.iter().map(|m| m.weekday_line(wd)));
                }
                if style.weeks {
                    lines.push(
                        &vec![b' '; label_width],
                        months.iter().map(Month::week_numbers),
                    );
                }
            }
        }
        out.write_all(&lines.buf)?;
    }
    Ok(())
}

/// The names of the weekdays for `cal`, from Sunday.
fn cal_header(weekdays: &[Text; 7], style: &Style) -> Text {
    let mut header = Text::default();
    for (i, name) in weekdays.iter().cycle().skip(6).take(7).enumerate() {
        let blanks = style.cell_width().max(name.width + 1) - name.width - usize::from(i == 0);
        header.bytes.extend(iter::repeat_n(b' ', blanks));
        header.bytes.extend(&name.bytes);
        header.width += blanks + name.width;
    }
    header
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::Date;

    fn render(layout: Layout, highlighter: Highlighter) -> String {
        let reform = Reform::BRITISH;
        let day = reform.to_day(Date::new(2026, 12, 6));
        let style = Style {
            layout,
            reform,
            day_of_year: false,
            weeks: false,
            highlight: Some((day, highlighter)),
        };
        let december = MonthIndex::new(2026, 12);
        let mut out = Vec::new();
        months(&mut out, december, december, &style).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn highlighting_does_not_affect_padding() {
        let standout = Highlighter::Standout {
            on: b"<".into(),
            off: b">".into(),
        };
        let out = render(Layout::Ncal, standout.clone());
        assert!(out.contains("\nSu < 6> 13 20 27      \n"), "{out}");
        let out = render(Layout::Cal, standout);
        assert!(out.contains("\n< 6>  7  8  9 10 11 12  \n"), "{out}");
        let out = render(Layout::Ncal, Highlighter::Overstrike);
        assert!(out.contains("\nSu _\x08 _\x086 13 20 27      \n"), "{out}");
    }
}
