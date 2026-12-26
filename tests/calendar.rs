use ncal::calendar::{Date, day_to_gregorian, gregorian_to_day, week, weekday};
use ncal::easter;
use ncal::reform::{COUNTRIES, Reform};

#[test]
fn checked_dates() {
    assert_eq!(Date::try_new(2024, 13, 1), None);
    assert_eq!(Date::try_new(2023, 2, 29), None);
    assert_eq!(Date::try_new(-1, 1, 1), None);
    assert_eq!(Date::try_new(100001, 1, 1), None);
    for d in [
        Date::new(1752, 9, 10),
        Date::new(1900, 2, 29),
        Date::new(100000, 1, 1),
    ] {
        assert_eq!(Reform::BRITISH.checked_day(d), None);
    }
    assert!(Reform::NEVER.checked_day(Date::new(1900, 2, 29)).is_some());
    assert_eq!(
        Reform::NEVER.first_of_month(100000, 1),
        Reform::NEVER.to_day(Date::new(99999, 12, 31)) + 1
    );
}

#[test]
fn country_reforms() {
    for country in &COUNTRIES {
        let reform = country.reform();
        let last = reform.to_day(country.last_julian);
        for day in last - 400..=last + 400 {
            let date = reform.to_date(day);
            assert_eq!(reform.checked_day(date), Some(day), "{}", country.code);
            let first = reform.first_of_month(date.y, date.m);
            assert!(first <= day);
            assert_eq!(reform.to_date(first).m, date.m);
            assert_ne!(reform.to_date(first - 1).m, date.m);
        }
    }
}

#[test]
fn iso_week_boundaries() {
    // One full Gregorian leap-year cycle.
    for year in 2000..2400 {
        let january = gregorian_to_day(Date::new(year, 1, 1));
        for day in january - 7..=january + 7 {
            let thursday = day + 3 - weekday(day);
            let week_year = day_to_gregorian(thursday).y;
            let first = gregorian_to_day(Date::new(week_year, 1, 1));
            assert_eq!(week(day), 1 + (thursday - first) / 7);
        }
    }
}

#[test]
fn easter_sundays() {
    for year in 1..=9999 {
        assert_eq!(weekday(easter::orthodox(year)), 6);
        if year >= 1583 {
            let date = easter::western(year);
            assert!((Date::new(year, 3, 22)..=Date::new(year, 4, 25)).contains(&date));
            assert_eq!(weekday(gregorian_to_day(date)), 6);
        }
    }
}
