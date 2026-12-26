//! Conversion between dates and day numbers.
//!
//! A day number counts the days since March 1st of the year zero.

/// A calendar date with one-based month and day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub y: i32,
    pub m: i32,
    pub d: i32,
}

impl Date {
    /// Check the year and Julian month length. Use
    /// [`crate::reform::Reform::checked_day`] for Gregorian leap rules and skipped dates.
    /// Year 100000 is available for calculations past the last display month.
    pub const fn try_new(y: i32, m: i32, d: i32) -> Option<Self> {
        let days = match m {
            2 if y % 4 == 0 => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            1..=12 => 31,
            _ => return None,
        };
        if y < 0 || y > 100000 || d < 1 || d > days {
            return None;
        }
        Some(Date { y, m, d })
    }

    /// Panics for fields outside the domain of [`Date::try_new`].
    pub const fn new(y: i32, m: i32, d: i32) -> Self {
        Self::try_new(y, m, d).expect("invalid Julian date fields")
    }
}

/// Internal representation: the year starts on March 1st, and months and days
/// are zero-based. Leap days thus fall at the end of the year, so no separate
/// month table is needed for leap years.
#[derive(Clone, Copy)]
struct InternalDate {
    y: i32,
    m: i32,
    d: i32,
}

/// Days elapsed in an (internal) year before each month, March first.
const MONTH_START: [i32; 12] = [0, 31, 61, 92, 122, 153, 184, 214, 245, 275, 306, 337];
/// The same for 1582, when ten days were dropped from October.
const MONTH_START_1582: [i32; 12] = [0, 31, 61, 92, 122, 153, 184, 214, 235, 265, 296, 327];

/// October 4th 1582, the last Julian day in the original reform.
const LAST_JULIAN: InternalDate = InternalDate {
    y: 1582,
    m: 7,
    d: 3,
};
const LAST_JULIAN_DAY: i32 = LAST_JULIAN.julian_day();

/// November 17th 1997, a Monday.
const SOME_MONDAY: i32 = InternalDate {
    y: 1997,
    m: 8,
    d: 16,
}
.gregorian_day();

impl InternalDate {
    const fn from_date(date: Date) -> Self {
        assert!(
            Date::try_new(date.y, date.m, date.d).is_some(),
            "invalid Julian date fields"
        );
        let (y, m) = if date.m > 2 {
            (date.y, date.m - 3)
        } else {
            (date.y - 1, date.m + 9)
        };
        InternalDate {
            y,
            m,
            d: date.d - 1,
        }
    }

    const fn to_date(self) -> Date {
        let (y, m) = if self.m < 10 {
            (self.y, self.m + 3)
        } else {
            (self.y + 1, self.m - 9)
        };
        Date {
            y,
            m,
            d: self.d + 1,
        }
    }

    const fn julian_day(self) -> i32 {
        self.d + MONTH_START[self.m as usize] + self.y * 365 + self.y.div_euclid(4)
    }

    const fn gregorian_day(self) -> i32 {
        let nd = self.julian_day();
        if self.y >= 1600 {
            // Multiples of 100 that aren't multiples of 400 are not leap years.
            nd - 10 - (self.y - 1600) / 100 + (self.y - 1600) / 400
        } else if nd > LAST_JULIAN_DAY {
            nd - 10
        } else {
            nd
        }
    }
}

/// Day number of a date in the Julian calendar.
pub const fn julian_to_day(date: Date) -> i32 {
    InternalDate::from_date(date).julian_day()
}

/// Day number of a date in the Gregorian calendar. Dates up to 1582-10-04 are
/// taken to be Julian.
pub const fn gregorian_to_day(date: Date) -> i32 {
    InternalDate::from_date(date).gregorian_day()
}

/// Inverse of [`julian_to_day`]. Panics outside Julian years 0..=100000.
pub fn day_to_julian(nd: i32) -> Date {
    let (y, rest) = split_year(nd, InternalDate::julian_day);
    let (m, d) = split_month(rest, &MONTH_START);
    InternalDate { y, m, d }.to_date()
}

/// Inverse of [`gregorian_to_day`]. Panics outside calendar years 0..=100000.
pub fn day_to_gregorian(nd: i32) -> Date {
    let (y, rest) = split_year(nd, InternalDate::gregorian_day);
    let table = if y == LAST_JULIAN.y {
        &MONTH_START_1582
    } else {
        &MONTH_START
    };
    let (m, mut d) = split_month(rest, table);
    // Skip the ten days dropped from October 1582.
    if y == LAST_JULIAN.y && m == LAST_JULIAN.m && d > LAST_JULIAN.d {
        d += 10;
    }
    InternalDate { y, m, d }.to_date()
}

/// Find the internal year containing `nd`, and the day's offset in that year.
fn split_year(nd: i32, to_day: fn(InternalDate) -> i32) -> (i32, i32) {
    let last = to_day(InternalDate::from_date(Date::new(100000, 12, 31)));
    assert!(
        (-60..=last).contains(&nd),
        "day outside supported calendar range"
    );
    // The estimate is never too small, so search downwards.
    let mut y = nd / 365;
    loop {
        let start = to_day(InternalDate { y, m: 0, d: 0 });
        if start <= nd {
            return (y, nd - start);
        }
        y -= 1;
    }
}

/// Split a day offset in a year into a zero-based month and day.
fn split_month(rest: i32, table: &[i32; 12]) -> (i32, i32) {
    let m = table.partition_point(|&start| start <= rest) - 1;
    (m as i32, rest - table[m])
}

/// Weekday of a day number, from 0 (Monday) to 6 (Sunday).
pub fn weekday(nd: i32) -> i32 {
    (i64::from(nd) - i64::from(SOME_MONDAY)).rem_euclid(7) as i32
}

/// Week number of a day (Gregorian calendar). Weeks start on Monday, and week
/// 1 is the first with at least four days in the new year. Supports years 1..=99999.
pub fn week(nd: i32) -> i32 {
    let year = day_to_gregorian(nd).y;
    assert!(
        (1..=99999).contains(&year),
        "week requires a year in 1..=99999"
    );
    let mut y = year + 1;
    while nd < first_week(y) {
        y -= 1;
    }
    (nd - first_week(y)) / 7 + 1
}

/// The first day of week 1 of year `y`.
fn first_week(y: i32) -> i32 {
    let jan1 = gregorian_to_day(Date::new(y, 1, 1));
    let wd = weekday(jan1);
    if wd > 3 { jan1 - wd + 7 } else { jan1 - wd }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        for nd in 0..julian_to_day(Date::new(10000, 1, 1)) {
            assert_eq!(julian_to_day(day_to_julian(nd)), nd);
            assert_eq!(gregorian_to_day(day_to_gregorian(nd)), nd);
        }
    }

    #[test]
    fn october_1582() {
        let last = gregorian_to_day(Date::new(1582, 10, 4));
        assert_eq!(day_to_gregorian(last + 1), Date::new(1582, 10, 15));
        assert_eq!(day_to_julian(last + 1), Date::new(1582, 10, 5));
    }

    #[test]
    fn weekdays_and_weeks() {
        let day = |y, m, d| gregorian_to_day(Date::new(y, m, d));
        assert_eq!(weekday(day(2000, 1, 1)), 5);
        assert_eq!(week(day(2000, 1, 1)), 52);
        assert_eq!(week(day(2000, 1, 3)), 1);
        assert_eq!(week(day(2020, 12, 31)), 53);
        assert_eq!(week(day(2024, 12, 30)), 1);
    }
}
