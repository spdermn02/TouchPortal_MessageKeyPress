//! Minimal stderr logging in the same shape as the Node touchportal-api client.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::protocol::PLUGIN_ID;

/// Format a time as UTC ISO-8601 with milliseconds, e.g. `2000-02-29T00:00:00.123Z`.
pub fn iso8601(t: SystemTime) -> String {
    let ms_total: i64 = match t.duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_millis() as i64,
        Err(e) => -(e.duration().as_millis() as i64),
    };
    let days = ms_total.div_euclid(86_400_000);
    let ms_of_day = ms_total.rem_euclid(86_400_000);
    let (y, m, d) = civil_from_days(days);
    let (h, mi, s, ms) = (
        ms_of_day / 3_600_000,
        ms_of_day / 60_000 % 60,
        ms_of_day / 1000 % 60,
        ms_of_day % 1000,
    );
    format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}.{ms:03}Z")
}

/// Days since 1970-01-01 to (year, month, day), proleptic Gregorian (Howard Hinnant's algorithm).
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Write `{iso} : TouchPortal_MessageKeyPress :{level}: {msg}` to stderr.
pub fn log(level: &str, msg: &str) {
    use std::io::Write;
    let line = format!(
        "{} : {PLUGIN_ID} :{level}: {msg}\n",
        iso8601(SystemTime::now())
    );
    // Ignore write errors: logging must never take the plugin down.
    let _ = std::io::stderr().write_all(line.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso8601_formats_utc_millis() {
        use std::time::{Duration, UNIX_EPOCH};
        assert_eq!(iso8601(UNIX_EPOCH), "1970-01-01T00:00:00.000Z");
        assert_eq!(
            iso8601(UNIX_EPOCH + Duration::from_millis(951_782_400_123)),
            "2000-02-29T00:00:00.123Z"
        );
        assert_eq!(
            iso8601(UNIX_EPOCH + Duration::from_secs(1_798_243_199)),
            "2026-12-25T23:59:59.000Z"
        );
    }
}
