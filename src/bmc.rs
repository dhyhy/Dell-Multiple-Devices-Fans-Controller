//! IPMI 2.0 RMCP+ via the ipmi crate. No command line tools.
use super::Config;
use ipmi::{BlockingClient, PrivilegeLevel};
use std::{
    net::IpAddr,
    time::{Duration, Instant},
};
pub type Res<T> = Result<T, String>;

pub trait Transport {
    fn request(&self, n: u8, cmd: u8, payload: &[u8]) -> Res<Vec<u8>>;
}
pub struct Bmc(BlockingClient);
impl Drop for Bmc {
    fn drop(&mut self) {
        let _ = self.0.close_session();
    }
}
impl Bmc {
    pub fn open(c: &Config) -> Res<Self> {
        let ip: IpAddr = c.ip.trim().parse().map_err(|_| "请填写 iDRAC IP 地址")?;
        if c.user.is_empty() || c.pass.is_empty() {
            return Err("请填写用户名和密码".into());
        }
        let s = Self(
            BlockingClient::builder((ip, 623).into())
                .username(&c.user)
                .password(&c.pass)
                .timeout(Duration::from_secs(2))
                .retries(2)
                .privilege_level(PrivilegeLevel::Administrator)
                .build()
                .map_err(|_| "IPMI 连接失败，请检查地址、凭据和 IPMI over LAN 设置")?,
        );
        s.request(6, 0x3b, &[4])?;
        let dev = s.0.get_device_id().map_err(|_| "无法读取设备信息")?;
        if dev.manufacturer_id != 674 {
            return Err("未确认 Dell 设备，已停止操作".into());
        }
        Ok(s)
    }
}
impl Transport for Bmc {
    fn request(&self, n: u8, cmd: u8, payload: &[u8]) -> Res<Vec<u8>> {
        let r = self
            .0
            .send_raw(n, cmd, payload)
            .map_err(|_| "IPMI 通信失败")?;
        if r.completion_code != 0 {
            return Err(format!(
                "IPMI {n:02X}/{cmd:02X} 返回 {:02X}",
                r.completion_code
            ));
        }
        Ok(r.data)
    }
}
pub fn reset(s: &impl Transport) -> Res<()> {
    s.request(0x30, 0x30, &[1, 1]).map(|_| ())
}
pub fn set(s: &impl Transport, p: u8) -> Res<()> {
    if !(5..=100).contains(&p) {
        return Err("转速超出范围".into());
    }
    s.request(0x30, 0x30, &[1, 0])?;
    s.request(0x30, 0x30, &[2, 255, p])?;
    Ok(())
}

#[derive(Clone, Debug)]
pub struct Sensor {
    pub label: String,
    pub rpm: bool,
    pub value: Option<f32>,
    pub error: Option<String>,
    number: u8,
    format: u8,
    m: f32,
    b: f32,
    scale: f32,
}
fn signed(x: u16, bits: u8) -> f32 {
    (((x << (16 - bits)) as i16) >> (16 - bits)) as f32
}
impl Sensor {
    pub fn reading(&self) -> String {
        match self.value {
            Some(v) if self.rpm => format!("{v:.0} RPM"),
            Some(v) => format!("{v:.1} °C"),
            None => "无读数".into(),
        }
    }
    // Full sensor record body (excluding the 5-byte common header).
    fn parse(r: &[u8]) -> Option<Self> {
        if r.len() < 43 || r[0] != 0x20 || r[1] & 3 != 0 || r[18] & 127 != 0 || r[15] >> 6 == 3 {
            return None;
        }
        let rpm = match (r[7], r[16]) {
            (1, 1) => false,
            (4, 18) => true,
            _ => return None,
        };
        let coeff = |i: usize| signed(r[i] as u16 | ((r[i + 1] as u16 & 0xc0) << 2), 10);
        let name = String::from_utf8_lossy(r.get(43..43 + usize::from(r[42] & 31))?);
        Some(Self {
            label: format!("{} · {:02X}", name.trim_matches([' ', '\0']), r[2]),
            number: r[2],
            rpm,
            format: r[15] >> 6,
            m: coeff(19),
            b: coeff(21) * 10_f32.powi(signed((r[24] & 15).into(), 4) as i32),
            scale: 10_f32.powi(signed((r[24] >> 4).into(), 4) as i32),
            value: None,
            error: None,
        })
    }
    fn decode(&self, r: &[u8]) -> Option<f32> {
        if r.len() < 2 || r[1] & 0x60 != 0x40 {
            return None;
        }
        let raw = match self.format {
            1 if r[0] >= 128 => r[0] as f32 - 255.,
            2 => r[0] as i8 as f32,
            _ => r[0] as f32,
        };
        let v = (self.m * raw + self.b) * self.scale;
        (self.rpm || (v > 0. && v < 150.)).then_some(v)
    }
}

pub fn discover(s: &impl Transport) -> Res<Vec<Sensor>> {
    let start = Instant::now();
    let reserve = s.request(10, 0x22, &[])?;
    if reserve.len() != 2 {
        return Err("SDR 预留失败".into());
    }
    let mut id = [0, 0];
    let mut sensors = vec![];
    for _ in 0..2048 {
        if start.elapsed().as_secs() > 60 {
            return Err("传感器扫描超时".into());
        }
        let read = |off: u8, len: u8| -> Res<Vec<u8>> {
            let data = s.request(10, 0x23, &[reserve[0], reserve[1], id[0], id[1], off, len])?;
            if data.len() != len as usize + 2 {
                return Err("SDR 数据长度异常".into());
            }
            Ok(data)
        };
        let h = read(0, 5)?;
        if h[5] == 1 && (43..=100).contains(&h[6]) {
            let mut body = vec![];
            while body.len() < h[6] as usize {
                let part = read(5 + body.len() as u8, 16.min(h[6] - body.len() as u8))?;
                body.extend_from_slice(&part[2..]);
            }
            if let Some(v) = Sensor::parse(&body) {
                sensors.push(v)
            }
        }
        id = [h[0], h[1]];
        if id == [255, 255] {
            return if sensors.is_empty() {
                Err("未发现支持的温度或风扇传感器".into())
            } else {
                Ok(sensors)
            };
        }
    }
    Err("SDR 记录数超出限制".into())
}
pub fn update(s: &impl Transport, list: &mut [Sensor], only: Option<&Config>) -> Res<()> {
    for v in list {
        if only.is_some_and(|c| v.label != c.primary && v.label != c.secondary) {
            continue;
        }
        v.value = None;
        // Keep a failed channel visible without discarding unrelated readings.
        v.error = match s.request(4, 0x2d, &[v.number]) {
            Err(e) => Some(e),
            Ok(r) => {
                v.value = v.decode(&r);
                if v.value.is_some() {
                    None
                } else if r.len() < 2 {
                    Some("回复长度不足".into())
                } else if r[1] & 0x20 != 0 {
                    Some("BMC 标记读数不可用".into())
                } else if r[1] & 0x40 == 0 {
                    Some("BMC 未启用该传感器扫描".into())
                } else {
                    Some("读数超出有效范围".into())
                }
            }
        };
    }
    Ok(())
}
pub fn temperature(c: &Config, list: &[Sensor]) -> Res<f32> {
    let get = |n: &str| {
        list.iter()
            .find(|s| !s.rpm && s.label == n)
            .ok_or_else(|| format!("未发现温度传感器 {n}"))
            .and_then(|s| {
                s.value
                    .ok_or_else(|| format!("{n}：{}", s.error.as_deref().unwrap_or("无有效读数")))
            })
    };
    if c.primary.is_empty() {
        return Err("请选择主传感器".into());
    }
    let a = get(&c.primary)?;
    Ok(if c.secondary.is_empty() {
        a
    } else {
        a.max(get(&c.secondary)?)
    })
}
