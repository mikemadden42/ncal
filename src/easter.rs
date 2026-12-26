//! Dates of Easter Sunday.

use crate::calendar::{Date, julian_to_day, weekday};

/// Easter Sunday of the western churches, in the Gregorian calendar.
/// Supported years are 1583 through 99999.
pub fn western(y: i32) -> Date {
    assert!(
        (1583..=99999).contains(&y),
        "Western Easter requires years 1583..=99999"
    );
    let n = y % 19;
    let c = y / 100;
    let k = (c - 17) / 25;
    let i = (c - c / 4 - (c - k) / 3 + 19 * n + 15) % 30;
    let i = i - (i / 28) * (1 - (i / 28) * (29 / (i + 1)) * ((21 - n) / 11));
    let j = (y + y / 4 + i + 2 - c + c / 4) % 7;
    let l = i - j;
    let m = 3 + (l + 40) / 44;
    Date::new(y, m, l + 28 - 31 * (m / 4))
}

/// Day number of Easter Sunday of the orthodox churches.
/// Supported years are 0 through 99999.
pub fn orthodox(y: i32) -> i32 {
    assert!(
        (0..=99999).contains(&y),
        "Orthodox Easter requires years 0..=99999"
    );
    /// Easter limits in the 19-year metonic cycle: 21 to 31 are in March,
    /// 1 to 18 in April. Easter is the first Sunday after the limit.
    const LIMITS: [i32; 19] = [
        5, 25, 13, 2, 22, 10, 30, 18, 7, 27, 15, 4, 24, 12, 1, 21, 9, 29, 17,
    ];

    let d = LIMITS[(y % 19) as usize];
    let m = if d < 21 { 4 } else { 3 };
    let limit = julian_to_day(Date::new(y, m, d));
    match weekday(limit) {
        6 => limit + 7,
        wd => limit + 6 - wd,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::{day_to_gregorian, day_to_julian};

    #[test]
    fn known_dates() {
        assert_eq!(western(2000), Date::new(2000, 4, 23));
        assert_eq!(western(2024), Date::new(2024, 3, 31));
        assert_eq!(day_to_gregorian(orthodox(2024)), Date::new(2024, 5, 5));
        assert_eq!(day_to_julian(orthodox(2024)), Date::new(2024, 4, 22));
    }
}
