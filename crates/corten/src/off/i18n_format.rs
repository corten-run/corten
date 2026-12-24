//! Numbers, money and dates in a locale, from the data `messages!` puts into the app for each
//! locale it lists (`scripts/locale-data.mjs` writes it from CLDR, as Intl has it).

use std::fmt::{self, Display, Write};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::view::{AttrValue, Render};

/// The zone a date is written in: its offset from UTC at an instant, in seconds east. The
/// default is [`Utc`], so a page reads the same wherever it is rendered. A zone with daylight
/// saving time (from `chrono-tz` or `jiff`) implements this with its offset at `at`; it is shown as
/// its offset (`GMT-5`), since names like `CDT` are not the same in every locale.
pub trait Zone {
    fn offset(&self, at: SystemTime) -> i32;

    /// [`offset`](Zone::offset), or `None` where the zone has no rules for `at`: a zone from a
    /// database whose range ends (jiff's ends late on 9999-12-30 UTC) gives its offset only inside
    /// it. Reading a form's date and time and drawing one ([`LocalDateTime`](super::LocalDateTime))
    /// ask this, so a time past the zone's range is refused rather than read at another offset.
    /// Every offset by default; a zone with a range says where it ends.
    fn known_offset(&self, at: SystemTime) -> Option<i32> {
        Some(self.offset(at))
    }
}

/// Coordinated Universal Time, written as the locale names it (`UTC`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Utc;

impl Zone for Utc {
    fn offset(&self, _: SystemTime) -> i32 {
        0
    }
}

/// A fixed offset from UTC, in seconds east: `Offset::hours(-5)`, written `GMT-5`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Offset(i32);

impl Offset {
    pub const fn seconds(east: i32) -> Self {
        Offset(east)
    }

    pub const fn hours(east: i8) -> Self {
        Offset(east as i32 * 3600)
    }
}

impl Zone for Offset {
    fn offset(&self, _: SystemTime) -> i32 {
        self.0
    }
}

impl<Z: Zone + ?Sized> Zone for &Z {
    fn offset(&self, at: SystemTime) -> i32 {
        (**self).offset(at)
    }

    fn known_offset(&self, at: SystemTime) -> Option<i32> {
        (**self).known_offset(at)
    }
}

/// An RFC 3339 timestamp, as APIs and databases send them: `2026-03-22T12:00:00Z`,
/// `2026-03-22T12:00:00.123+05:30`, or with a space and a short offset (`2026-02-23
/// 21:26:00.123456+00`, Postgres' text). `None` for anything else, or a date that does not exist.
pub fn parse_timestamp(text: &str) -> Option<SystemTime> {
    let b = text.as_bytes();
    let num = |range: std::ops::Range<usize>| -> Option<i64> {
        let digits = b.get(range)?;
        digits.iter().try_fold(0i64, |n, d| d.is_ascii_digit().then(|| n * 10 + i64::from(d - b'0')))
    };
    let (year, month, day) = (num(0..4)?, num(5..7)?, num(8..10)?);
    if b.get(4) != Some(&b'-') || b.get(7) != Some(&b'-') || !matches!(b.get(10), Some(b'T' | b't' | b' ')) {
        return None;
    }
    let (hour, minute, second) = (num(11..13)?, num(14..16)?, num(17..19)?);
    if b.get(13) != Some(&b':') || b.get(16) != Some(&b':') {
        return None;
    }
    let mut i = 19;
    let mut nanos = 0u32;
    if b.get(i) == Some(&b'.') {
        i += 1;
        let start = i;
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            if i - start < 9 {
                nanos = nanos * 10 + u32::from(b[i] - b'0');
            }
            i += 1;
        }
        if i == start {
            return None;
        }
        nanos *= 10u32.pow(9u32.saturating_sub((i - start) as u32));
    }
    let offset = match b.get(i)? {
        b'Z' | b'z' if i + 1 == b.len() => 0,
        &sign @ (b'+' | b'-') => {
            let hours = num(i + 1..i + 3)?;
            let minutes = match &b[i + 3..] {
                [] => 0,
                [b':', ..] if b.len() == i + 6 => num(i + 4..i + 6)?,
                _ if b.len() == i + 5 => num(i + 3..i + 5)?,
                _ => return None,
            };
            if hours > 23 || minutes > 59 {
                return None;
            }
            let east = hours * 3600 + minutes * 60;
            if sign == b'-' {
                -east
            } else {
                east
            }
        }
        _ => return None,
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in_month = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if !(1..=12).contains(&month) || day < 1 || day > days_in_month[month as usize - 1] || hour > 23 || minute > 59 || second > 60
    {
        return None;
    }
    let seconds = days_from_civil(year, month as u32, day as u32) * 86_400 + hour * 3600 + minute * 60 + second.min(59) - offset;
    let at = if seconds >= 0 {
        UNIX_EPOCH.checked_add(Duration::new(seconds as u64, nanos))?
    } else {
        UNIX_EPOCH
            .checked_sub(Duration::from_secs(seconds.unsigned_abs()))?
            .checked_add(Duration::from_nanos(u64::from(nanos)))?
    };
    Some(at)
}

/// Days since 1970-01-01 of a proleptic Gregorian date (Howard Hinnant's algorithm).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (i64::from(month) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The date of a day since 1970-01-01: (year, month, day).
pub(crate) fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

#[cfg(test)]
pub(super) fn unix_seconds_for_test(at: SystemTime) -> i64 {
    unix_seconds(at)
}

/// Seconds since 1970-01-01, negative before it.
fn unix_seconds(at: SystemTime) -> i64 {
    match at.duration_since(UNIX_EPOCH) {
        Ok(after) => after.as_secs() as i64,
        Err(before) => {
            let d = before.duration();
            -(d.as_secs() as i64) - i64::from(d.subsec_nanos() > 0)
        }
    }
}

/// `n` in ASCII, two digits at least when `two`.
fn itoa(mut n: u64, two: bool, buf: &mut [u8; 24]) -> &[u8] {
    let mut start = buf.len();
    loop {
        start -= 1;
        buf[start] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 && (!two || buf.len() - start >= 2) {
            break;
        }
    }
    &buf[start..]
}

/// A calendar date with no instant behind it: a report's window, a week's start, a due date, an
/// API's `"2026-09-02"`. `t.date(day, style)` writes it as that day in every zone, so a page that
/// writes instants in the visitor's zone does not show it as the day before west of UTC. It has
/// no `.zone(..)` and no time: `t.time` and `t.date_time` take an instant only.
///
/// ```
/// use corten::i18n::{Day, DateStyle, Messages as _};
/// corten::i18n::messages! { struct Msg { "en" => "src/i18n/en.json" } }
///
/// let day: Day = "2026-09-02".parse().unwrap();
/// assert_eq!(Msg::for_locale("en").date(day, DateStyle::Medium).to_string(), "Sep 2, 2026");
/// assert_eq!(day.to_string(), "2026-09-02");
/// ```
///
/// A day is not in a zone:
///
/// ```compile_fail,E0599
/// use corten::i18n::{Day, DateStyle, Messages as _, Offset};
/// corten::i18n::messages! { struct Msg { "en" => "src/i18n/en.json" } }
///
/// let day = Day::new(2026, 9, 2).unwrap();
/// let _ = Msg::for_locale("en").date(day, DateStyle::Medium).zone(Offset::hours(-5));
/// ```
///
/// and has no time:
///
/// ```compile_fail,E0277
/// use corten::i18n::{Day, Messages as _, TimeStyle};
/// corten::i18n::messages! { struct Msg { "en" => "src/i18n/en.json" } }
///
/// let _ = Msg::for_locale("en").time(Day::new(2026, 9, 2).unwrap(), TimeStyle::Short);
/// ```
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Day {
    /// Days since 1970-01-01.
    days: i32,
}

/// A day of the week in Monday-to-Sunday order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl Day {
    /// The day `year`-`month`-`day` (proleptic Gregorian, years 1 to 9999, as `Intl` writes
    /// them), or `None` for a
    /// date that does not exist (`2026, 2, 30`).
    pub fn new(year: i32, month: u32, day: u32) -> Option<Day> {
        let valid =
            (1..=9999).contains(&year) && (1..=12).contains(&month) && day >= 1 && day <= days_in_month(i64::from(year), month);
        valid.then(|| Day { days: days_from_civil(i64::from(year), month, day) as i32 })
    }

    /// 1 to 9999.
    pub fn year(self) -> i32 {
        civil_from_days(i64::from(self.days)).0 as i32
    }

    /// 1 to 12.
    pub fn month(self) -> u32 {
        civil_from_days(i64::from(self.days)).1
    }

    /// 1 to 31.
    pub fn day(self) -> u32 {
        civil_from_days(i64::from(self.days)).2
    }

    /// This day's weekday, in Monday-to-Sunday order.
    pub fn weekday(self) -> Weekday {
        match (i64::from(self.days) + 4).rem_euclid(7) {
            0 => Weekday::Sunday,
            1 => Weekday::Monday,
            2 => Weekday::Tuesday,
            3 => Weekday::Wednesday,
            4 => Weekday::Thursday,
            5 => Weekday::Friday,
            _ => Weekday::Saturday,
        }
    }

    /// The day after it, or `n` days on (back for a negative `n`): a week's end is
    /// `start.plus(6)`. `None` past the years `Day::new` takes.
    pub fn plus(self, n: i32) -> Option<Day> {
        let days = self.days.checked_add(n)?;
        let year = civil_from_days(i64::from(days)).0;
        (1..=9999).contains(&year).then_some(Day { days })
    }

    /// Midnight UTC of the day: [`start`](Day::start) in [`Utc`].
    #[deprecated(note = "use day.start(Utc), the same instant; day.start(zone) is where the day begins in any zone")]
    pub fn midnight_utc(self) -> Option<SystemTime> {
        self.start(Utc)
    }

    /// The day's first instant in `zone`, for something that needs an instant (a query's bound);
    /// writing it is `t.date(day, ..)`, not this. `day.start(Utc)` is its midnight UTC. A day the
    /// visitor picked (`<input type="date">`) begins where they are: in a form, the zone it sends
    /// back (`day.start(&input.zone)`, a [`FormZone`](crate::form::FormZone), a `GET` form's query
    /// included), and for a day that comes with no form (a link's parameter), the request's
    /// (`day.start(req.zone())`). It is the first instant whose clock reads the day, as Temporal's
    /// `startOfDay` gives: its midnight (the earlier, where midnight repeats), or, where the
    /// clocks skip midnight, the instant they change. That is not always how
    /// [`LocalDateTime::at`](super::LocalDateTime::at) reads `00:00`, which moves a skipped time
    /// forward by the gap: Toronto's clocks went from `23:30` to `00:30` at 1919-03-31T04:30Z, so
    /// `00:00` reads as `01:00` (05:00Z), and the day began at 04:30Z. `None` before the earliest
    /// `SystemTime` the platform has.
    pub fn start(self, zone: impl Zone) -> Option<SystemTime> {
        super::LocalDateTime::midnight(self).first_reading(zone)
    }

    /// Days since 1970-01-01.
    pub(super) fn days(self) -> i64 {
        i64::from(self.days)
    }

    /// The day `days` after 1970-01-01, or `None` outside the years `Day::new` takes.
    pub(super) fn from_days(days: i64) -> Option<Day> {
        let days = i32::try_from(days).ok()?;
        (1..=9999).contains(&civil_from_days(i64::from(days)).0).then_some(Day { days })
    }
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// What [`Day`]'s `parse` refused: not `YYYY-MM-DD`, or no such day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidDay;

impl Display for InvalidDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a day as YYYY-MM-DD")
    }
}

impl std::error::Error for InvalidDay {}

impl std::str::FromStr for Day {
    type Err = InvalidDay;

    /// `2026-09-02`, as `<input type="date">` sends it and ISO 8601 writes it: four digits, two and
    /// two. Nothing else (a time, a zone, `2026-9-2`).
    fn from_str(text: &str) -> Result<Day, InvalidDay> {
        let b = text.as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return Err(InvalidDay);
        }
        let digits = |range: std::ops::Range<usize>| {
            b[range].iter().try_fold(0u32, |n, &c| c.is_ascii_digit().then(|| n * 10 + u32::from(c - b'0')))
        };
        let (Some(year), Some(month), Some(day)) = (digits(0..4), digits(5..7), digits(8..10)) else { return Err(InvalidDay) };
        Day::new(year as i32, month, day).ok_or(InvalidDay)
    }
}

impl Display for Day {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (year, month, day) = civil_from_days(i64::from(self.days));
        write!(f, "{year:04}-{month:02}-{day:02}")
    }
}

impl fmt::Debug for Day {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Day({self})")
    }
}

impl serde::Serialize for Day {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> serde::Deserialize<'de> for Day {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Day, D::Error> {
        struct Visit;
        impl serde::de::Visitor<'_> for Visit {
            type Value = Day;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a day as YYYY-MM-DD")
            }
            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<Day, E> {
                text.parse().map_err(|_| E::invalid_value(serde::de::Unexpected::Str(text), &self))
            }
        }
        deserializer.deserialize_str(Visit)
    }
}

impl Render for Day {
    fn render(&self, out: &mut String) {
        let _ = write!(out, "{self}");
    }
}

impl AttrValue for Day {
    fn write_attr(&self, name: &str, out: &mut String) {
        out.push_str(name);
        out.push_str("=\"");
        self.render(out);
        out.push('"');
    }
}
