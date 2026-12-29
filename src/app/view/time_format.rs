//! How times are shown: relative times, day headers and row times.

use super::*;
use crate::store::now;

/// Whole days between the item's local date and today (0 = today).
pub(super) fn days_ago(ts: i64) -> i64 {
    (i18n::local(now()).date_naive() - i18n::local(ts).date_naive()).num_days()
}

pub(super) fn day_month(dt: &chrono::DateTime<chrono::Local>, year: bool) -> String {
    use chrono::Datelike;
    let (day, month) = (dt.day(), i18n::month(dt));
    if year {
        t!(
            "date-day-month-year",
            day = day,
            month = month,
            year = dt.year()
        )
    } else {
        t!("date-day-month", day = day, month = month)
    }
}

/// Short time for the edge of a row. Under a day header (`dated`) the header
/// gives the day, so yesterday's rows show only the time; without one (search
/// results, other sort orders, the Pinned group) they say "Yesterday", the
/// header's own word.
pub(super) fn row_time(ts: i64, dated: bool) -> String {
    let dt = i18n::local(ts);
    match days_ago(ts) {
        0 => i18n::clock(&dt),
        1 if dated => i18n::clock(&dt),
        1 => t!("group-yesterday"),
        2..=6 => i18n::weekday(&dt),
        _ => day_month(&dt, !is_this_year(&dt)),
    }
}

/// "Just now", "5 minutes ago", "3 hours ago", then the words a row without a
/// day header uses: "Yesterday", the weekday, the date.
pub(super) fn ago(ts: i64) -> String {
    let secs = (now() - ts).max(0);
    match secs {
        0..=44 => t!("time-just-now"),
        45..=3_599 => t!("time-minutes-ago", count = (secs / 60).max(1)),
        3_600..=86_399 => t!("time-hours-ago", count = secs / 3_600),
        _ => row_time(ts, false),
    }
}

/// The time in a card's footer: how long `ago`, but under a day header
/// (`dated`) yesterday's cards show the clock, as rows do.
pub(super) fn card_time(ts: i64, dated: bool) -> String {
    if dated && days_ago(ts) == 1 {
        row_time(ts, true)
    } else {
        ago(ts)
    }
}

/// "Today at 09:59", "Yesterday at 6:20 PM", "Monday 14 Oct 2026 at 10:00".
pub(crate) fn when(ts: i64) -> String {
    let dt = i18n::local(ts);
    let time = i18n::clock(&dt);
    match days_ago(ts) {
        0 => t!("time-today-at", time = time),
        1 => t!("time-yesterday-at", time = time),
        _ => {
            let date = t!(
                "date-weekday-date",
                weekday = i18n::weekday(&dt),
                date = day_month(&dt, !is_this_year(&dt))
            );
            t!("time-date-at", date = date, time = time)
        }
    }
}

/// `when` for a narrow place: a day of this week by its name alone, and an
/// older one by its date alone.
pub(super) fn short_when(ts: i64) -> String {
    let local = i18n::local(ts);
    let date = match days_ago(ts) {
        0 | 1 => return when(ts),
        2..=6 => i18n::weekday(&local),
        _ => day_month(&local, !is_this_year(&local)),
    };
    t!("time-date-at", date = date, time = i18n::clock(&local))
}

fn is_this_year(date: &chrono::DateTime<chrono::Local>) -> bool {
    use chrono::Datelike;
    date.year() == i18n::local(now()).year()
}

/// The header an item is listed under while browsing: Pinned, or its day.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Group {
    Pinned,
    Today,
    Yesterday,
    ThisWeek,
    ThisMonth,
    Older,
}

impl Group {
    pub(super) fn of(it: &Item, pinned_first: bool) -> Self {
        if it.pinned && pinned_first {
            return Group::Pinned;
        }
        match days_ago(it.created) {
            0 => Group::Today,
            1 => Group::Yesterday,
            2..=6 => Group::ThisWeek,
            7..=30 => Group::ThisMonth,
            _ => Group::Older,
        }
    }

    pub(super) fn text(self) -> String {
        match self {
            Group::Pinned => t!("group-pinned"),
            Group::Today => t!("group-today"),
            Group::Yesterday => t!("group-yesterday"),
            Group::ThisWeek => t!("group-this-week"),
            Group::ThisMonth => t!("group-this-month"),
            Group::Older => t!("group-older"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_say_yesterday_where_no_header_does() {
        let yesterday = now() - 24 * 60 * 60;
        let clock = i18n::clock(&i18n::local(yesterday));
        assert_eq!(row_time(yesterday, true), clock);
        assert_eq!(row_time(yesterday, false), t!("group-yesterday"));
        let today = now();
        let clock = i18n::clock(&i18n::local(today));
        assert_eq!(row_time(today, true), clock);
        assert_eq!(row_time(today, false), clock);
    }

    #[test]
    fn a_card_under_yesterday_shows_the_clock() {
        let yesterday = now() - 24 * 60 * 60;
        let clock = i18n::clock(&i18n::local(yesterday));
        assert_eq!(card_time(yesterday, true), clock);
        assert_eq!(card_time(yesterday, false), t!("group-yesterday"));
        // Today's cards keep the words, also under their header.
        assert_eq!(card_time(now(), true), t!("time-just-now"));
    }

    #[test]
    fn only_a_date_of_another_year_names_its_year() {
        use chrono::Datelike;
        let long_ago = now() - 400 * 24 * 60 * 60;
        let year = i18n::local(long_ago).year().to_string();
        assert!(when(long_ago).contains(&year));
        let day = i18n::local(now() - 3 * 24 * 60 * 60);
        let this_year = i18n::local(now()).year();
        let says_year = when(day.timestamp()).contains(&day.year().to_string());
        assert_eq!(says_year, day.year() != this_year);
        // The short form keeps the time, and one name for the day.
        let short = short_when(day.timestamp());
        assert!(short.contains(&i18n::weekday(&day)) && short.contains(&i18n::clock(&day)));
        assert!(short.len() < when(day.timestamp()).len());
        assert!(!short_when(long_ago).contains(&i18n::weekday(&i18n::local(long_ago))));
    }
}
