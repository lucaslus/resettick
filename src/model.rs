use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Schema version for persisted account state shared with native widgets.
pub const STORE_VERSION: u32 = 1;

/// Preset durations shown in the add/edit form: `(label_key, seconds)`.
pub const PRESET_DURATIONS: &[(u64, &str)] = &[
    (3_600, "1h"),
    (3 * 3_600, "3h"),
    (5 * 3_600, "5h"),
    (12 * 3_600, "12h"),
    (86_400, "1d"),
    (7 * 86_400, "7d"),
    (30 * 86_400, "30d"),
];

/// Persisted root structure written to `accounts.json`.
///
/// The same JSON file is consumed directly by the macOS WidgetKit extension
/// and the Android `AppWidgetProvider`s.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StoreData {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub updated_at_ms: i64,
    #[serde(default = "default_appearance")]
    pub appearance: AppearancePref,
    #[serde(default)]
    pub accounts: Vec<Account>,
}

fn default_version() -> u32 {
    STORE_VERSION
}

fn default_appearance() -> AppearancePref {
    AppearancePref::System
}

impl Default for StoreData {
    fn default() -> Self {
        Self {
            version: STORE_VERSION,
            updated_at_ms: 0,
            appearance: AppearancePref::System,
            accounts: Vec::new(),
        }
    }
}

/// Appearance preference persisted with app state.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum AppearancePref {
    #[default]
    System,
    Light,
    Dark,
}

impl AppearancePref {
    pub fn next(self) -> Self {
        match self {
            Self::System => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
        }
    }
}

/// A single tracked subscription reset countdown.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Account {
    pub id: String,
    pub name: String,
    /// Absolute wall-clock reset timestamp in Unix epoch milliseconds.
    pub reset_at_ms: i64,
    /// Duration used to start this cycle, in seconds (for progress and quick reset).
    pub cycle_secs: u64,
    pub created_at_ms: i64,
}

/// Urgency state derived from remaining wall-clock time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountdownStatus {
    /// Countdown has reached zero and quota is reset / ready.
    Ready,
    /// Less than or equal to 30 minutes remaining.
    Soon,
    /// More than 30 minutes remaining.
    Counting,
}

impl Account {
    pub fn new(id: String, name: String, duration_secs: u64, now_ms: i64) -> Self {
        let safe_secs = duration_secs.max(60);
        let reset_at_ms = now_ms.saturating_add((safe_secs as i64).saturating_mul(1_000));
        Self {
            id,
            name: name.trim().to_string(),
            reset_at_ms,
            cycle_secs: safe_secs,
            created_at_ms: now_ms,
        }
    }

    /// Remaining milliseconds relative to `now_ms`. Negative means overdue/ready.
    pub fn remaining_ms(&self, now_ms: i64) -> i64 {
        self.reset_at_ms.saturating_sub(now_ms)
    }

    pub fn status(&self, now_ms: i64) -> CountdownStatus {
        let rem = self.remaining_ms(now_ms);
        if rem <= 0 {
            CountdownStatus::Ready
        } else if rem <= 30 * 60 * 1_000 {
            CountdownStatus::Soon
        } else {
            CountdownStatus::Counting
        }
    }

    /// Remaining fraction in `[0.0, 1.0]`. Returns `1.0` when ready so a full green bar signals completion.
    pub fn bar_progress(&self, now_ms: i64) -> f64 {
        let rem = self.remaining_ms(now_ms);
        if rem <= 0 {
            return 1.0;
        }
        let cycle_ms = (self.cycle_secs.max(60) as f64) * 1_000.0;
        (rem as f64 / cycle_ms).clamp(0.0, 1.0)
    }

    pub fn restart_cycle(&mut self, now_ms: i64) {
        let safe_secs = self.cycle_secs.max(60);
        self.reset_at_ms = now_ms.saturating_add((safe_secs as i64).saturating_mul(1_000));
    }

    pub fn set_remaining(&mut self, duration_secs: u64, now_ms: i64) {
        let safe_secs = duration_secs.max(60);
        self.cycle_secs = safe_secs;
        self.reset_at_ms = now_ms.saturating_add((safe_secs as i64).saturating_mul(1_000));
    }
}

impl StoreData {
    pub fn sort_accounts(&mut self) {
        self.accounts.sort_by(|a, b| {
            a.reset_at_ms
                .cmp(&b.reset_at_ms)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                .then_with(|| a.id.cmp(&b.id))
        });
    }

    pub fn add_account(&mut self, name: String, duration_secs: u64, now_ms: i64) -> String {
        let id = next_id(now_ms, self.accounts.len() as u64);
        let account = Account::new(id.clone(), name, duration_secs, now_ms);
        self.accounts.push(account);
        self.sort_accounts();
        self.updated_at_ms = now_ms;
        id
    }

    pub fn update_account(
        &mut self,
        id: &str,
        name: String,
        new_duration_secs: Option<u64>,
        now_ms: i64,
    ) -> bool {
        let Some(acc) = self.accounts.iter_mut().find(|a| a.id == id) else {
            return false;
        };
        acc.name = name.trim().to_string();
        if let Some(secs) = new_duration_secs {
            acc.set_remaining(secs, now_ms);
        }
        self.sort_accounts();
        self.updated_at_ms = now_ms;
        true
    }

    pub fn restart_account(&mut self, id: &str, now_ms: i64) -> bool {
        let Some(acc) = self.accounts.iter_mut().find(|a| a.id == id) else {
            return false;
        };
        acc.restart_cycle(now_ms);
        self.sort_accounts();
        self.updated_at_ms = now_ms;
        true
    }

    pub fn remove_account(&mut self, id: &str, now_ms: i64) -> Option<Account> {
        let pos = self.accounts.iter().position(|a| a.id == id)?;
        let removed = self.accounts.remove(pos);
        self.updated_at_ms = now_ms;
        Some(removed)
    }

    pub fn restore_account(&mut self, account: Account, now_ms: i64) {
        if !self.accounts.iter().any(|a| a.id == account.id) {
            self.accounts.push(account);
            self.sort_accounts();
            self.updated_at_ms = now_ms;
        }
    }

    pub fn ready_count(&self, now_ms: i64) -> usize {
        self.accounts
            .iter()
            .filter(|a| a.remaining_ms(now_ms) <= 0)
            .count()
    }

    pub fn next_reset_ms(&self, now_ms: i64) -> Option<i64> {
        self.accounts
            .iter()
            .map(|a| a.remaining_ms(now_ms))
            .filter(|rem| *rem > 0)
            .min()
    }

    /// Signature of which accounts are currently ready, used to notify widgets on threshold crossing.
    pub fn ready_mask(&self, now_ms: i64) -> Vec<String> {
        self.accounts
            .iter()
            .filter(|a| a.remaining_ms(now_ms) <= 0)
            .map(|a| a.id.clone())
            .collect()
    }
}

/// Returns current wall-clock time as Unix epoch milliseconds.
pub fn now_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Delay until the next whole wall-clock second (+20ms slack) so ticks align cleanly.
pub fn ms_until_next_second(now_ms: i64) -> u64 {
    let rem = now_ms.rem_euclid(1_000) as u64;
    (1_000 - rem).saturating_add(20)
}

/// Generates a compact unique ID using wall-clock time and an atomic counter.
fn next_id(now_ms: i64, salt: u64) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{:x}-{:x}", now_ms.max(0) as u64, seq ^ (salt << 16))
}

/// Splits seconds into `(days, hours, minutes)`.
pub fn split_dhm(total_secs: u64) -> (u32, u32, u32) {
    let days = (total_secs / 86_400) as u32;
    let rem = total_secs % 86_400;
    let hours = (rem / 3_600) as u32;
    let mins = ((rem % 3_600) / 60) as u32;
    (days, hours, mins)
}

/// Combines `(days, hours, minutes)` into seconds.
pub fn combine_dhm(days: u32, hours: u32, minutes: u32) -> u64 {
    (days as u64) * 86_400 + (hours as u64) * 3_600 + (minutes as u64) * 60
}

/// Formats a remaining countdown duration in milliseconds as `Xd HH:MM:SS` or `HH:MM:SS` or `MM:SS`.
pub fn format_countdown(remaining_ms: i64) -> String {
    let abs_secs = remaining_ms.unsigned_abs().div_ceil(1_000);
    let days = abs_secs / 86_400;
    let hours = (abs_secs % 86_400) / 3_600;
    let mins = (abs_secs % 3_600) / 60;
    let secs = abs_secs % 60;
    if days > 0 {
        format!("{days}d {hours:02}:{mins:02}:{secs:02}")
    } else if hours > 0 {
        format!("{hours:02}:{mins:02}:{secs:02}")
    } else {
        format!("{mins:02}:{secs:02}")
    }
}

/// Formats an elapsed duration since reset (e.g. `12s`, `5m`, `2h 15m`, `3d 4h`).
pub fn format_elapsed(elapsed_ms: i64, zh: bool) -> String {
    let secs = elapsed_ms.max(0) as u64 / 1_000;
    if secs < 60 {
        return if zh {
            format!("{secs}秒")
        } else {
            format!("{secs}s")
        };
    }
    let mins = secs / 60;
    if mins < 60 {
        return if zh {
            format!("{mins}分钟")
        } else {
            format!("{mins}m")
        };
    }
    let hours = mins / 60;
    let rem_mins = mins % 60;
    if hours < 24 {
        return if zh {
            if rem_mins > 0 {
                format!("{hours}小时{rem_mins}分")
            } else {
                format!("{hours}小时")
            }
        } else if rem_mins > 0 {
            format!("{hours}h {rem_mins}m")
        } else {
            format!("{hours}h")
        };
    }
    let days = hours / 24;
    let rem_hours = hours % 24;
    if zh {
        if rem_hours > 0 {
            format!("{days}天{rem_hours}小时")
        } else {
            format!("{days}天")
        }
    } else if rem_hours > 0 {
        format!("{days}d {rem_hours}h")
    } else {
        format!("{days}d")
    }
}

/// Formats a cycle duration compactly (e.g. `5h`, `1d`, `2d 12h`, `45m`).
pub fn format_cycle(secs: u64) -> String {
    let (d, h, m) = split_dhm(secs);
    let mut parts = Vec::with_capacity(3);
    if d > 0 {
        parts.push(format!("{d}d"));
    }
    if h > 0 {
        parts.push(format!("{h}h"));
    }
    if m > 0 || parts.is_empty() {
        parts.push(format!("{m}m"));
    }
    parts.join(" ")
}

/// Broken-down local wall-clock time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalParts {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

#[cfg(unix)]
pub fn local_parts(unix_ms: i64) -> LocalParts {
    let secs = unix_ms.div_euclid(1_000) as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: `secs` and `tm` are valid pointers on the stack for the duration of `localtime_r`.
    let ptr = unsafe { libc::localtime_r(&secs, &mut tm) };
    if ptr.is_null() {
        return utc_parts(unix_ms);
    }
    LocalParts {
        year: tm.tm_year + 1900,
        month: (tm.tm_mon + 1) as u32,
        day: tm.tm_mday as u32,
        hour: tm.tm_hour as u32,
        minute: tm.tm_min as u32,
    }
}

#[cfg(not(unix))]
pub fn local_parts(unix_ms: i64) -> LocalParts {
    utc_parts(unix_ms)
}

fn utc_parts(unix_ms: i64) -> LocalParts {
    let secs = unix_ms.div_euclid(1_000);
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    LocalParts {
        year: year as i32,
        month,
        day,
        hour: (tod / 3_600) as u32,
        minute: ((tod % 3_600) / 60) as u32,
    }
}

/// Howard Hinnant's algorithm converting days since 1970-01-01 to `(year, month, day)`.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (y + i64::from(m <= 2), m as u32, d as u32)
}

fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let y = year as i64 - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400) as u64;
    let m = month as u64;
    let d = day as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

/// Formats `target_ms` relative to `now_ms` in local wall-clock time.
pub fn format_reset_clock(target_ms: i64, now_ms: i64, zh: bool) -> String {
    let target = local_parts(target_ms);
    let now = local_parts(now_ms);
    let day_diff = days_from_civil(target.year, target.month, target.day)
        - days_from_civil(now.year, now.month, now.day);
    let hm = format!("{:02}:{:02}", target.hour, target.minute);
    match day_diff {
        0 => {
            if zh {
                format!("今天 {hm}")
            } else {
                format!("Today {hm}")
            }
        }
        1 => {
            if zh {
                format!("明天 {hm}")
            } else {
                format!("Tomorrow {hm}")
            }
        }
        -1 => {
            if zh {
                format!("昨天 {hm}")
            } else {
                format!("Yesterday {hm}")
            }
        }
        _ if target.year == now.year => {
            if zh {
                format!("{}月{}日 {hm}", target.month, target.day)
            } else {
                format!("{:02}/{:02} {hm}", target.month, target.day)
            }
        }
        _ => format!("{}-{:02}-{:02} {hm}", target.year, target.month, target.day),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_persists_against_wall_clock() {
        let t0 = 1_766_568_000_000_i64;
        let mut store = StoreData::default();
        let id = store.add_account("Claude Pro".into(), 5 * 3_600, t0);

        let json = serde_json::to_string(&store).unwrap();
        let loaded: StoreData = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.accounts.len(), 1);
        assert_eq!(loaded.accounts[0].id, id);

        // Two hours later after app relaunch, remaining time should be 3 hours.
        let t2 = t0 + 2 * 3_600 * 1_000;
        assert_eq!(loaded.accounts[0].remaining_ms(t2), 3 * 3_600 * 1_000);
        assert_eq!(loaded.accounts[0].status(t2), CountdownStatus::Counting);
        assert!((loaded.accounts[0].bar_progress(t2) - 0.6).abs() < 0.001);

        // 20 minutes before reset -> Soon.
        let t_soon = t0 + (5 * 3_600 - 20 * 60) * 1_000;
        assert_eq!(loaded.accounts[0].status(t_soon), CountdownStatus::Soon);

        // After reset -> Ready.
        let t_after = t0 + (5 * 3_600 + 65) * 1_000;
        assert_eq!(loaded.accounts[0].status(t_after), CountdownStatus::Ready);
        assert_eq!(loaded.ready_count(t_after), 1);
        assert_eq!(loaded.accounts[0].bar_progress(t_after), 1.0);
    }

    #[test]
    fn sorting_puts_soonest_and_ready_first() {
        let t0 = 1_000_000_000_000_i64;
        let mut store = StoreData::default();
        store.add_account("Monthly".into(), 30 * 86_400, t0);
        store.add_account("Hourly".into(), 3_600, t0);
        store.add_account("Daily".into(), 86_400, t0);
        let names: Vec<_> = store.accounts.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, vec!["Hourly", "Daily", "Monthly"]);
    }

    #[test]
    fn formatting_helpers_match_expected_shapes() {
        assert_eq!(format_countdown(45_200), "00:46");
        assert_eq!(format_countdown(3_661_000), "01:01:01");
        assert_eq!(format_countdown(90_061_000), "1d 01:01:01");
        assert_eq!(combine_dhm(1, 2, 30), 86_400 + 7_200 + 1_800);
        assert_eq!(split_dhm(95_400), (1, 2, 30));
        assert_eq!(format_cycle(5 * 3_600), "5h");
        assert_eq!(format_cycle(86_400 + 12 * 3_600), "1d 12h");
        assert_eq!(format_elapsed(95_000, true), "1分钟");
        assert_eq!(format_elapsed(3_900_000, false), "1h 5m");
    }

    #[test]
    fn restart_and_update_reschedule_from_now() {
        let t0 = 1_766_568_000_000_i64;
        let mut store = StoreData::default();
        let id = store.add_account("Cursor".into(), 3_600, t0);
        let t1 = t0 + 5_000_000;
        assert!(store.restart_account(&id, t1));
        assert_eq!(store.accounts[0].reset_at_ms, t1 + 3_600 * 1_000);
        assert!(store.update_account(&id, "Cursor Pro".into(), Some(7_200), t1));
        assert_eq!(store.accounts[0].name, "Cursor Pro");
        assert_eq!(store.accounts[0].cycle_secs, 7_200);
        assert_eq!(store.accounts[0].reset_at_ms, t1 + 7_200 * 1_000);
    }
}
