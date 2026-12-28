//! Plain calendar arithmetic on ISO dates. No time zones: Home Assistant sends local time.

pub(super) fn weekday_mon0(y: i32, m: u32, d: u32) -> Option<u8> {
    if !(1..=12).contains(&m) || d == 0 || d > days_in_month(y, m) {
        return None;
    }
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let mut year = y;
    if m < 3 {
        year -= 1;
    }
    let dow_sun0 = (year + year / 4 - year / 100 + year / 400 + T[(m as usize) - 1] + d as i32).rem_euclid(7);
    Some(((dow_sun0 + 6) % 7) as u8)
}

pub(super) fn ymd(iso: &str) -> Option<(i32, u32, u32)> {
    let stamp = iso.get(..10)?;
    let y = stamp.get(0..4)?.parse().ok()?;
    let m = stamp.get(5..7)?.parse().ok()?;
    let d = stamp.get(8..10)?.parse().ok()?;
    if !(1..=12).contains(&m) || d == 0 || d > days_in_month(y, m) {
        return None;
    }
    Some((y, m, d))
}

pub(super) fn add_one_day(y: i32, m: u32, d: u32) -> (i32, u32, u32) {
    let dim = days_in_month(y, m);
    if d < dim {
        (y, m, d + 1)
    } else if m < 12 {
        (y, m + 1, 1)
    } else {
        (y + 1, 1, 1)
    }
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap(y) => 29,
        2 => 28,
        _ => 0,
    }
}

fn leap(y: i32) -> bool {
    y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
}
