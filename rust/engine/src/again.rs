//! When work that was cut off may go on by itself: after the limit of the AI is over, or a little later when the connection was the trouble.
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveTime, TimeZone};
use regex::Regex;
use std::sync::LazyLock;

macro_rules! re { ($s:expr) => {{ static R: LazyLock<Regex> = LazyLock::new(|| Regex::new($s).unwrap()); &*R }}; }
/// How often in a row it tries again after something other than a limit.
pub const TRIES: i64 = 3;
pub fn limit(e: &str) -> bool { re!(r"(?i)\b(?:hit|reached|exceeded) your\b[^.\n]{0,40}\blimit\b|\busage limit\b|\blimit reached\b|\bout of (?:extra )?usage\b").is_match(e) }
/// The moment to go on, in milliseconds, or nothing when a person has to look at it first. `n`: how often it went on by itself already.
pub fn when(e: &str, n: i64, now: DateTime<Local>) -> Option<i64> {
    if limit(e) { return Some(free(e, now).unwrap_or(now + Duration::minutes(30)).timestamp_millis()); }
    let passes = re!(r"(?i)\boverloaded\b|API Error: (?:5\d\d|429|Connection|Request timed out)|\b(?:ECONNRESET|ENOTFOUND|ETIMEDOUT|EAI_AGAIN|ECONNREFUSED)\b|connection (?:error|reset|closed)|network error|fetch failed|unable to connect|internal server error"); if n >= TRIES || !passes.is_match(e) { return None; } Some((now + Duration::minutes([2, 10, 30][n.clamp(0, 2) as usize])).timestamp_millis())
}
/// What the message says about the end of the limit: "resets 6:30pm", "resets Jan 3, 3am", or seconds since 1970 after a bar. A minute later is safe.
fn free(e: &str, now: DateTime<Local>) -> Option<DateTime<Local>> {
    let ok = |t: DateTime<Local>| (t > now && t < now + Duration::days(8)).then_some(t + Duration::minutes(1));
    if let Some(m) = re!(r"\|\s*(\d{10})\b").captures(e) { return ok(Local.timestamp_opt(m[1].parse().ok()?, 0).single()?); }
    let m = re!(r"(?i)resets?\s+(?:at\s+|on\s+)?(?:([A-Z][a-z]{2})[a-z]*\.?\s+(\d{1,2})(?:,|\s+at)?\s+(?:at\s+)?)?(\d{1,2})(?::(\d\d))?\s*(am|pm)").captures(e)?; let h: u32 = m[3].parse().ok().filter(|h| (1..=12).contains(h))?; let t = NaiveTime::from_hms_opt(h % 12 + if m[5].eq_ignore_ascii_case("pm") { 12 } else { 0 }, m.get(4).map_or(Some(0), |x| x.as_str().parse().ok())?, 0)?;
    let on = |d: NaiveDate| Local.from_local_datetime(&d.and_time(t)).earliest().or_else(|| Local.from_local_datetime(&(d.and_time(t) + Duration::hours(1))).earliest());
    if let Some(mon) = m.get(1) { let k = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"].iter().position(|x| mon.as_str().eq_ignore_ascii_case(x))? as u32 + 1; let day = m[2].parse().ok()?; let y = now.year() + i32::from(k < now.month()); return ok(on(NaiveDate::from_ymd_opt(y, k, day)?)?); }
    // A time that was a moment ago is over already, and not a whole day away.
    let today = on(now.date_naive())?; if today > now { return ok(today); } if now - today < Duration::hours(12) { return None; } ok(on(now.date_naive().succ_opt()?)?)
}
pub fn clock(ms: i64, now: DateTime<Local>) -> String { let Some(t) = Local.timestamp_millis_opt(ms).single() else { return "later".into() }; if t.date_naive() == now.date_naive() { format!("at {}", t.format("%H:%M")) } else { format!("on {}", t.format("%a %-d %b, %H:%M")) } }

#[cfg(test)]
mod tests {
    use super::*;
    fn at(d: u32, h: u32, m: u32) -> DateTime<Local> { Local.with_ymd_and_hms(2027, 1, d, h, m, 0).unwrap() }
    fn is(e: &str, now: DateTime<Local>, want: DateTime<Local>) { assert_eq!(when(e, 9, now), Some(want.timestamp_millis()), "{e}"); }
    #[test]
    fn a_limit_ends_when_it_says() {
        is("You've hit your 5-hour limit · resets 6:30pm (Europe/Istanbul)", at(2, 18, 1), at(2, 18, 31)); is("You've hit your limit · resets 3am", at(2, 22, 0), at(3, 3, 1)); is("You've hit your weekly limit · resets Jan 3, 3am (Europe/Istanbul)", at(2, 20, 0), at(3, 3, 1)); is("You've hit your weekly limit · resets Jan 5 at 12:15am", at(2, 20, 0), at(5, 0, 16));
        is(&format!("Claude AI usage limit reached|{}", at(2, 21, 0).timestamp()), at(2, 20, 0), at(2, 21, 1)); is("You have hit your limit", at(2, 20, 0), at(2, 20, 30)); is("You've hit your 5-hour limit · resets 6:30pm", at(2, 18, 40), at(2, 19, 10)); is("You've hit your limit · resets 99pm", at(2, 18, 0), at(2, 18, 30)); is("You've hit your weekly limit · resets Dec 1, 3am", at(2, 18, 0), at(2, 18, 30));
        let dec = Local.with_ymd_and_hms(2026, 12, 31, 20, 0, 0).unwrap(); is("You've hit your weekly limit · resets Jan 2, 3am", dec, at(2, 3, 1));
    }
    #[test]
    fn a_bad_connection_gets_three_tries_and_the_rest_waits_for_you() {
        let n = at(2, 12, 0); assert_eq!(when("API Error: 529 Overloaded", 0, n), Some(at(2, 12, 2).timestamp_millis())); assert_eq!(when("API Error: Connection error.", 2, n), Some(at(2, 12, 30).timestamp_millis())); assert_eq!(when("API Error: 500", 3, n), None);
        for e in ["Not logged in · Please run /login", "error_max_turns", "You stopped it", "That folder isn’t there", "git said no", "the word limit of the title is 60", "Invalid API key"] { assert_eq!(when(e, 0, n), None, "{e}"); }
        assert_eq!(clock(at(2, 18, 31).timestamp_millis(), n), "at 18:31"); assert_eq!(clock(at(3, 3, 1).timestamp_millis(), n), "on Sun 3 Jan, 03:01");
    }
}
