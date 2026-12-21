use super::*;
use anyhow::{Context, ensure};
use russh::{ChannelMsg, client, keys::*};
use std::{
    net::IpAddr,
    sync::{Arc, OnceLock},
    time::Duration,
};
use tokio::time::timeout;
pub struct OpenWrt;
struct Host(Arc<OnceLock<String>>);
impl client::Handler for Host {
    type Error = russh::Error;
    async fn check_server_key(
        &mut self,
        key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        self.0
            .set(key.public_key().fingerprint(HashAlg::Sha256).to_string())
            .ok();
        Ok(true)
    }
}
type Session = client::Handle<Host>;
async fn connect(r: &Router) -> Result<(Session, String)> {
    let ip: IpAddr = r.host.parse().context("请输入局域网 IP 地址")?;
    ensure!(
        match ip {
            IpAddr::V4(a) => a.is_private() || a.is_loopback(),
            IpAddr::V6(a) => a.is_unique_local() || a.is_loopback(),
        } && r.port > 0,
        "只支持局域网或回环地址"
    );
    let seen = Arc::new(OnceLock::new());
    let cfg = client::Config {
        inactivity_timeout: Some(Duration::from_secs(60)),
        ..Default::default()
    };
    let s = timeout(
        Duration::from_secs(18),
        client::connect(Arc::new(cfg), (ip, r.port), Host(seen.clone())),
    )
    .await
    .context("SSH 握手超时")?
    .context("SSH 连接失败，请检查地址、端口与服务")?;
    Ok((s, seen.get().context("未收到主机指纹")?.clone()))
}
pub async fn fingerprint(r: &Router) -> Result<String> {
    Ok(connect(r).await?.1)
}
async fn login(r: &Router, secret: &str) -> Result<Session> {
    let (mut s, f) = connect(r).await?;
    ensure!(r.fingerprint == f, "主机指纹不匹配，请重新核对路由器身份");
    let auth = match r.auth.as_str() {
        "password" => {
            s.authenticate_password(r.user.clone(), secret.to_owned())
                .await?
        }
        "key" => {
            let k = decode_secret_key(secret.trim(), None)
                .context("无法解析私钥，请使用未加密的 OpenSSH 私钥")?;
            let hash = s.best_supported_rsa_hash().await?.flatten();
            s.authenticate_publickey(
                r.user.clone(),
                PrivateKeyWithHashAlg::new(Arc::new(k), hash),
            )
            .await?
        }
        _ => bail!("认证方式无效"),
    };
    ensure!(auth.success(), "SSH 认证失败，请检查用户名和凭据");
    Ok(s)
}
fn shell_script(script: &str) -> String {
    // OpenWrt sh treats a trailing CR as part of the last argument.
    script.replace("\r\n", "\n")
}
async fn exec(s: &Session, script: String) -> Result<String> {
    let mut ch = s.channel_open_session().await?;
    ch.exec(true, "sh -s").await?;
    ch.data(shell_script(&script).as_bytes()).await?;
    ch.eof().await?;
    let (mut out, mut err, mut exit) = (Vec::new(), Vec::new(), None);
    while let Some(msg) = ch.wait().await {
        match msg {
            ChannelMsg::Data { data } => out.extend_from_slice(&data),
            ChannelMsg::ExtendedData { data, .. } => err.extend_from_slice(&data),
            ChannelMsg::ExitStatus { exit_status } => exit = Some(exit_status),
            _ => {}
        }
        ensure!(out.len() + err.len() < 1024 * 1024, "路由器返回数据过大");
    }
    ensure!(
        exit == Some(0),
        "路由器执行失败 {:?} {}",
        exit,
        String::from_utf8_lossy(&err)
            .trim()
            .chars()
            .take(200)
            .collect::<String>()
    );
    Ok(String::from_utf8_lossy(&out).into_owned())
}
fn net(s: &str) -> bool {
    let Some((ip, len)) = s.split_once('/') else {
        return false;
    };
    let Ok(n) = len.parse::<u8>() else {
        return false;
    };
    matches!(ip.parse(),Ok(IpAddr::V4(_)) if (1..=32).contains(&n))
        || matches!(ip.parse(),Ok(IpAddr::V6(_)) if (1..=128).contains(&n))
}
fn parse(data: &str) -> Result<Report> {
    let mut r = Report::default();
    let mut clients: BTreeMap<String, Found> = BTreeMap::new();
    ensure!(data.lines().any(|l| l == "done"), "设备检测未完成");
    for line in data.lines() {
        let Some((key, v)) = line.split_once(' ') else {
            continue;
        };
        match key {
            "version" => r.version = v.to_owned(),
            "lan" => r.lan = v.into(),
            "iface" => r.interfaces.push(v.into()),
            "wan4" | "wan6" | "uplink4" | "uplink6" => {
                let routes = if key.ends_with('4') {
                    &mut r.wan4
                } else {
                    &mut r.wan6
                };
                let mut fields = v.split_ascii_whitespace();
                let Some(device) = fields.next() else {
                    continue;
                };
                if key.starts_with("wan") {
                    if !routes.iter().any(|w| w.device == device) {
                        routes.push(Uplink {
                            device: device.into(),
                            ..Default::default()
                        });
                    }
                } else if let Some(w) = routes.iter_mut().find(|w| w.device == device) {
                    w.logical = fields.next().unwrap_or_default().into();
                    w.physical = fields.next().unwrap_or_default().into();
                }
            }
            "fdb" => {
                if let Some((mac, port)) = v.split_once(' ')
                    && let Ok(mac) = mac_addr(mac)
                    && r.interfaces.iter().any(|name| name == port)
                {
                    // Conflicting entries (e.g. several VLANs) are inconclusive.
                    let known = r.ports.entry(mac).or_insert_with(|| port.to_owned());
                    if known != port {
                        known.clear();
                    }
                }
            }
            "missing" => r.missing.push(v.into()),
            "clash" => r.clash = true,
            "v4" | "v6" if net(v) => r.nets.push(v.into()),
            "lease" | "neighbor" => {
                let mut it = v.split_ascii_whitespace();
                let Ok(mac) = mac_addr(it.next().unwrap_or("")) else {
                    continue;
                };
                let Ok(ip) = it.next().unwrap_or("").parse::<IpAddr>() else {
                    continue;
                };
                let field = it.next().unwrap_or("");
                if key == "neighbor" && field != r.lan {
                    continue;
                }
                let c = clients.entry(mac.clone()).or_insert_with(|| Found {
                    mac,
                    ..Default::default()
                });
                if key == "lease" && field != "*" {
                    c.name = field.into()
                }
                if key == "neighbor" {
                    c.online |= matches!(
                        it.next(),
                        Some("REACHABLE" | "DELAY" | "PROBE" | "PERMANENT")
                    );
                }
                match ip {
                    IpAddr::V4(a) if !a.is_link_local() => c.ip = a.to_string(),
                    IpAddr::V6(a) if !a.is_unicast_link_local() => c.ipv6 = a.to_string(),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    r.clients = clients.into_values().collect();
    r.ports.retain(|_, port| !port.is_empty());
    let interfaces = std::mem::take(&mut r.interfaces);
    r.interfaces = interfaces.into_iter().filter(|i| !r.is_uplink(i)).collect();
    r.nets.sort();
    r.nets.dedup();
    if r.nets.iter().all(|s| !s.contains('.')) {
        r.missing.push("未找到 LAN 直连子网".into())
    }
    r.download = r.missing.iter().all(|s| {
        matches!(
            s.as_str(),
            "ifb" | "act_mirred" | "sch_ingress" | "act_gact"
        )
    });
    r.upload = r.missing.is_empty();
    r.ipv6 = r.download;
    Ok(r)
}
fn header(r: &Router) -> Result<String> {
    ensure!(
        !r.interface.is_empty()
            && r.interface.len() <= 15
            && r.interface.as_bytes()[0].is_ascii_alphanumeric()
            && r.interface
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b)),
        "网卡名称无效"
    );
    ensure!(
        r.id.len() >= 8 && r.id.bytes().all(|b| b.is_ascii_hexdigit()),
        "路由器标识错误"
    );
    Ok(format!(
        "dev='{}'\nowner='{}'\ndir=/tmp/good-sleep-$dev\nprefix=gsif{}\n",
        r.interface,
        r.id,
        &r.id[..6]
    ))
}
fn prepare(r: &Router, info: &Report, target: &Targets, ttl: u64) -> Result<String> {
    let mut rows = vec![];
    let (mut down, mut up) = (false, false);
    for (i, (m, l)) in target.iter().enumerate() {
        let mac = mac_addr(m)?;
        let d = l.down.unwrap_or(0) / 1000;
        let u = l.up.unwrap_or(0) / 1000;
        down |= d > 0;
        up |= u > 0;
        rows.push(format!("{:x} {mac} {d} {u}", i + 16));
    }
    ensure!(target.len() <= 256, "单接口上限 256 台");
    ensure!(
        (!down || info.download) && (!up || info.upload),
        "缺少能力或接口冲突：{}",
        info.missing.join("、")
    );
    let mut nets = info.nets.clone();
    nets.extend(["169.254.0.0/16", "fe80::/10", "ff00::/8", "224.0.0.0/4"].map(String::from));
    ensure!(nets.iter().all(|s| net(s)), "本地网段无效");
    let rows = rows.join("\n");
    let nets = nets.join(" ");
    let plan = if target.is_empty() {
        String::new()
    } else {
        format!("{nets}\n{rows}")
    };
    Ok(format!(
        "{}ttl={}\ntoken={}\ndownload={}\nupload={}\nnets='{}'\nrows='{}'\nplan='{}'\n{}",
        header(r)?,
        ttl.clamp(1, 240),
        crate::random_id(),
        down as u8,
        up as u8,
        nets,
        rows,
        plan,
        include_str!("apply.sh")
    ))
}
#[async_trait]
impl Adapter for OpenWrt {
    async fn inspect(
        &self,
        r: &Router,
        secret: &str,
        target: Option<(&Targets, u64)>,
    ) -> Result<Report> {
        let started = std::time::Instant::now();
        let s = login(r, secret).await?;
        let info = parse(&exec(&s, header(r)? + include_str!("probe.sh")).await?)?;
        if let Some((limits, ttl)) = target {
            let remaining = ttl.saturating_sub(started.elapsed().as_secs());
            ensure!(
                remaining > 0 || limits.is_empty(),
                "计划已到期，正在重新计算"
            );
            let result = exec(&s, prepare(r, &info, limits, remaining)?).await?;
            ensure!(
                result.trim()
                    == if limits.is_empty() {
                        "released"
                    } else {
                        "applied"
                    },
                "缺少执行回执"
            );
        }
        let _ = s.disconnect(russh::Disconnect::ByApplication, "", "").await;
        Ok(info)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separate_default_routes_from_lan_members() {
        let r = parse("wan4 pppoe-wan\nwan4 wwan0\nwan6 eth1\nwan6 eth1\nuplink4 pppoe-wan wan eth1\nuplink6 eth1 wan6 eth1\niface eth1\niface eth2\nlan br-lan\ndone\n").unwrap();
        assert_eq!(r.wan4.len(), 2);
        assert_eq!(r.wan4[0].logical, "wan");
        assert_eq!(r.wan4[0].physical, "eth1");
        assert_eq!(r.wan6.len(), 1);
        assert_eq!(r.wan6[0].device, "eth1");
        assert!(r.is_uplink("pppoe-wan") && r.is_uplink("eth1"));
        assert_eq!(r.interfaces, ["eth2"]);
        assert!(parse("done\n").unwrap().wan4.is_empty());
    }
    #[test]
    fn only_reports_unambiguous_bridge_members() {
        let report = parse(
            "iface eth0\niface eth2\nlan br-lan\n\
            fdb 02:00:00:00:00:aa eth2\nfdb 02:00:00:00:00:aa eth2\n\
            fdb 02:00:00:00:00:bb eth0\nfdb 02:00:00:00:00:bb eth2\n\
            fdb 02:00:00:00:00:cc other\ndone\n",
        )
        .unwrap();
        assert_eq!(report.ports.len(), 1);
        assert_eq!(report.ports["02:00:00:00:00:AA"], "eth2");
    }
    #[test]
    fn normalizes_windows_script_lines_after_header() {
        let header = header(&Router {
            id: "abcde123".into(),
            interface: "eth0".into(),
            ..Default::default()
        })
        .unwrap();
        for script in [include_str!("probe.sh"), include_str!("apply.sh")] {
            let lf = script.replace("\r\n", "\n");
            let crlf = lf.replace('\n', "\r\n");
            assert_eq!(
                shell_script(&format!("{header}{crlf}")),
                format!("{header}{lf}")
            );
        }
    }
    #[test]
    fn rejects_injection() {
        assert!(!net("10.0.0.0/0"));
        assert!(!net("10.0.0.0/24;id"));
        assert!(
            header(&Router {
                id: "abcde123".into(),
                interface: "eth0$(ls)".into(),
                ..Default::default()
            })
            .is_err()
        );
    }
    #[test]
    fn neighbors() {
        let p=parse("version Test\nlan br-lan\nv4 192.168.77.0/24\nlease 52:54:00:47:53:02 192.168.77.10 alpine\nneighbor 52:54:00:47:53:02 fd00::1 br-lan REACHABLE\nneighbor 52:54:00:47:53:03 10.0.2.2 eth1 REACHABLE\nmissing ifb\ndone\n").unwrap();
        assert_eq!(p.clients.len(), 1);
        assert!(p.clients[0].online);
        assert!(p.download && !p.upload);
    }
}

#[tokio::test]
#[ignore = "requires dedicated Good Sleep lab and GS_TEST_KEY / GS_TEST_FINGERPRINT"]
async fn live_openwrt() -> Result<()> {
    let r = Router {
        id: "fe10c12345678910".into(),
        name: "Lab".into(),
        kind: "openwrt".into(),
        host: "127.0.0.1".into(),
        port: 22822,
        user: "root".into(),
        interface: "eth0".into(),
        fingerprint: std::env::var("GS_TEST_FINGERPRINT")?,
        auth: "key".into(),
    };
    let secret = std::fs::read_to_string(std::env::var("GS_TEST_KEY")?)?;
    ensure!(
        fingerprint(&r).await? == r.fingerprint,
        "unexpected SSH key"
    );
    let adapter = OpenWrt;
    let report = adapter.inspect(&r, &secret, None).await?;
    println!("probe {}", serde_json::to_string(&report)?);
    let mut t = Targets::new();
    t.insert(
        "52:54:00:47:53:02".into(),
        Limit {
            down: Some(1600000),
            up: Some(800000),
        },
    );
    let result = async {
        for _ in 0..2 {
            adapter.inspect(&r, &secret, Some((&t, 90))).await?;
        }
        t.insert(
            "52:54:00:47:53:04".into(),
            Limit {
                down: Some(160000),
                up: None,
            },
        );
        adapter.inspect(&r, &secret, Some((&t, 15))).await?;
        tokio::time::sleep(Duration::from_secs(17)).await;
        let session = login(&r, &secret).await?;
        let after = exec(
            &session,
            header(&r)? + r#"test ! -f "$dir/owner" && tc qdisc show dev "$dev" && ip link show"#,
        )
        .await?;
        ensure!(
            !after.contains("6a51:")
                && !after.contains("gsiffe10c1")
                && !after.contains("ingress ffff:"),
            "租约未清理"
        );
        Ok::<_, anyhow::Error>(())
    }
    .await;
    adapter
        .inspect(&r, &secret, Some((&Targets::new(), 90)))
        .await?;
    result
}
