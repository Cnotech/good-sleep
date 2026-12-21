use crate::{
    adapters::{self, Report, Targets},
    model::*,
    random_id,
};
use anyhow::{Context, Result, anyhow, ensure};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use ring::{
    aead::{self, Aad, LessSafeKey, Nonce, UnboundKey},
    rand::{SecureRandom, SystemRandom},
};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::Path,
    sync::{Arc, Mutex},
};
use tokio::sync::Notify;

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Data {
    pub cfg: Config,
    pub secrets: BTreeMap<String, String>,
}
impl Data {
    pub fn validate(&self) -> Result<()> {
        let c = &self.cfg;
        ensure!(
            c.routers.len() <= 32 && c.devices.len() <= 1024 && c.rules.len() <= 512,
            "配置数量超出范围"
        );
        let mut ids = HashSet::new();
        for id in c
            .routers
            .iter()
            .map(|r| &r.id)
            .chain(c.rules.iter().map(|r| &r.id))
            .chain(c.devices.iter().map(|d| &d.id))
        {
            ensure!(
                id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()) && ids.insert(id),
                "重复或无效的 ID"
            );
        }
        let mut links = HashSet::new();
        for r in &c.routers {
            label(&r.name)?;
            adapters::resolve(&r.kind)?;
            ensure!(self.secrets.contains_key(&r.id), "缺少凭据");
            if r.kind != "mock" {
                ensure!(
                    !r.fingerprint.is_empty()
                        && !r.user.trim().is_empty()
                        && links.insert((&r.host, r.port, &r.interface)),
                    "接口重复或缺少登录信息"
                );
            }
        }
        let mut counts = BTreeMap::new();
        let mut macs = HashSet::new();
        for r in &c.rules {
            r.validate()?
        }
        for d in &c.devices {
            label(&d.name)?;
            let count = counts.entry(&d.router).or_insert(0);
            *count += 1;
            ensure!(*count <= 256, "每个路由器接口最多管理 256 台终端");
            ensure!(
                c.routers.iter().any(|r| r.id == d.router),
                "所属路由器不存在"
            );
            ensure!(
                d.rule
                    .as_ref()
                    .is_none_or(|id| c.rules.iter().any(|r| r.id == *id)),
                "关联的规则不存在"
            );
            ensure!(
                d.mac == mac_addr(&d.mac)? && macs.insert((&d.router, &d.mac)),
                "该路由器下已有相同 MAC 的终端"
            );
        }
        Ok(())
    }
}

fn aead_key(key: &[u8]) -> Result<LessSafeKey> {
    Ok(LessSafeKey::new(
        UnboundKey::new(&aead::AES_256_GCM, key).map_err(|_| anyhow!("密钥长度错误"))?,
    ))
}
fn seal(bytes: &[u8], key: &[u8]) -> Result<Vec<u8>> {
    let mut nonce = [0; 12];
    SystemRandom::new().fill(&mut nonce).unwrap();
    let mut body = bytes.to_vec();
    aead_key(key)?
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(b"good-sleep-v1"),
            &mut body,
        )
        .map_err(|_| anyhow!("加密失败"))?;
    Ok([&nonce[..], body.as_slice()].concat())
}
fn open(bytes: &[u8], key: &[u8]) -> Result<Vec<u8>> {
    ensure!(bytes.len() >= 28, "数据不完整");
    let mut body = bytes[12..].to_vec();
    let result = aead_key(key)?
        .open_in_place(
            Nonce::assume_unique_for_key(bytes[..12].try_into().unwrap()),
            Aad::from(b"good-sleep-v1"),
            &mut body,
        )
        .map_err(|_| anyhow!("解密失败，请检查密码或密钥文件"))?;
    Ok(result.to_vec())
}
pub fn hash_password(password: &str) -> Result<String> {
    check_password(password)?;
    let salt = SaltString::encode_b64(random_id().as_bytes()).unwrap();
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|p| p.to_string())
        .map_err(|_| anyhow!("密码保存失败"))
}
pub fn check_password(password: &str) -> Result<()> {
    ensure!(
        (8..=256).contains(&password.chars().count()),
        "密码需要 8 至 256 个字符"
    );
    Ok(())
}
pub fn verify_password(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|h| {
        Argon2::default()
            .verify_password(password.as_bytes(), &h)
            .is_ok()
    })
}
fn backup_key(password: &str, salt: &[u8]) -> Result<[u8; 32]> {
    check_password(password)?;
    let mut k = [0; 32];
    Argon2::default()
        .hash_password_into(password.as_bytes(), salt, &mut k)
        .map_err(|_| anyhow!("备份密钥生成失败"))?;
    Ok(k)
}
pub fn export(data: &Data, password: &str) -> Result<String> {
    let salt = random_id();
    let ciphertext = seal(
        &serde_json::to_vec(data)?,
        &backup_key(password, salt.as_bytes())?,
    )?;
    Ok(format!("GS1.{salt}.{}", hex::encode(ciphertext)))
}
pub fn import(s: &str, password: &str) -> Result<Data> {
    let parts: Vec<_> = s.trim().splitn(3, '.').collect();
    ensure!(
        parts.len() == 3 && parts[0] == "GS1" && parts[1].len() == 32,
        "备份格式无效"
    );
    let mut d: Data = serde_json::from_slice(&open(
        &hex::decode(parts[2])?,
        &backup_key(password, parts[1].as_bytes())?,
    )?)?;
    for dev in &mut d.cfg.devices {
        dev.pass = None;
    }
    d.validate()?;
    Ok(d)
}

#[derive(Default, Clone, Serialize)]
pub struct Status {
    pub checked: i64,
    pub synced: i64,
    pub error: Option<String>,
    pub report: Report,
    pub applied: Targets,
    #[serde(skip)]
    pub initialized: bool,
    #[serde(skip)]
    pub failures: u8,
    #[serde(skip)]
    pub next: i64,
    #[serde(skip)]
    pub busy: bool,
    #[serde(skip)]
    pub tried: Targets,
}
// Dialog-scoped overrides never enter the configuration or its backups.
pub struct LimitTest {
    pub token: String,
    pub limit: Limit,
    pub expires: i64,
}
pub struct Inner {
    pub data: Data,
    pub db: Connection,
    _lock: fs::File,
    key: Vec<u8>,
    pub password: Option<String>,
    pub sessions: HashMap<String, i64>,
    pub failures: Vec<i64>,
    pub status: HashMap<String, Status>,
    pub limit_tests: HashMap<String, LimitTest>,
}
#[derive(Clone)]
pub struct App {
    pub inner: Arc<Mutex<Inner>>,
    pub notify: Arc<Notify>,
}
impl App {
    pub fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn new(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir)?;
        let lock = fs::OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(dir.join("sleep.lock"))?;
        lock.try_lock()
            .context("数据目录被占用，请勿同时运行多个实例")?;
        let db = Connection::open(dir.join("sleep.db"))?;
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;
 CREATE TABLE IF NOT EXISTS settings (name TEXT PRIMARY KEY,value BLOB NOT NULL);
 CREATE TABLE IF NOT EXISTS events(id INTEGER PRIMARY KEY, ts INTEGER NOT NULL,kind TEXT NOT NULL,subject TEXT NOT NULL,message TEXT NOT NULL);")?;
        let keyfile = dir.join("master.key");
        if !keyfile.exists() {
            let exists: bool = db.query_row(
                "SELECT EXISTS(SELECT 1 FROM settings WHERE name='config')",
                [],
                |r| r.get(0),
            )?;
            ensure!(!exists, "缺少 master.key，不能打开已有数据库");
            use std::io::Write;
            let mut options = fs::OpenOptions::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut key = [0u8; 32];
            SystemRandom::new().fill(&mut key).unwrap();
            let mut file = options.write(true).create_new(true).open(&keyfile)?;
            file.write_all(&key)?;
            file.sync_all()?;
        }
        let key = fs::read(keyfile)?;
        ensure!(key.len() == 32, "master.key 长度无效");
        use rusqlite::OptionalExtension;
        let saved: Option<Vec<u8>> = db
            .query_row("SELECT value FROM settings WHERE name='config'", [], |r| {
                r.get(0)
            })
            .optional()?;
        let mut data = match saved {
            Some(bytes) => serde_json::from_slice::<Data>(&open(&bytes, &key)?)?,
            None => Data {
                cfg: Config {
                    auto_update: true,
                    ..Default::default()
                },
                ..Default::default()
            },
        };
        for (y, v) in Calendar::bundled().years {
            data.cfg.calendar.years.entry(y).or_insert(v);
        }
        data.validate().context("配置无效")?;
        let password = db
            .query_row(
                "SELECT value FROM settings WHERE name='password'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        Ok(Self {
            inner: Arc::new(Mutex::new(Inner {
                data,
                db,
                _lock: lock,
                key,
                password,
                sessions: HashMap::new(),
                failures: vec![],
                status: HashMap::new(),
                limit_tests: HashMap::new(),
            })),
            notify: Arc::new(Notify::new()),
        })
    }
}
impl Inner {
    pub fn auth(&mut self, token: &str) -> bool {
        let ts = stamp(now());
        self.sessions.retain(|_, until| *until > ts);
        self.sessions.contains_key(token)
    }
    pub fn password(&mut self, hash: String) -> Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO settings VALUES('password',?)",
            [&hash],
        )?;
        self.password = Some(hash);
        self.sessions.clear();
        Ok(())
    }
    pub fn save(&mut self, mut data: Data) -> Result<()> {
        data.cfg.revision = self.data.cfg.revision + 1;
        self.persist(data)
    }
    // Calendar refreshes are merged into the latest config under the same lock.
    // Preserve edit tokens for unrelated device, router and rule forms.
    pub fn persist(&mut self, mut data: Data) -> Result<()> {
        data.validate()?;
        data.cfg.trim_passes(now());
        let saved = seal(&serde_json::to_vec(&data)?, &self.key)?;
        self.db.execute(
            "INSERT OR REPLACE INTO settings VALUES('config',?)",
            [saved],
        )?;
        self.data = data;
        Ok(())
    }
    pub fn log(&self, kind: &str, subject: &str, message: &str) {
        if let Err(e) = self.db.execute(
            "INSERT INTO events(ts,kind,subject,message) VALUES(?,?,?,?)",
            params![stamp(now()), kind, subject, message],
        ) {
            eprintln!("event log: {e}");
        }
        let _ = self.db.execute(
            "DELETE FROM events WHERE id <= (SELECT max(id)-5000 FROM events)",
            [],
        );
    }
    pub fn logs(&self, before: i64) -> Result<Value> {
        let mut q=self.db.prepare("SELECT id,ts,kind,subject,message FROM events WHERE (?1=0 OR id<?1) ORDER BY id DESC LIMIT 100")?;
        let list=q.query_map([before],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"ts":r.get::<_,i64>(1)?,"kind":r.get::<_,String>(2)?,"subject":r.get::<_,String>(3)?,"message":r.get::<_,String>(4)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(json!(list))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encrypted_roundtrip() {
        let data = Data::default();
        let b = export(&data, "correct pass").unwrap();
        assert!(import(&b, "wrong pass").is_err());
        assert!(import(&b, "correct pass").is_ok());
    }
    #[test]
    fn persistent() {
        let dir = std::env::temp_dir().join(random_id());
        {
            let app = App::new(&dir).unwrap();
            assert!(App::new(&dir).is_err());
            let mut data = app.lock().data.clone();
            data.cfg.auto_update = false;
            app.lock().save(data).unwrap();
        }
        assert!(!App::new(&dir).unwrap().lock().data.cfg.auto_update);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
