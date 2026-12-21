use crate::{adapters, model::*, random_id, scheduler, store::*};
use anyhow::{Context, Result, bail, ensure};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::{Datelike, Duration};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tokio::time::timeout;

fn cookie(h: &HeaderMap) -> String {
    h.get("cookie")
        .and_then(|s| s.to_str().ok())
        .unwrap_or_default()
        .split(';')
        .find_map(|s| s.trim().strip_prefix("gs_sid="))
        .unwrap_or_default()
        .into()
}
fn value<T: DeserializeOwned>(q: &Value, k: &str) -> Result<T> {
    serde_json::from_value(q[k].clone()).with_context(|| format!("参数格式错误 {k}"))
}
fn strval<'a>(q: &'a Value, k: &str) -> &'a str {
    q[k].as_str().unwrap_or_default()
}
fn state(app: &App) -> Value {
    let t = now();
    let ts = stamp(t);
    let db = app.lock();
    let c = &db.data.cfg;
    // A scrolling day can intersect yesterday and tomorrow. A cross-midnight
    // plan may be selected by the date on either side of that interval.
    let timelines: std::collections::BTreeMap<_, _> = c
        .rules
        .iter()
        .filter(|r| r.enabled && c.devices.iter().any(|d| d.rule.as_ref() == Some(&r.id)))
        .map(|r| (&r.id, r.timeline(&c.calendar, t)))
        .collect();
    let devices: Vec<_> = c
        .devices
        .iter()
        .map(|d| {
            let w = c.window(d, t);
            let test = db.limit_tests.get(&d.id).filter(|test| test.expires > ts);
            let limit = test
                .map(|test| test.limit.clone())
                .or_else(|| c.desired(d, t));
            let pass = d.pass.filter(|p| *p > ts && test.is_none());
            json!({"data":d,"window":w,"desired":limit,"pass":pass,"testing":test.is_some()})
        })
        .collect();
    json!({
        "revision": c.revision, "routers": c.routers, "rules": c.rules,
        "devices": devices, "timelines": timelines, "status": db.status,
        "now": ts, "date": t.date(), "today": c.calendar.day(t.date()),
        "tomorrow": c.calendar.day(t.date()+Duration::days(1)),
        "years": c.calendar.years.keys().collect::<Vec<_>>(),
        "auto_update": c.auto_update, "updated": c.calendar.updated, "error": c.calendar.error
    })
}
pub async fn get(State(app): State<App>, headers: HeaderMap) -> Json<Value> {
    let (initialized, authed) = {
        let mut db = app.lock();
        (db.password.is_some(), db.auth(&cookie(&headers)))
    };
    if authed {
        Json(state(&app))
    } else {
        Json(json!({"initialized":initialized,"auth":false}))
    }
}
fn changed(db: &Inner, q: &Value) -> Result<()> {
    if let Some(v) = q["revision"].as_u64() {
        ensure!(v == db.data.cfg.revision, "配置已更改，请重新打开后再保存");
    }
    Ok(())
}
fn validate_date(d: Date) -> Result<()> {
    ensure!(
        (2000..=2100).contains(&d.year()),
        "请选择 2000 至 2100 年间的日期"
    );
    Ok(())
}
fn session_response(token: &str) -> Response {
    let age = if token.is_empty() { 0 } else { 43200 };
    let secure = if std::env::var_os("GS_SECURE_COOKIE").is_some() {
        "; Secure"
    } else {
        ""
    };
    (
        [(
            "set-cookie",
            format!("gs_sid={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={age}{secure}"),
        )],
        Json(json!({"ok":true})),
    )
        .into_response()
}
async fn credentials(app: &App, q: &Value, op: &str) -> Result<Response> {
    let ts = stamp(now());
    let old = {
        let mut db = app.lock();
        db.failures.retain(|t| *t > ts - 60);
        ensure!(db.failures.len() < 8, "尝试过于频繁，请一分钟后再试");
        ensure!(
            (op == "setup") == db.password.is_none(),
            "管理员状态已变更，请刷新"
        );
        db.failures.push(ts);
        db.password.clone()
    };
    let password = strval(q, "password").to_owned();
    let new = strval(q, "new").to_owned();
    check_password(&password)?;
    let prev = old.clone();
    let result = tokio::task::spawn_blocking(move || -> Result<Option<String>> {
        match prev {
            None => Ok(Some(hash_password(&password)?)),
            Some(h) => {
                ensure!(verify_password(&password, &h), "密码错误");
                if !new.is_empty() {
                    Ok(Some(hash_password(&new)?))
                } else {
                    Ok(None)
                }
            }
        }
    })
    .await??;
    let mut db = app.lock();
    ensure!(db.password == old, "密码已变更，请重新登录");
    if let Some(h) = result {
        ensure!(op != "login", "请通过设置修改密码");
        db.password(h)?;
        db.log("info", "账户", "已设置管理员密码");
    }
    db.failures.clear();
    let id = random_id();
    db.sessions.insert(id.clone(), ts + 43200);
    Ok(session_response(&id))
}
pub async fn post(State(app): State<App>, headers: HeaderMap, Json(q): Json<Value>) -> Response {
    if headers.get("x-good-sleep").and_then(|v| v.to_str().ok()) != Some("1") {
        return StatusCode::FORBIDDEN.into_response();
    }
    let token = cookie(&headers);
    let op = strval(&q, "op");
    if !matches!(op, "login" | "setup") && !app.lock().auth(&token) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"error":"登录已过期"})),
        )
            .into_response();
    }
    let result = match op {
        "login" | "setup" | "password" => credentials(&app, &q, op).await,
        "logout" => {
            app.lock().sessions.remove(&token);
            Ok(session_response(""))
        }
        _ => action(app, &q, op).await.map(|v| Json(v).into_response()),
    };
    result.unwrap_or_else(|e| {
        (
            StatusCode::BAD_REQUEST,
            Json(json!({"error":format!("{e:#}")})),
        )
            .into_response()
    })
}
const TEST_LEASE: i64 = 60;

fn limit_test(app: &App, q: &Value, op: &str, ts: i64) -> Result<Value> {
    let id = strval(q, "id");
    let mut db = app.lock();
    let expires = ts + TEST_LEASE;
    if op == "test_start" {
        changed(&db, q)?;
        let dev = db
            .data
            .cfg
            .devices
            .iter()
            .find(|d| d.id == id)
            .context("终端不存在")?;
        ensure!(
            db.limit_tests.get(id).is_none_or(|test| test.expires <= ts),
            "该终端正在其他窗口测试"
        );
        let limit: Limit = value(q, "limit")?;
        limit.validate()?;
        if let Some(st) = db
            .status
            .get(&dev.router)
            .filter(|s| !s.report.version.is_empty())
        {
            if let Some(port) = st.report.ports.get(&dev.mac)
                && let Some(router) = db.data.cfg.routers.iter().find(|r| r.id == dev.router)
            {
                ensure!(
                    port == &router.interface,
                    "终端接在 {port}，当前限速接口为 {}。请核对路由器的 LAN 实际接口。",
                    router.interface
                );
            }
            ensure!(
                limit.down.is_none() || st.report.download,
                "此接口不支持下载限速"
            );
            ensure!(
                limit.up.is_none() || st.report.upload,
                "此接口不支持上传限速"
            );
        }
        let token = random_id();
        db.limit_tests.insert(
            id.to_owned(),
            LimitTest {
                token: token.clone(),
                limit,
                expires,
            },
        );
        app.notify.notify_one();
        return Ok(json!({"token":token}));
    }
    // A stale tab cannot renew or release a newer test. Cleanup must still
    // work after unrelated configuration edits changed the revision.
    let test = db
        .limit_tests
        .get_mut(id)
        .filter(|t| t.token == strval(q, "token"));
    if op == "test_renew" {
        test.filter(|t| t.expires > ts)
            .context("测试已结束，请重新开始")?
            .expires = expires;
    } else if test.is_some() {
        db.limit_tests.remove(id);
        app.notify.notify_one();
    }
    Ok(json!({}))
}

async fn action(app: App, q: &Value, op: &str) -> Result<Value> {
    let id = strval(q, "id");
    let t = now();
    let ts = stamp(t);
    match op {
        "test_start" | "test_stop" | "test_renew" => return limit_test(&app, q, op, ts),
        "logs" => return app.lock().logs(q["before"].as_i64().unwrap_or(0)),
        "calendar" | "preview" => {
            let date: Date = value(q, "date")?;
            validate_date(date)?;
            let n = if op == "preview" { 7 } else { 42 };
            let rule = if op == "preview" {
                let r: Rule = value(q, "rule")?;
                r.validate()?;
                Some(r)
            } else {
                None
            };
            let db = app.lock();
            let c = &db.data.cfg;
            let rules: Vec<_> = match &rule {
                Some(draft) => vec![draft],
                None => c.rules.iter().filter(|r| r.enabled).collect(),
            };
            let counts: Vec<_> = rules
                .iter()
                .map(|r| {
                    c.devices
                        .iter()
                        .filter(|d| d.rule.as_ref() == Some(&r.id))
                        .count()
                })
                .collect();
            let mut entries = Vec::new();
            for i in 0..n {
                let day = c.calendar.day(date + Duration::days(i));
                let plans: Vec<_> = rules
                    .iter()
                    .zip(&counts)
                    .filter_map(|(r, count)| {
                        let window = r.window(day.clone())?;
                        Some(json!({"name":r.name,"window":window,"count":count}))
                    })
                    .collect();
                entries.push(json!({"day":day,"plans":plans}));
            }
            return Ok(Value::Array(entries));
        }
        "update" => {
            scheduler::update(&app).await?;
            return Ok(json!({}));
        }
        "fingerprint" => {
            let r: Router = value(q, "router")?;
            ensure!(r.kind == "openwrt", "请选择 OpenWrt");
            return Ok(json!({"fingerprint":adapters::fingerprint(&r).await?}));
        }
        "inspect" | "router" | "router_interface" => {
            // Never send a saved credential to a client-supplied address.
            let (mut r, secret, revision) = if op == "router_interface" {
                let db = app.lock();
                changed(&db, q)?;
                let mut saved = db
                    .data
                    .cfg
                    .routers
                    .iter()
                    .find(|r| r.id == id)
                    .context("路由器不存在")?
                    .clone();
                saved.interface = value(q, "interface")?;
                (saved, db.data.secrets[id].clone(), db.data.cfg.revision)
            } else {
                (
                    value(q, "router")?,
                    strval(q, "secret").to_owned(),
                    app.lock().data.cfg.revision,
                )
            };
            ensure!(r.kind == "openwrt", "请选择 OpenWrt");
            label(&r.name)?;
            ensure!(
                !secret.is_empty() && secret.len() <= 32768,
                "请填写 SSH 凭据"
            );
            let creating = r.id.is_empty();
            if creating {
                r.id = random_id()
            }
            let report = timeout(
                std::time::Duration::from_secs(60),
                adapters::resolve(&r.kind)?.inspect(&r, &secret, None),
            )
            .await
            .context("检测超时")??;
            if op == "inspect" {
                return Ok(json!({"report":report}));
            }
            let mut db = app.lock();
            changed(&db, q)?;
            ensure!(
                db.data.cfg.revision == revision,
                "配置已更改，请重新打开后再保存"
            );
            save_router(&mut db, r, secret, report, creating)?;
            app.notify.notify_one();
            return Ok(json!({}));
        }
        "refresh" => {
            let mut db = app.lock();
            if let Some(s) = db.status.get_mut(id) {
                s.next = 0;
            }
            app.notify.notify_one();
            return Ok(json!({}));
        }
        "export" => {
            let data = app.lock().data.clone();
            let pwd = strval(q, "password").to_owned();
            let file = tokio::task::spawn_blocking(move || export(&data, &pwd)).await??;
            return Ok(json!({"file":file}));
        }
        "restore" => {
            let text = strval(q, "file").to_string();
            let pwd = strval(q, "password").to_owned();
            let data = tokio::task::spawn_blocking(move || import(&text, &pwd)).await??;
            let mut db = app.lock();
            changed(&db, q)?;
            ensure!(
                db.data.cfg.routers.is_empty() && db.data.cfg.rules.is_empty(),
                "为保护现有配置，仅可在空实例中恢复备份"
            );
            db.save(data)?;
            db.log("info", "系统", "已恢复加密备份");
            app.notify.notify_one();
            return Ok(json!({}));
        }
        _ => {}
    }
    let mut db = app.lock();
    changed(&db, q)?;
    let mut data = db.data.clone();
    let c = &mut data.cfg;
    let message = match op {
        "rule" => {
            let mut r: Rule = value(q, "rule")?;
            r.validate()?;
            if r.id.is_empty() {
                r.id = random_id();
            } else {
                ensure!(c.rules.iter().any(|v| v.id == r.id), "规则不存在");
            }
            let selected: Option<Vec<String>> = value(q, "devices")?;
            if let Some(ids) = selected {
                for d in &mut c.devices {
                    let old = d.rule.clone();
                    if ids.contains(&d.id) {
                        d.rule = Some(r.id.clone())
                    } else if d.rule.as_ref() == Some(&r.id) {
                        d.rule = None
                    }
                    if old != d.rule {
                        d.pass = None;
                    }
                }
            }
            let msg = format!("保存规则「{}」", r.name);
            for dev in c.devices.iter().filter(|d| d.rule.as_ref() == Some(&r.id)) {
                validate_binding(&db, dev, &r)?;
            }
            c.rules.retain(|v| v.id != r.id);
            c.rules.push(r);
            msg
        }
        "device" => {
            let mut dev: Device = value(q, "device")?;
            dev.mac = mac_addr(&dev.mac)?;
            dev.pass = None;
            if dev.id.is_empty() {
                dev.id = random_id()
            } else {
                let old = c
                    .devices
                    .iter()
                    .find(|d| d.id == dev.id)
                    .context("终端不存在")?;
                ensure!(
                    (old.mac == dev.mac && old.router == dev.router)
                        || !db.limit_tests.contains_key(&dev.id),
                    "请先结束限速测试再更换终端"
                );
                if old.rule == dev.rule && old.mac == dev.mac && old.router == dev.router {
                    dev.pass = old.pass;
                }
            }
            if let Some(rule) = c.rules.iter().find(|r| Some(&r.id) == dev.rule.as_ref()) {
                validate_binding(&db, &dev, rule)?;
            }
            let msg = format!("保存终端「{}」", dev.name);
            c.devices.retain(|d| d.id != dev.id);
            c.devices.push(dev);
            msg
        }
        "pass" => {
            ensure!(!db.limit_tests.contains_key(id), "请先结束限速测试");
            let mins: i64 = value(q, "minutes")?;
            ensure!(matches!(mins, 30 | 60), "只可放行 30 或 60 分钟");
            let dev = c
                .devices
                .iter()
                .find(|v| v.id == id)
                .context("终端不存在")?;
            ensure!(dev.pass.is_none_or(|v| v <= ts), "已有放行正在生效");
            let w = c.window(dev, t).context("当前无限速")?;
            ensure!(
                w.at(ts).is_some()
                    && db
                        .status
                        .get(&dev.router)
                        .is_some_and(|s| s.error.is_none() && s.applied.contains_key(&dev.mac)),
                "当前没有已生效的限速"
            );
            let msg = format!("「{}」临时放行 {} 分钟，最晚至本次计划结束", dev.name, mins);
            c.devices.iter_mut().find(|d| d.id == id).unwrap().pass =
                Some(w.end.min(ts + mins * 60));
            msg
        }
        "delete" => match strval(q, "kind") {
            "router" => {
                ensure!(
                    !c.devices.iter().any(|d| d.router == id),
                    "请先移除这台路由器下的终端"
                );
                can_remove(&db, id)?;
                c.routers.retain(|r| r.id != id);
                data.secrets.remove(id);
                "移除路由器".into()
            }
            "rule" => {
                ensure!(
                    !c.devices.iter().any(|d| d.rule.as_deref() == Some(id)),
                    "请先解除规则关联"
                );
                c.rules.retain(|r| r.id != id);
                "删除规则".into()
            }
            "device" => {
                c.devices.retain(|d| d.id != id);
                "移除终端".into()
            }
            _ => bail!("删除类型无效"),
        },
        "override" => {
            let date: Date = value(q, "date")?;
            validate_date(date)?;
            match value::<Option<bool>>(q, "off")? {
                Some(off) => {
                    c.calendar.overrides.insert(date, off);
                }
                None => {
                    c.calendar.overrides.remove(&date);
                }
            }
            format!("修正 {date} 的作息日历")
        }
        "year" => {
            c.calendar.import(value(q, "year")?)?;
            "导入年度日历".into()
        }
        "settings" => {
            c.auto_update = value(q, "auto_update")?;
            "保存日历设置".into()
        }
        "demo" => {
            ensure!(
                !c.routers.iter().any(|r| r.kind == "mock"),
                "已有模拟路由器"
            );
            let r = Router {
                id: random_id(),
                name: "体验网络".into(),
                kind: "mock".into(),
                interface: "eth0".into(),
                ..Default::default()
            };
            let rid = random_id();
            let plan = |a: &str, b: &str, e: &str| Plan {
                stages: vec![
                    Stage {
                        at: a.into(),
                        limit: Limit {
                            down: Some(1_600_000),
                            up: None,
                        },
                    },
                    Stage {
                        at: b.into(),
                        limit: Limit {
                            down: Some(160000),
                            up: None,
                        },
                    },
                ],
                end: e.into(),
            };
            c.rules.push(Rule {
                id: rid.clone(),
                name: "日常作息 · 示例".into(),
                description: "仅关联模拟设备".into(),
                enabled: true,
                anchor: Anchor::Wake,
                work: Some(plan("00:00", "01:00", "09:00")),
                off: Some(plan("01:00", "02:30", "10:00")),
                same: false,
            });
            for (i, (name, icon)) in [
                ("我的 iPhone", "phone"),
                ("卧室 iPad", "tablet"),
                ("MacBook Pro", "laptop"),
            ]
            .iter()
            .enumerate()
            {
                c.devices.push(Device {
                    id: random_id(),
                    name: name.to_string(),
                    mac: format!("02:00:00:00:00:0{}", i + 1),
                    router: r.id.clone(),
                    icon: icon.to_string(),
                    rule: Some(rid.clone()),
                    pass: None,
                });
            }
            data.secrets.insert(r.id.clone(), String::new());
            c.routers.push(r);
            "添加体验网络".into()
        }
        _ => bail!("未知操作"),
    };
    db.save(data)?;
    if op == "delete" && strval(q, "kind") == "router" {
        db.status.remove(id);
    }
    if op == "delete" && strval(q, "kind") == "device" {
        db.limit_tests.remove(id);
    }
    db.log("info", "管理", &message);
    app.notify.notify_one();
    Ok(json!({}))
}
fn can_remove(db: &Inner, id: &str) -> Result<()> {
    ensure!(
        db.status
            .get(id)
            .is_none_or(|s| !s.busy && s.applied.is_empty()),
        "请等待限速清理和同步完成"
    );
    Ok(())
}

fn save_router(
    db: &mut Inner,
    r: Router,
    secret: String,
    report: adapters::Report,
    creating: bool,
) -> Result<()> {
    ensure!(
        !report.is_uplink(&r.interface),
        "{} 是外网出口，请选择终端接入的 LAN 接口",
        r.interface
    );
    ensure!(report.download, "接口不兼容：{}", report.missing.join("、"));
    let mut d = db.data.clone();
    let mut reset = true;
    if creating {
        d.cfg.routers.push(r.clone());
    } else {
        let old = d
            .cfg
            .routers
            .iter_mut()
            .find(|old| old.id == r.id)
            .context("路由器不存在")?;
        ensure!(old.kind == r.kind, "接入器类型不可更改");
        let different_host =
            (&old.host, old.port, &old.fingerprint) != (&r.host, r.port, &r.fingerprint);
        reset = different_host || old.interface != r.interface;
        if reset {
            for dev in d.cfg.devices.iter().filter(|dev| dev.router == r.id) {
                ensure!(
                    !different_host,
                    "更换路由器地址或主机身份前，请先移除原有终端"
                );
                ensure!(
                    !db.limit_tests.contains_key(&dev.id),
                    "请先结束「{}」的限速测试",
                    dev.name
                );
                if let Some(rule) = d
                    .cfg
                    .rules
                    .iter()
                    .find(|rule| Some(&rule.id) == dev.rule.as_ref())
                {
                    check_upload(&report, dev, rule)?;
                }
            }
            ensure!(
                db.status.get(&r.id).is_none_or(|s| s.applied.is_empty()),
                "原接口仍在限速，请先结束测试或暂停生效中的规则"
            );
            can_remove(db, &r.id)?;
        }
        *old = r.clone();
    }
    d.secrets.insert(r.id.clone(), secret);
    db.save(d)?;
    let st = db.status.entry(r.id).or_default();
    if reset {
        *st = Status::default();
    }
    st.report = report;
    st.next = 0;
    db.log(
        "info",
        &r.name,
        &format!("已验证并保存路由器，LAN 限速接口为 {}", r.interface),
    );
    Ok(())
}

fn validate_binding(db: &Inner, dev: &Device, rule: &Rule) -> Result<()> {
    if let Some(st) = db.status.get(&dev.router) {
        check_upload(&st.report, dev, rule)?;
    }
    Ok(())
}
fn check_upload(report: &adapters::Report, dev: &Device, rule: &Rule) -> Result<()> {
    if rule.enabled && !report.version.is_empty() && !report.upload {
        let needs_upload = rule
            .work
            .iter()
            .chain(rule.off.iter().filter(|_| !rule.same))
            .flat_map(|p| &p.stages)
            .any(|s| s.limit.up.is_some());
        ensure!(
            !needs_upload,
            "「{}」所在接口不支持上传限速，请检查路由器能力或清空上传速度",
            dev.name
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn interface_switch_keeps_bindings_and_checks_old_and_new_links() -> Result<()> {
        let dir = std::env::temp_dir().join(random_id());
        let app = App::new(&dir)?;
        action(app.clone(), &json!({}), "demo").await?;
        let mut db = app.lock();
        let mut r = db.data.cfg.routers[0].clone();
        let id = r.id.clone();
        let dev = db.data.cfg.devices[0].clone();
        let mut report = adapters::Report {
            version: "test".into(),
            download: true,
            upload: true,
            wan4: vec![adapters::Uplink {
                device: "eth1".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let save = |db: &mut Inner, r: &Router, report: &adapters::Report| {
            save_router(db, r.clone(), "test".into(), report.clone(), false)
        };
        r.interface = "eth1".into();
        assert!(save(&mut db, &r, &report).is_err());
        r.interface = "eth2".into();
        let mut other = r.clone();
        other.host = "192.168.1.2".into();
        assert!(save(&mut db, &other, &report).is_err());
        db.status.entry(id.clone()).or_default().busy = true;
        assert!(save(&mut db, &r, &report).is_err());
        let st = db.status.get_mut(&id).unwrap();
        st.busy = false;
        st.applied.insert(
            dev.mac,
            Limit {
                down: Some(80000),
                up: None,
            },
        );
        assert!(save(&mut db, &r, &report).is_err());
        db.status.clear();
        db.data.cfg.rules[0].work.as_mut().unwrap().stages[0]
            .limit
            .up = Some(16000);
        report.upload = false;
        assert!(save(&mut db, &r, &report).is_err());
        assert_eq!(db.data.cfg.routers[0].interface, "eth0");
        let devices = serde_json::to_value(&db.data.cfg.devices)?;
        report.upload = true;
        save(&mut db, &r, &report)?;
        drop(db);
        drop(app);
        let reopened = App::new(&dir)?;
        assert_eq!(reopened.lock().data.cfg.routers[0].interface, "eth2");
        assert_eq!(
            serde_json::to_value(&reopened.lock().data.cfg.devices)?,
            devices
        );
        drop(reopened);
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }
    #[tokio::test]
    async fn limit_test_lease_is_exclusive_and_does_not_edit_config() -> Result<()> {
        let dir = std::env::temp_dir().join(random_id());
        let app = App::new(&dir)?;
        action(app.clone(), &json!({}), "demo").await?;
        let snapshot = state(&app);
        let id = &snapshot["devices"][0]["data"]["id"];
        let ts = stamp(now());
        let start = json!({"id":id,"limit":{"down":80000}});
        {
            let mut db = app.lock();
            let dev = db.data.cfg.devices[0].clone();
            let report = &mut db.status.entry(dev.router).or_default().report;
            report.version = "mock".into();
            report.download = true;
            report.ports.insert(dev.mac, "eth2".into());
        }
        assert!(
            limit_test(&app, &start, "test_start", ts)
                .unwrap_err()
                .to_string()
                .contains("eth2")
        );
        app.lock().status.clear();
        for down in [None, Some(7999), Some(8100)] {
            let bad = json!({"id":id,"limit":{"down":down}});
            assert!(limit_test(&app, &bad, "test_start", ts).is_err());
        }
        let first = limit_test(&app, &start, "test_start", ts)?;
        assert!(limit_test(&app, &start, "test_start", ts).is_err());
        let active = state(&app);
        assert_eq!(active["devices"][0]["desired"]["down"], 80000);
        assert_eq!(active["devices"][1], snapshot["devices"][1]);
        let old = json!({"id":id,"token":first["token"],"revision":0});
        limit_test(&app, &old, "test_renew", ts + 15)?;
        assert!(limit_test(&app, &start, "test_start", ts + TEST_LEASE).is_err());
        let expired = ts + 15 + TEST_LEASE;
        assert!(limit_test(&app, &old, "test_renew", expired).is_err());
        let second = limit_test(&app, &start, "test_start", expired)?;
        limit_test(&app, &old, "test_stop", expired)?;
        assert_eq!(state(&app)["devices"][0]["testing"], true);
        let stop = json!({"id":id,"token":second["token"],"revision":0});
        limit_test(&app, &stop, "test_stop", expired)?;
        assert!(limit_test(&app, &stop, "test_renew", expired).is_err());
        let restored = state(&app);
        assert_eq!(restored["revision"], snapshot["revision"]);
        assert_eq!(restored["devices"], snapshot["devices"]);
        drop(app);
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }
    #[tokio::test]
    async fn binding_constraints_and_revision() -> Result<()> {
        let dir = std::env::temp_dir().join(random_id());
        let app = App::new(&dir)?;
        let call = |op: &'static str, q: Value| {
            let app = app.clone();
            async move { action(app, &q, op).await }
        };
        call("demo", json!({})).await?;
        let snapshot = state(&app);
        let mut rule = snapshot["rules"][0].clone();
        let mut dev = snapshot["devices"][0]["data"].clone();
        assert!(
            call("delete", json!({"kind":"rule","id":rule["id"]}))
                .await
                .is_err()
        );
        assert!(
            call("pass", json!({"id":dev["id"],"minutes":15}))
                .await
                .is_err()
        );
        assert!(
            call("pass", json!({"id":dev["id"],"minutes":30}))
                .await
                .is_err()
        );
        assert!(
            call("device", json!({"device":dev,"revision":0}))
                .await
                .is_err()
        );
        rule["name"] = json!("副本");
        rule["id"] = json!("");
        call("rule", json!({"rule":rule,"devices":[dev["id"]]})).await?;
        let next = state(&app);
        assert_eq!(next["devices"][0]["data"]["rule"], next["rules"][1]["id"]);
        assert_eq!(next["devices"][1]["data"]["rule"], next["rules"][0]["id"]);
        dev["id"] = json!("");
        assert!(call("device", json!({"device":dev})).await.is_err());
        assert_eq!(next["revision"], state(&app)["revision"]);
        drop(app);
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }
    #[tokio::test]
    async fn protected_writes() -> Result<()> {
        let dir = std::env::temp_dir().join(random_id());
        let app = App::new(&dir)?;
        let mut headers = HeaderMap::new();
        let body = Json(json!({"op":"demo"}));
        let no_header = post(State(app.clone()), headers.clone(), body.clone()).await;
        assert_eq!(no_header.status(), StatusCode::FORBIDDEN);
        headers.insert("x-good-sleep", "1".parse()?);
        let anonymous = post(State(app.clone()), headers, body).await;
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
        assert!(app.lock().data.cfg.routers.is_empty());
        drop(app);
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }
}
