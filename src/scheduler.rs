use crate::{
    adapters::{self, Targets},
    model::*,
    store::{App, LimitTest},
};
use anyhow::{Result, ensure};
use chrono::{Datelike, Duration as Days};
use std::collections::HashMap;
use tokio::time::{Duration, sleep, timeout};
fn target(c: &Config, id: &str, t: Time, tests: &HashMap<String, LimitTest>) -> (Targets, u64) {
    let mut limits = Targets::new();
    let ts = stamp(t);
    let mut ttl = 180;
    for d in c.devices.iter().filter(|d| d.router == id) {
        if let Some(test) = tests.get(&d.id).filter(|test| test.expires > ts) {
            ttl = ttl.min(test.expires - ts);
            limits.insert(d.mac.clone(), test.limit.clone());
            continue;
        }
        if d.pass.is_some_and(|end| end > ts) {
            continue;
        }
        if let Some(w) = c.window(d, t)
            && let Some(point) = w.at(ts)
        {
            ttl = ttl.min(w.end - ts);
            limits.insert(d.mac.clone(), point.limit.clone());
        }
    }
    (limits, ttl as u64)
}
pub async fn run(app: App) {
    loop {
        {
            let t = now();
            let ts = stamp(t);
            let mut db = app.lock();
            db.limit_tests.retain(|_, test| test.expires > ts);
            for r in db.data.cfg.routers.clone() {
                let (limits, ttl) = target(&db.data.cfg, &r.id, t, &db.limit_tests);
                let testing = db
                    .data
                    .cfg
                    .devices
                    .iter()
                    .any(|d| d.router == r.id && db.limit_tests.contains_key(&d.id));
                let secret = db.data.secrets[&r.id].clone();
                let status = db.status.entry(r.id.clone()).or_default();
                if status.busy
                    || (status.tried == limits && status.next > ts && status.checked <= ts)
                {
                    continue;
                }
                status.busy = true;
                status.tried = limits.clone();
                let app = app.clone();
                tokio::spawn(async move {
                    let result: Result<_> = async {
                        let adapter = adapters::resolve(&r.kind)?;
                        timeout(
                            Duration::from_secs(75),
                            adapter.inspect(&r, &secret, Some((&limits, ttl))),
                        )
                        .await?
                    }
                    .await;
                    let mut db = app.lock();
                    let checked = stamp(now());
                    let mut events = Vec::new();
                    let devices = db.data.cfg.devices.clone();
                    let Some(s) = db.status.get_mut(&r.id) else {
                        return;
                    };
                    s.busy = false;
                    s.checked = checked;
                    match result {
                        Ok(report) => {
                            if s.error.take().is_some() || !s.initialized {
                                events.push((
                                    "ok",
                                    r.name.clone(),
                                    "连接正常，已核对限速状态".to_owned(),
                                ));
                            }
                            for (mac, limit) in &limits {
                                if s.applied.get(mac) != Some(limit) {
                                    let fmt = |v: Option<u64>| {
                                        v.map(|n| format!("{} Kbps", n / 1000))
                                            .unwrap_or_else(|| "不限".into())
                                    };
                                    events.push((
                                        "ok",
                                        devices
                                            .iter()
                                            .find(|d| d.router == r.id && d.mac == *mac)
                                            .map(|d| d.name.clone())
                                            .unwrap_or_else(|| mac.clone()),
                                        format!(
                                            "已下发限速规则 ↓ {}  ↑ {}",
                                            fmt(limit.down),
                                            fmt(limit.up)
                                        ),
                                    ));
                                }
                            }
                            for mac in s.applied.keys().filter(|m| !limits.contains_key(*m)) {
                                events.push((
                                    "ok",
                                    devices
                                        .iter()
                                        .find(|d| d.router == r.id && d.mac == *mac)
                                        .map(|d| d.name.clone())
                                        .unwrap_or_else(|| mac.clone()),
                                    "已撤销本轮限速".into(),
                                ));
                            }
                            s.report = report;
                            s.failures = 0;
                            s.applied = limits;
                            s.synced = checked;
                            s.initialized = true;
                            s.next = if s.applied.is_empty() {
                                checked + 60
                            } else {
                                let interval = if testing { 25 } else { 45 };
                                (checked + interval).min(ts + ttl as i64)
                            };
                        }
                        Err(e) => {
                            let msg = format!("{e:#}");
                            if s.error.as_ref() != Some(&msg) {
                                events.push(("error", r.name.clone(), msg.clone()));
                            }
                            s.error = Some(msg);
                            s.failures = (s.failures + 1).min(5);
                            s.next = checked + (1_i64 << s.failures).min(30);
                        }
                    }
                    for (kind, name, text) in events {
                        db.log(kind, &name, &text);
                    }
                    // A dialog may have closed while this router was busy.
                    app.notify.notify_one();
                });
            }
        }
        tokio::select! {_=sleep(Duration::from_secs(1))=>{},_=app.notify.notified()=>{}}
    }
}
pub async fn download(app: &App) -> Result<()> {
    let year = now().year();
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()?;
    let mut updates = vec![];
    for y in [year, year + 1] {
        let response = client
            .get(format!(
                "https://raw.githubusercontent.com/NateScarlet/holiday-cn/master/{y}.json"
            ))
            .send()
            .await?;
        if response.status() == reqwest::StatusCode::NOT_FOUND && y > year {
            continue;
        }
        let bytes = response.error_for_status()?.bytes().await?;
        ensure!(bytes.len() < 500_000, "日历过大");
        let data: Year = serde_json::from_slice(&bytes)?;
        ensure!(data.year == y, "日历年份错误");
        updates.push(data);
    }
    let mut db = app.lock();
    let mut d = db.data.clone();
    for y in updates {
        d.cfg.calendar.import(y)?;
    }
    d.cfg.calendar.updated = Some(stamp(now()));
    d.cfg.calendar.error = None;
    db.persist(d)?;
    db.log("info", "日历", "已同步当前已发布的年度日历");
    app.notify.notify_one();
    Ok(())
}
pub async fn update(app: &App) -> Result<()> {
    let result = download(app).await;
    if let Err(e) = &result {
        let mut db = app.lock();
        let mut d = db.data.clone();
        let msg = format!("更新失败，已保留本地日历。{e}");
        d.cfg.calendar.error = Some(msg.clone());
        db.log("error", "日历", &msg);
        db.persist(d)?;
    }
    result
}
pub async fn calendar_job(app: App) {
    let mut attempted = None;
    loop {
        let today = now().date();
        let need = {
            let db = app.lock();
            let c = &db.data.cfg;
            c.auto_update
                && attempted != Some(today)
                && c.calendar
                    .updated
                    .is_none_or(|s| s < stamp(today.and_hms_opt(0, 0, 0).unwrap() - Days::days(6)))
        };
        if need {
            attempted = Some(today);
            let _ = update(&app).await;
        }
        sleep(Duration::from_secs(3600)).await;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn skip_intermediate_stage_after_pass() {
        let c:Config=serde_json::from_value(serde_json::json!({"rules":[{"id":"r","name":"test","enabled":true,"work":{"stages":[{"at":"00:00","down":1600000},{"at":"01:00","down":160000}],"end":"09:00"},"off":null,"same":true,"anchor":"wake"}],"devices":[{"id":"d","router":"a","name":"device","mac":"m","rule":"r","icon":"phone","pass":stamp("2026-10-12T01:15:00".parse().unwrap())}]})).unwrap();
        let at = |s: &str| target(&c, "a", s.parse().unwrap(), &HashMap::new());
        assert!(at("2026-10-12T01:14:59").0.is_empty());
        assert_eq!(at("2026-10-12T01:15:00").0["m"].down, Some(160000));
        assert_eq!(at("2026-10-12T08:59:00").1, 60);
        assert!(at("2026-10-12T09:00:00").0.is_empty());
    }
    #[test]
    fn test_overrides_pass_and_expires_into_current_stage() {
        let t: Time = "2026-10-12T00:59:30".parse().unwrap();
        let c:Config=serde_json::from_value(serde_json::json!({
            "rules":[{"id":"r","name":"test","enabled":true,"work":{"stages":[{"at":"00:00","down":1600000},{"at":"01:00","down":160000}],"end":"09:00"},"off":null,"same":true,"anchor":"wake"}],
            "devices":[{"id":"d","router":"a","name":"device","mac":"m","rule":"r","icon":"phone","pass": stamp(t)+20}]
        })).unwrap();
        let tests = HashMap::from([(
            "d".into(),
            LimitTest {
                token: "token".into(),
                limit: Limit {
                    down: None,
                    up: Some(8000),
                },
                expires: stamp(t) + 60,
            },
        )]);
        let (active, ttl) = target(&c, "a", t, &tests);
        assert_eq!(active["m"].up, Some(8000));
        assert_eq!(ttl, 60);
        assert!(target(&c, "a", t, &HashMap::new()).0.is_empty());
        let (restored, _) = target(&c, "a", t + Days::seconds(60), &tests);
        assert_eq!(restored["m"].down, Some(160000));
    }
}
