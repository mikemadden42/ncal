//! Switches from the Julian to the Gregorian calendar.

use crate::calendar::{Date, day_to_gregorian, day_to_julian, gregorian_to_day, julian_to_day};

/// A calendar that is Julian up to some day, and Gregorian afterwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reform {
    last_julian_day: i32,
}

impl Reform {
    /// The calendar is Julian for all supported years.
    pub const NEVER: Reform = Reform {
        last_julian_day: i32::MAX,
    };
    /// The switch in Great Britain and her colonies, always used by `cal`.
    pub const BRITISH: Reform = Reform::after(Date::new(1752, 9, 2));

    /// Switch after the given date, the last in the Julian calendar.
    pub const fn after(last_julian: Date) -> Self {
        Reform {
            last_julian_day: julian_to_day(last_julian),
        }
    }

    pub fn is_julian(self, nd: i32) -> bool {
        nd <= self.last_julian_day
    }

    /// Return None for invalid fields, skipped dates, and years outside 0..=99999.
    pub fn checked_day(self, date: Date) -> Option<i32> {
        Date::try_new(date.y, date.m, date.d)?;
        if date.y > 99999 {
            return None;
        }
        let day = self.to_day(date);
        (self.to_date(day) == date).then_some(day)
    }

    /// Convert a nominal date, including dates in a reform gap.
    /// For user input, use [`Self::checked_day`].
    pub fn to_day(self, date: Date) -> i32 {
        let nd = julian_to_day(date);
        if self.is_julian(nd) {
            nd
        } else {
            gregorian_to_day(date)
        }
    }

    pub fn to_date(self, nd: i32) -> Date {
        if self.is_julian(nd) {
            day_to_julian(nd)
        } else {
            day_to_gregorian(nd)
        }
    }

    /// The first day that exists on or after the first of the month. The first
    /// of the month, or even the whole month, may have been skipped.
    pub fn first_of_month(self, y: i32, m: i32) -> i32 {
        let mut nd = self.to_day(Date::new(y, m, 1));
        loop {
            let date = self.to_date(nd);
            if (date.y == y && date.m >= m) || date.y > y {
                return nd;
            }
            nd += 1;
        }
    }
}

/// A country and the last day it used the Julian calendar.
#[derive(Debug, PartialEq, Eq)]
pub struct Country {
    /// Country code, mostly according to ISO 3166.
    pub code: &'static str,
    pub name: &'static str,
    pub last_julian: Date,
}

impl Country {
    pub fn reform(&self) -> Reform {
        Reform::after(self.last_julian)
    }
}

const fn c(code: &'static str, name: &'static str, y: i32, m: i32, d: i32) -> Country {
    Country {
        code,
        name,
        last_julian: Date::new(y, m, d),
    }
}

pub static COUNTRIES: [Country; 34] = [
    c("AL", "Albania", 1912, 11, 30),
    c("AT", "Austria", 1583, 10, 5),
    c("AU", "Australia", 1752, 9, 2),
    c("BE", "Belgium", 1582, 12, 14),
    c("BG", "Bulgaria", 1916, 3, 31),
    c("CA", "Canada", 1752, 9, 2),
    c("CH", "Switzerland", 1655, 2, 28),
    c("CN", "China", 1911, 12, 18),
    c("CZ", "Czech Republic", 1584, 1, 6),
    c("DE", "Germany", 1700, 2, 18),
    c("DK", "Denmark", 1700, 2, 18),
    c("ES", "Spain", 1582, 10, 4),
    c("FI", "Finland", 1753, 2, 17),
    c("FR", "France", 1582, 12, 9),
    c("GB", "United Kingdom", 1752, 9, 2),
    c("GR", "Greece", 1924, 3, 9),
    c("HU", "Hungary", 1587, 10, 21),
    c("IS", "Iceland", 1700, 11, 16),
    c("IT", "Italy", 1582, 10, 4),
    c("JP", "Japan", 1918, 12, 18),
    c("LT", "Lithuania", 1918, 2, 1),
    c("LU", "Luxembourg", 1582, 12, 14),
    c("LV", "Latvia", 1918, 2, 1),
    c("NL", "Netherlands", 1582, 12, 14),
    c("NO", "Norway", 1700, 2, 18),
    c("PL", "Poland", 1582, 10, 4),
    c("PT", "Portugal", 1582, 10, 4),
    c("RO", "Romania", 1919, 3, 31),
    c("RU", "Russia", 1918, 1, 31),
    c("SI", "Slovenia", 1919, 3, 4),
    c("SE", "Sweden", 1753, 2, 17),
    c("TR", "Turkey", 1926, 12, 18),
    c("US", "United States", 1752, 9, 2),
    c("YU", "Yugoslavia", 1919, 3, 4),
];

/// Look up a country by its exact code.
pub fn by_code(code: &[u8]) -> Option<&'static Country> {
    COUNTRIES.iter().find(|c| c.code.as_bytes() == code)
}

/// The country of a locale name such as `de_DE.UTF-8`, or else the US.
pub fn by_locale(locale: &str) -> &'static Country {
    COUNTRIES
        .iter()
        .find(|c| {
            locale
                .find(c.code)
                .is_some_and(|at| locale[..at].ends_with('_'))
        })
        .unwrap_or_else(|| by_code(b"US").expect("US is in the table"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locales() {
        assert_eq!(by_locale("de_DE.UTF-8").code, "DE");
        assert_eq!(by_locale("C").code, "US");
        assert_eq!(by_locale("sv_SE.UTF-8").code, "SE");
        assert_eq!(by_locale("pt_BR.US-ASCII").code, "US");
        assert_eq!(by_locale("DE").code, "US");
    }

    #[test]
    fn skipped_months() {
        // The day after 9999-05-31 (Julian) is in August (Gregorian).
        let late = Reform::after(Date::new(9999, 5, 31));
        let june = late.first_of_month(9999, 6);
        assert_eq!(june, late.first_of_month(9999, 8));
        assert_eq!(late.to_date(june - 1), Date::new(9999, 5, 31));
    }
}
