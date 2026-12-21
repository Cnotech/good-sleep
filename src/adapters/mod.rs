mod openwrt;
use crate::model::*;
use anyhow::{Result, bail};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub type Targets = BTreeMap<String, Limit>;
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Found {
    pub mac: String,
    pub name: String,
    pub ip: String,
    pub ipv6: String,
    pub online: bool,
}
#[derive(Clone, Default, Serialize)]
pub struct Uplink {
    pub device: String,
    pub logical: String,
    pub physical: String,
}
#[derive(Clone, Default, Serialize)]
pub struct Report {
    pub version: String,
    pub lan: String,
    pub interfaces: Vec<String>,
    pub ports: BTreeMap<String, String>,
    pub wan4: Vec<Uplink>,
    pub wan6: Vec<Uplink>,
    pub nets: Vec<String>,
    pub missing: Vec<String>,
    pub clash: bool,
    pub clients: Vec<Found>,
    pub download: bool,
    pub upload: bool,
    pub ipv6: bool,
}
impl Report {
    pub fn is_uplink(&self, name: &str) -> bool {
        self.wan4
            .iter()
            .chain(&self.wan6)
            .any(|w| w.device == name || w.physical == name)
    }
}
#[async_trait]
pub trait Adapter: Send + Sync {
    async fn inspect(
        &self,
        r: &Router,
        secret: &str,
        target: Option<(&Targets, u64)>,
    ) -> Result<Report>;
}
pub fn resolve(kind: &str) -> Result<&'static dyn Adapter> {
    match kind {
        "openwrt" => Ok(&openwrt::OpenWrt),
        "mock" => Ok(&Mock),
        _ => bail!("未知接入器"),
    }
}
pub async fn fingerprint(r: &Router) -> Result<String> {
    if r.kind == "mock" {
        return Ok("demo".to_owned());
    }
    openwrt::fingerprint(r).await
}
struct Mock;
#[async_trait]
impl Adapter for Mock {
    async fn inspect(&self, _: &Router, _: &str, _: Option<(&Targets, u64)>) -> Result<Report> {
        let clients = ["iPhone 16 Pro", "iPad Air", "MacBook Pro", "客厅电视"]
            .iter()
            .enumerate()
            .map(|(i, s)| Found {
                mac: format!("02:00:00:00:00:0{}", i + 1),
                name: s.to_string(),
                ip: format!("192.168.88.{}", 10 + i),
                online: i != 3,
                ..Default::default()
            })
            .collect();
        Ok(Report {
            interfaces: vec!["eth0".into()],
            version: "模拟路由器".into(),
            clients,
            download: true,
            upload: true,
            ipv6: true,
            ..Default::default()
        })
    }
}
