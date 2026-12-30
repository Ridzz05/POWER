//! The few Windows time calls Power uses, for systems that are not Windows: the same names, so that the code that reads
//! the clock is the same everywhere.
#![allow(non_snake_case, clippy::upper_case_acronyms)]

#[derive(Clone, Copy, Default)]
pub struct SYSTEMTIME {
    pub wYear: u16,
    pub wMonth: u16,
    pub wDayOfWeek: u16,
    pub wDay: u16,
    pub wHour: u16,
    pub wMinute: u16,
    pub wSecond: u16,
    pub wMilliseconds: u16,
}

/// 100 ns steps since 1601, in two halves.
#[derive(Clone, Copy)]
pub struct FILETIME {
    pub dwLowDateTime: u32,
    pub dwHighDateTime: u32,
}

/// Days from 1970-01-01 to 1601-01-01.
const TO_1601: i64 = -134_774;
const TICKS: i64 = 10_000_000;

/// Days since 1970 of a date in the calendar (Howard Hinnant's `days_from_civil`).
fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = year - (month <= 2) as i64;
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

fn date(days_since_1970: i64) -> (i64, i64, i64) {
    let z = days_since_1970 + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z - era * 146_097;
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * of_year + 2) / 153;
    let (day, month) = (of_year - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    (year_of_era + era * 400 + (month <= 2) as i64, month, day)
}

/// 0 for a date or time that does not exist, as Windows says it.
pub unsafe fn SystemTimeToFileTime(t: *const SYSTEMTIME, out: *mut FILETIME) -> i32 {
    let t = unsafe { &*t };
    let (year, month, day) = (t.wYear as i64, t.wMonth as i64, t.wDay as i64);
    let since_1970 = days(year, month, day);
    let real = year >= 1601 && date(since_1970) == (year, month, day) && t.wHour < 24 && t.wMinute < 60 && t.wSecond < 60;
    if !real {
        return 0;
    }
    let seconds = (since_1970 - TO_1601) * 86_400 + t.wHour as i64 * 3600 + t.wMinute as i64 * 60 + t.wSecond as i64;
    let ticks = seconds * TICKS + t.wMilliseconds as i64 * 10_000;
    unsafe { *out = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 } };
    1
}

pub unsafe fn FileTimeToSystemTime(file: *const FILETIME, out: *mut SYSTEMTIME) -> i32 {
    let file = unsafe { &*file };
    let ticks = (file.dwHighDateTime as i64) << 32 | file.dwLowDateTime as i64;
    if ticks < 0 {
        return 0;
    }
    let seconds = ticks / TICKS;
    let whole = seconds / 86_400 + TO_1601;
    let (year, month, day) = date(whole);
    let of_day = seconds % 86_400;
    unsafe {
        *out = SYSTEMTIME {
            wYear: year as u16,
            wMonth: month as u16,
            wDayOfWeek: (whole + 4).rem_euclid(7) as u16, // 1970-01-01 was a Thursday
            wDay: day as u16,
            wHour: (of_day / 3600) as u16,
            wMinute: (of_day / 60 % 60) as u16,
            wSecond: (of_day % 60) as u16,
            wMilliseconds: (ticks % TICKS / 10_000) as u16,
        }
    };
    1
}

#[cfg(unix)]
fn clock(local: bool, out: *mut SYSTEMTIME) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let seconds = now.as_secs() as libc::time_t;
    unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        if local {
            libc::localtime_r(&seconds, &mut t);
        } else {
            libc::gmtime_r(&seconds, &mut t);
        }
        *out = SYSTEMTIME {
            wYear: (t.tm_year + 1900) as u16,
            wMonth: (t.tm_mon + 1) as u16,
            wDayOfWeek: t.tm_wday as u16,
            wDay: t.tm_mday as u16,
            wHour: t.tm_hour as u16,
            wMinute: t.tm_min as u16,
            wSecond: t.tm_sec.min(59) as u16,
            wMilliseconds: now.subsec_millis() as u16,
        };
    }
}

#[cfg(unix)]
pub unsafe fn GetLocalTime(out: *mut SYSTEMTIME) {
    clock(true, out);
}

#[cfg(unix)]
pub unsafe fn GetSystemTime(out: *mut SYSTEMTIME) {
    clock(false, out);
}

/// Held against Windows itself, which is where this can be checked.
#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use windows_sys::Win32::{Foundation, System::Time};

    #[test]
    fn dates_convert_as_windows_converts_them() {
        // Every 100 003 s from 1601 to past 2200: each weekday, leap years and every hour of the day.
        for second in (0..19_000_000_000i64).step_by(100_003) {
            let ticks = second * TICKS;
            let (low, high) = (ticks as u32, (ticks >> 32) as u32);
            let mut ours = SYSTEMTIME::default();
            let mut theirs: Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
            unsafe {
                FileTimeToSystemTime(&FILETIME { dwLowDateTime: low, dwHighDateTime: high }, &mut ours);
                Time::FileTimeToSystemTime(&Foundation::FILETIME { dwLowDateTime: low, dwHighDateTime: high }, &mut theirs);
            }
            assert_eq!(
                (ours.wYear, ours.wMonth, ours.wDay, ours.wDayOfWeek, ours.wHour, ours.wMinute, ours.wSecond),
                (theirs.wYear, theirs.wMonth, theirs.wDay, theirs.wDayOfWeek, theirs.wHour, theirs.wMinute, theirs.wSecond),
                "{second}"
            );
            let mut back = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
            assert_eq!(unsafe { SystemTimeToFileTime(&ours, &mut back) }, 1);
            assert_eq!((back.dwLowDateTime, back.dwHighDateTime), (low, high), "{second}");
        }
    }

    #[test]
    fn a_date_that_does_not_exist_is_refused() {
        let mut out = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        for (wMonth, wDay) in [(2, 29), (4, 31), (13, 1), (0, 1), (1, 0)] {
            let t = SYSTEMTIME { wYear: 2027, wMonth, wDay, ..Default::default() };
            assert_eq!(unsafe { SystemTimeToFileTime(&t, &mut out) }, 0, "{wMonth}-{wDay}");
        }
        let leap = SYSTEMTIME { wYear: 2028, wMonth: 2, wDay: 29, ..Default::default() };
        assert_eq!(unsafe { SystemTimeToFileTime(&leap, &mut out) }, 1);
    }
}
