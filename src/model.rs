use anyhow::{Result, bail, ensure};
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Utc, Weekday};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
pub type Date = NaiveDate;
pub type Time = NaiveDateTime;
pub fn now() -> Time {
    Utc::now().naive_utc() + Duration::hours(8)
}
pub fn stamp(t: Time) -> i64 {
    t.and_utc().timestamp() - 28800
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Holiday {
    pub date: Date,
    pub name: String,
    #[serde(rename = "isOffDay")]
    pub off: bool,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Year {
    pub year: i32,
    pub days: Vec<Holiday>,
}
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Calendar {
    pub years: BTreeMap<i32, Year>,
    pub overrides: BTreeMap<Date, bool>,
    pub updated: Option<i64>,
    pub error: Option<String>,
}
impl Calendar {
    pub fn import(&mut self, y: Year) -> Result<()> {
        let mut seen = BTreeSet::new();
        ensure!(
            (2000..=2100).contains(&y.year)
                && !y.days.is_empty()
                && y.days
                    .iter()
                    .all(|d| d.date.year() == y.year && seen.insert(d.date) && d.name.len() <= 100),
            "日历年份、日期或节日名无效，或存在重复日期"
        );
        self.years.insert(y.year, y);
        Ok(())
    }
    pub fn bundled() -> Self {
        let mut c = Self::default();
        for json in [
            include_str!("../resources/holidays/2025.json"),
            include_str!("../resources/holidays/2026.json"),
            include_str!("../resources/holidays/2027.json"),
        ] {
            c.import(serde_json::from_str(json).expect("calendar schema"))
                .expect("bundled calendar");
        }
        c
    }
    pub fn day(&self, date: Date) -> Day {
        let year = self.years.get(&date.year());
        let holiday = year.and_then(|y| y.days.iter().find(|d| d.date == date));
        let manual = self.overrides.get(&date).copied();
        let weekend = matches!(date.weekday(), Weekday::Sat | Weekday::Sun);
        let default = holiday.map(|v| v.off).unwrap_or(weekend);
        Day {
            date,
            off: manual.unwrap_or(default),
            manual,
            default,
            missing: year.is_none(),
            label: holiday
                .map(|d| format!("{}{}", d.name, if d.off { "" } else { "补班" }))
                .unwrap_or_else(|| {
                    if weekend {
                        "周末".into()
                    } else {
                        "工作日".into()
                    }
                }),
        }
    }
}
#[derive(Serialize, Clone)]
pub struct Day {
    pub date: Date,
    pub off: bool,
    pub default: bool,
    pub manual: Option<bool>,
    pub missing: bool,
    pub label: String,
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub struct Limit {
    pub down: Option<u64>,
    pub up: Option<u64>,
}
impl Limit {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.down.is_some() || self.up.is_some(),
            "至少需要限制一个方向"
        );
        for bps in [self.down, self.up].into_iter().flatten() {
            ensure!(
                (8000..=10_000_000_000).contains(&bps) && bps % 1000 == 0,
                "限速需在 8 Kbps 至 10 Gbps 之间，精度为 1 Kbps"
            );
        }
        Ok(())
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Stage {
    pub at: String,
    #[serde(flatten)]
    pub limit: Limit,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Plan {
    pub stages: Vec<Stage>,
    pub end: String,
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Anchor {
    Wake,
    Start,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Rule {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub enabled: bool,
    pub anchor: Anchor,
    pub work: Option<Plan>,
    pub off: Option<Plan>,
    pub same: bool,
}
#[derive(Clone, Serialize)]
pub struct Point {
    pub time: i64,
    #[serde(flatten)]
    pub limit: Limit,
}
#[derive(Clone, Serialize)]
pub struct Window {
    pub day: Day,
    pub stages: Vec<Point>,
    pub end: i64,
}
impl Window {
    pub fn at(&self, ts: i64) -> Option<&Point> {
        if ts >= self.end {
            return None;
        }
        self.stages.iter().rev().find(|s| s.time <= ts)
    }
}
fn minutes(s: &str) -> Result<i64> {
    use chrono::Timelike;
    ensure!(s.len() == 5, "时间必须为 HH:mm");
    let t = NaiveTime::parse_from_str(s, "%H:%M").map_err(|_| anyhow::anyhow!("时间无效"))?;
    Ok(t.num_seconds_from_midnight() as i64 / 60)
}
impl Plan {
    // Offsets are minutes from midnight on the calendar day that selects this plan.
    fn layout(&self, anchor: &Anchor) -> Result<(Vec<i64>, i64)> {
        ensure!(
            (1..=24).contains(&self.stages.len()),
            "每套计划需要 1 到 24 个阶段"
        );
        let first = minutes(&self.stages[0].at)?;
        let mut times = vec![];
        for s in &self.stages {
            s.limit.validate()?;
            let raw = minutes(&s.at)?;
            let time = if raw < first { raw + 1440 } else { raw };
            ensure!(
                times.last().is_none_or(|last| time > *last),
                "请按先后顺序填写阶段，不能重复或跨越多天"
            );
            times.push(time);
        }
        let raw = minutes(&self.end)?;
        let mut end = if raw < first { raw + 1440 } else { raw };
        ensure!(
            end > *times.last().unwrap() && end - first < 1440,
            "解除时间应晚于最后一个阶段，且整段不足 24 小时"
        );
        if end >= 1440 && *anchor == Anchor::Wake {
            end -= 1440;
            for t in &mut times {
                *t -= 1440;
            }
        }
        Ok((times, end))
    }
}
impl Rule {
    pub fn validate(&self) -> Result<()> {
        label(&self.name)?;
        ensure!(self.description.len() <= 900, "描述太长");
        if self.same
            && let Some(off) = &self.off
        {
            off.layout(&self.anchor)?;
        }
        let mut earliest = 1440;
        let mut latest = -1440;
        for plan in [&self.work, if self.same { &self.work } else { &self.off }]
            .into_iter()
            .flatten()
        {
            let (ts, end) = plan.layout(&self.anchor)?;
            earliest = earliest.min(ts[0]);
            latest = latest.max(end);
        }
        ensure!(latest != -1440, "请至少设置一个生效的日期类型");
        ensure!(
            latest - earliest <= 1440,
            "两套计划在相邻日期有重叠，请调整开始或解除时间"
        );
        Ok(())
    }
    pub fn window(&self, day: Day) -> Option<Window> {
        let plan = if day.off && !self.same {
            &self.off
        } else {
            &self.work
        }
        .as_ref()?;
        let (times, end) = plan.layout(&self.anchor).ok()?;
        let base = stamp(day.date.and_hms_opt(0, 0, 0)?);
        Some(Window {
            day,
            stages: plan
                .stages
                .iter()
                .zip(times)
                .map(|(s, t)| Point {
                    time: base + t * 60,
                    limit: s.limit.clone(),
                })
                .collect(),
            end: base + end * 60,
        })
    }
    pub fn timeline(&self, c: &Calendar, at: Time) -> Vec<Window> {
        (-2..=2)
            .filter_map(|i| self.window(c.day(at.date() + Duration::days(i))))
            .collect()
    }
    pub fn current_or_next(&self, c: &Calendar, at: Time) -> Option<Window> {
        if !self.enabled {
            return None;
        }
        (-1..=32)
            .filter_map(|i| self.window(c.day(at.date() + Duration::days(i))))
            .find(|w| w.end > stamp(at))
    }
}
pub fn label(s: &str) -> Result<()> {
    ensure!(
        !s.trim().is_empty() && s.chars().count() <= 48 && !s.contains(char::is_control),
        "名称需为 1 到 48 个字符"
    );
    Ok(())
}
pub fn mac_addr(s: &str) -> Result<String> {
    let m = s.trim().to_ascii_uppercase().replace('-', ":");
    if m.len() != 17
        || !m
            .split(':')
            .all(|v| v.len() == 2 && v.bytes().all(|b| b.is_ascii_hexdigit()))
        || m == "00:00:00:00:00:00"
        || u8::from_str_radix(&m[..2], 16)? & 1 != 0
    {
        bail!("请输入有效的单播 MAC 地址")
    }
    Ok(m)
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub router: String,
    pub mac: String,
    pub icon: String,
    pub rule: Option<String>,
    #[serde(default)]
    pub pass: Option<i64>,
}
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Router {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub interface: String,
    pub fingerprint: String,
    pub auth: String,
}
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub revision: u64,
    pub rules: Vec<Rule>,
    pub devices: Vec<Device>,
    pub routers: Vec<Router>,
    pub calendar: Calendar,
    pub auto_update: bool,
}
impl Config {
    pub fn trim_passes(&mut self, t: Time) {
        let ts = stamp(t);
        for d in &mut self.devices {
            if let Some(end) = d.pass {
                d.pass = d
                    .rule
                    .as_ref()
                    .and_then(|id| self.rules.iter().find(|r| &r.id == id))
                    .and_then(|r| r.current_or_next(&self.calendar, t))
                    .filter(|w| end > ts && w.at(ts).is_some())
                    .map(|w| w.end.min(end));
            }
        }
    }
    pub fn window(&self, d: &Device, t: Time) -> Option<Window> {
        self.rules
            .iter()
            .find(|r| Some(&r.id) == d.rule.as_ref())?
            .current_or_next(&self.calendar, t)
    }
    pub fn desired(&self, d: &Device, t: Time) -> Option<Limit> {
        let ts = stamp(t);
        if d.pass.is_some_and(|end| end > ts) {
            return None;
        }
        self.window(d, t)?.at(ts).map(|s| s.limit.clone())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn rule() -> Rule {
        serde_json::from_value(json!({"id":"1","name":"工作","description":"","enabled":true,"same":false,"anchor":"wake","work":{"stages":[{"at":"23:30","down":1600000},{"at":"01:00","down":160000}],"end":"09:00"},"off":null})).unwrap()
    }
    fn time(s: &str) -> Time {
        Time::parse_from_str(s, "%F %R").unwrap()
    }
    #[test]
    fn timeline_keeps_completed_and_upcoming_nights() {
        let c = Calendar::bundled();
        let mut r = rule();
        let t = time("2026-10-10 09:01");
        let windows = r.timeline(&c, t);
        assert!(
            windows
                .iter()
                .any(|w| w.end == stamp(time("2026-10-10 09:00")))
        );
        assert!(
            windows
                .iter()
                .any(|w| w.stages[0].time == stamp(time("2026-10-11 23:30")))
        );
        assert!(
            !windows
                .iter()
                .any(|w| w.stages[0].time == stamp(time("2026-10-10 23:30")))
        );
        r.anchor = Anchor::Start;
        let windows = r.timeline(&c, time("2026-10-11 00:10"));
        assert!(
            windows
                .iter()
                .any(|w| w.end == stamp(time("2026-10-10 09:00")))
        );
    }
    #[test]
    fn makeup_weekend() {
        let c = Calendar::bundled();
        let r = rule();
        r.validate().unwrap();
        for (s, b) in [
            ("2026-10-09 23:29", None),
            ("2026-10-09 23:30", Some(1600000)),
            ("2026-10-10 00:59", Some(1600000)),
            ("2026-10-10 01:00", Some(160000)),
            ("2026-10-10 09:00", None),
            ("2026-10-10 23:30", None),
            ("2026-09-30 23:40", None),
        ] {
            let t = time(s);
            assert_eq!(
                r.current_or_next(&c, t)
                    .unwrap()
                    .at(stamp(t))
                    .and_then(|v| v.limit.down),
                b,
                "{s}"
            );
        }
    }
    #[test]
    fn start_and_override() {
        let mut c = Calendar::default();
        let mut r = rule();
        r.anchor = Anchor::Start;
        let t = time("2030-01-02 02:00");
        let prev = t.date() - Duration::days(1);
        c.overrides.insert(prev, false);
        c.overrides.insert(t.date(), true);
        assert!(r.current_or_next(&c, t).unwrap().at(stamp(t)).is_some());
        c.overrides.insert(prev, true);
        assert!(r.current_or_next(&c, t).unwrap().at(stamp(t)).is_none());
    }
    #[test]
    fn invalid_plan() {
        let mut r = rule();
        r.work.as_mut().unwrap().end = "00:40".into();
        assert!(r.validate().is_err());
        assert!(mac_addr("00:01:02:03:04:05;id").is_err());
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn cross_year_and_manual_override() {
        let mut c = Calendar::bundled();
        let d = "2027-01-01".parse().unwrap();
        let r:Rule=serde_json::from_value(json!({"id":"a","name":"节日","enabled":true,"anchor":"wake","same":false,"work":null,"off":{"stages":[{"at":"23:30","up":80000}],"end":"01:30"}})).unwrap();
        let at: Time = "2026-12-31T23:45:00".parse().unwrap();
        let w = r.current_or_next(&c, at).unwrap();
        assert_eq!(w.day.date, d);
        assert_eq!(w.at(stamp(at)).unwrap().limit.up, Some(80000));
        c.overrides.insert(d, false);
        assert!(r.current_or_next(&c, at).unwrap().at(stamp(at)).is_none());
        c.overrides.remove(&d);
        assert!(c.day(d).off);
        let unknown = c.day("2030-01-05".parse().unwrap());
        assert!(unknown.missing && unknown.off);
    }
    #[test]
    fn reject_overlaps_and_unsupported_speeds() {
        let mut r: Rule = serde_json::from_value(
            json!({"id":"a","name":"测试","enabled":true,"anchor":"wake","same":false,
          "work":{"stages":[{"at":"18:00","down":8000}],"end":"23:00"},
          "off":{"stages":[{"at":"22:00","up":80000}],"end":"01:30"}}),
        )
        .unwrap();
        assert!(r.validate().is_err());
        r.work.as_mut().unwrap().end = "22:00".into();
        assert!(r.validate().is_ok());
        for v in [None, Some(7999), Some(8100), Some(10_000_001_000)] {
            r.work.as_mut().unwrap().stages[0].limit.down = v;
            assert!(r.validate().is_err());
        }
    }
}
