// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The local time in the user's format, always with English names.

use libc::{c_int, tm};

const DEFAULT_FORMAT: &str = "%H:%M:%S %d/%m/%Y";

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

/// The local time now. A format with percent signs but no known placeholder gives the default one.
pub fn format_time(format: &str) -> String {
    if !format.contains('%') {
        return format.to_owned();
    }
    format_at(format, &local_time())
}

fn local_time() -> tm {
    // SAFETY: all zeroes is a valid `tm`, and both pointers are valid for the calls. If the
    // conversion fails, `now` stays zeroed or partly filled, which is still valid.
    unsafe {
        let seconds = libc::time(std::ptr::null_mut());
        let mut now: tm = std::mem::zeroed();
        #[cfg(windows)]
        libc::localtime_s(&mut now, &seconds);
        #[cfg(not(windows))]
        libc::localtime_r(&seconds, &mut now);
        now
    }
}

fn format_at(format: &str, time: &tm) -> String {
    let (text, found) = expand(format, time);
    if found {
        text
    } else {
        expand(DEFAULT_FORMAT, time).0
    }
}

/// The text with its placeholders filled in, and whether there were any.
fn expand(format: &str, time: &tm) -> (String, bool) {
    let mut text = String::with_capacity(format.len() * 2);
    let mut found = false;
    let mut chars = format.chars();
    while let Some(c) = chars.next() {
        let value = match chars.clone().next() {
            Some(code) if c == '%' => placeholder(code, time),
            _ => None,
        };
        if let Some(value) = value {
            text.push_str(&value);
            chars.next();
            found = true;
        } else {
            text.push(c);
        }
    }
    (text, found)
}

fn placeholder(code: char, time: &tm) -> Option<String> {
    let two = |n: c_int| format!("{n:02}");
    let year = time.tm_year + 1900;
    let month = name(&MONTHS, time.tm_mon);
    let weekday = name(&WEEKDAYS, time.tm_wday);
    let afternoon = time.tm_hour >= 12;
    Some(match code {
        'H' => two(time.tm_hour),
        'I' => two((time.tm_hour + 11) % 12 + 1),
        'M' => two(time.tm_min),
        'S' => two(time.tm_sec),
        'p' => if afternoon { "PM" } else { "AM" }.to_owned(),
        'P' => if afternoon { "pm" } else { "am" }.to_owned(),
        'd' => two(time.tm_mday),
        'm' => two(time.tm_mon + 1),
        'Y' => year.to_string(),
        'y' => two(year.rem_euclid(100)),
        'b' => month[..3].to_owned(),
        'B' => month.to_owned(),
        'a' => weekday[..3].to_owned(),
        'A' => weekday.to_owned(),
        'D' => expand("%m/%d/%y", time).0,
        'F' => expand("%Y-%m-%d", time).0,
        'T' => expand("%H:%M:%S", time).0,
        'R' => expand("%H:%M", time).0,
        _ => return None,
    })
}

fn name(names: &[&'static str], index: c_int) -> &'static str {
    let index = usize::try_from(index).unwrap_or(0);
    names[index.min(names.len() - 1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Thursday 5 March 2026, 14:07:09.
    fn fixed() -> tm {
        // SAFETY: all zeroes is a valid `tm`.
        let mut time: tm = unsafe { std::mem::zeroed() };
        time.tm_year = 126;
        time.tm_mon = 2;
        time.tm_mday = 5;
        time.tm_wday = 4;
        time.tm_hour = 14;
        time.tm_min = 7;
        time.tm_sec = 9;
        time
    }

    #[test]
    fn fills_in_every_placeholder() {
        for (format, text) in [
            ("%H:%M:%S", "14:07:09"),
            ("%I %p %P", "02 PM pm"),
            ("%d/%m/%Y %y", "05/03/2026 26"),
            ("%b %B %a %A", "Mar March Thu Thursday"),
            ("%D %F", "03/05/26 2026-03-05"),
            ("%T %R", "14:07:09 14:07"),
            ("lúc %Hh", "lúc 14h"),
        ] {
            assert_eq!(format_at(format, &fixed()), text, "{format}");
        }
    }

    #[test]
    fn twelve_hour_clock() {
        for (hour, text) in [(0, "12 AM"), (11, "11 AM"), (12, "12 PM"), (23, "11 PM")] {
            let mut time = fixed();
            time.tm_hour = hour;
            assert_eq!(format_at("%I %p", &time), text);
        }
    }

    #[test]
    fn other_percent_signs_stay() {
        assert_eq!(format_at("%%H", &fixed()), "%14");
        assert_eq!(format_at("%H %q %đ %", &fixed()), "14 %q %đ %");
    }

    #[test]
    fn no_known_placeholder_gives_the_default() {
        for format in ["%", "%%", "100% x", "%q"] {
            assert_eq!(format_at(format, &fixed()), "14:07:09 05/03/2026");
        }
    }

    #[test]
    fn text_without_percent_is_unchanged() {
        assert_eq!(format_time(""), "");
        assert_eq!(format_time("Hà Nội"), "Hà Nội");
    }

    #[test]
    fn names_are_clamped() {
        let mut time = fixed();
        (time.tm_mon, time.tm_wday) = (-1, -5);
        assert_eq!(format_at("%B %A", &time), "January Sunday");
        (time.tm_mon, time.tm_wday) = (12, 7);
        assert_eq!(format_at("%b %a", &time), "Dec Sat");
    }

    #[test]
    fn reads_the_clock() {
        let year: i32 = format_time("%Y").parse().unwrap();
        assert!(year >= 2026);
    }
}
