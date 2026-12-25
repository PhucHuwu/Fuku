//! Days as numbers, counted from the first of January 1970.

/// None when there is no such day.
pub fn day(year: i32, month: u32, day: u32) -> Option<i32> {
    if !(1900..=2200).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    let start = first(year, month);
    let (year, month) = after(year, month);
    let count = first(year, month) - start;
    (1..=count)
        .contains(&(day as i32))
        .then_some(start + day as i32 - 1)
}

/// The month after this one.
pub fn after(year: i32, month: u32) -> (i32, u32) {
    if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    }
}

/// The first day of a month.
pub fn first(year: i32, month: u32) -> i32 {
    // Years that begin in March have the odd day at their end.
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let months = (month as i32 + 9) % 12;
    let of_year = (153 * months + 2) / 5;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// Year, month and day.
pub fn date(day: i32) -> (i32, u32, u32) {
    let day = day + 719_468;
    let era = day.div_euclid(146_097);
    let of_era = day.rem_euclid(146_097);
    let years = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * years + years / 4 - years / 100);
    let months = (5 * of_year + 2) / 153;
    let month = if months < 10 { months + 3 } else { months - 9 };
    let year = years + era * 400 + i32::from(month <= 2);
    (
        year,
        month as u32,
        (of_year - (153 * months + 2) / 5 + 1) as u32,
    )
}

/// 0 is Monday.
pub fn weekday(day: i32) -> i32 {
    (day + 3).rem_euclid(7)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_counted_as_in_a_calendar() {
        assert_eq!(day(1970, 1, 1), Some(0));
        assert_eq!(day(2026, 12, 25), Some(20_812));
        assert_eq!(weekday(20_812), 4);
        for number in (-20_000..60_000).step_by(17) {
            let (year, month, of_month) = date(number);
            assert_eq!(day(year, month, of_month), Some(number));
        }
        for (year, month, of_month) in [(2026, 2, 29), (2026, 13, 1), (2026, 4, 31), (2026, 4, 0)] {
            assert_eq!(day(year, month, of_month), None);
        }
        assert!(day(2028, 2, 29).is_some());
    }
}
