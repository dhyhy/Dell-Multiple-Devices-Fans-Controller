use super::bmc::Res;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::Path,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "PascalCase")]
pub struct Point {
    pub temperature: f32,
    pub speed: f32,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Preset {
    pub name: String,
    pub points: Vec<Point>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Config {
    pub name: String,
    pub ip: String,
    pub user: String,
    #[serde(skip)]
    pub pass: String,
    pub protected_password: String,
    pub primary: String,
    pub secondary: String,
    pub speed_percent: u8,
    pub curve_points: Vec<Point>,
    pub presets: Vec<Preset>,
    pub active_preset_name: String,
    pub auto_interval_sec: u64,
    pub dynamic: bool,
    pub speed_change_threshold: u8,
    pub temp_change_threshold: u8,
    pub emergency_enabled: bool,
    pub emergency_temp: u8,
    pub emergency_recover_temp: u8,
    pub rise: u8,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            name: "服务器 1".into(),
            ip: String::new(),
            user: "root".into(),
            pass: String::new(),
            protected_password: String::new(),
            primary: String::new(),
            secondary: String::new(),
            speed_percent: 30,
            curve_points: [(25., 15.), (45., 40.), (65., 75.), (85., 95.), (100., 100.)]
                .map(|(temperature, speed)| Point { temperature, speed })
                .to_vec(),
            presets: vec![],
            active_preset_name: String::new(),
            auto_interval_sec: 10,
            dynamic: false,
            speed_change_threshold: 5,
            temp_change_threshold: 3,
            emergency_enabled: true,
            emergency_temp: 75,
            emergency_recover_temp: 65,
            rise: 10,
        }
    }
}
fn protect(data: &mut [u8], encrypt: bool) -> Res<Vec<u8>> {
    if data.is_empty() {
        return Ok(vec![]);
    }
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_mut_ptr(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    // DPAPI allocates the result with LocalAlloc. Copy before releasing it.
    unsafe {
        let ok = if encrypt {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 {
            return Err("Windows 用户加密操作失败".into());
        }
        let result = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Ok(result)
    }
}
#[derive(Serialize, Deserialize)]
struct File {
    #[serde(rename = "Servers")]
    servers: Vec<Config>,
}
pub fn load(path: &Path) -> Res<Vec<Config>> {
    if !path.try_exists().map_err(|e| e.to_string())? {
        return Ok(vec![Config::default()]);
    }
    let mut json: serde_json::Value =
        serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    if let Some(items) = json["Servers"].as_array_mut() {
        for c in items {
            if let Some(obj) = c.as_object_mut() {
                obj.retain(|_, v| !v.is_null());
            }
        }
    }
    let mut file: File = serde_json::from_value(json).map_err(|e| e.to_string())?;
    for c in &mut file.servers {
        if let Ok(mut b) = STANDARD.decode(&c.protected_password) {
            c.pass =
                String::from_utf8(protect(&mut b, false).unwrap_or_default()).unwrap_or_default();
        }
        c.auto_interval_sec = c.auto_interval_sec.clamp(3, 120);
        c.speed_percent = c.speed_percent.clamp(5, 100);
        if c.curve_points.len() < 2 {
            c.curve_points = Config::default().curve_points
        }
    }
    if file.servers.is_empty() {
        return Err("配置中没有服务器".into());
    }
    Ok(file.servers)
}
pub fn save(path: &Path, mut servers: Vec<Config>) -> Res<()> {
    for c in &mut servers {
        c.protected_password = STANDARD.encode(protect(
            &mut std::mem::take(&mut c.pass).into_bytes(),
            true,
        )?);
    }
    let tmp = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(&File { servers }).map_err(|e| e.to_string())?;
    fs::write(&tmp, bytes)
        .and_then(|_| fs::rename(tmp, path))
        .map_err(|e| e.to_string())
}
