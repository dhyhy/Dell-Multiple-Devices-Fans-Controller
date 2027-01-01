use super::{bmc::*, config::*};
use std::{
    collections::VecDeque,
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq)]
pub enum Op {
    Test,
    Scan,
    Manual,
    Auto,
    Tick,
    Reset,
}
#[derive(Default, Clone)]
pub struct State {
    pub controlled: bool,
    pub auto: bool,
    pub emergency: bool,
    pub applied: Option<u8>,
    pub sensors: Vec<Sensor>,
    pub temp: Option<f32>,
    last: Option<f32>,
    pub restored: bool,
}
fn curve(p: &[Point], t: f32) -> f32 {
    for w in p.windows(2) {
        let (a, b) = (w[0], w[1]);
        if t <= b.temperature {
            return a.speed
                + (b.speed - a.speed)
                    * ((t - a.temperature) / (b.temperature - a.temperature)).clamp(0., 1.);
        }
    }
    p.last().map_or(100., |v| v.speed)
}
pub fn valid(p: &[Point]) -> bool {
    p.len() >= 2
        && p.iter()
            .all(|v| (0. ..=100.).contains(&v.temperature) && (5. ..=100.).contains(&v.speed))
        && p.windows(2)
            .all(|w| w[1].temperature - w[0].temperature >= 1. && w[0].speed <= w[1].speed)
}
impl State {
    pub fn sync_temperature(&mut self, c: &Config) {
        // The preview is informational only. Control always requires explicit selection.
        self.temp = if c.primary.is_empty() {
            self.sensors
                .iter()
                .filter(|s| !s.rpm)
                .filter_map(|s| s.value)
                .reduce(f32::max)
        } else {
            temperature(c, &self.sensors).ok()
        };
    }
    pub fn mode(&self) -> &'static str {
        if self.emergency {
            "紧急全速"
        } else if self.auto {
            "曲线温控"
        } else if self.controlled && self.applied.is_none() {
            "待确认"
        } else if self.controlled {
            "手动控制"
        } else if self.restored {
            "BMC 自动"
        } else {
            "未接管"
        }
    }
    fn decide(&mut self, c: &Config, t: f32) -> Option<u8> {
        let old = self.emergency;
        self.emergency = c.emergency_enabled
            && (t >= c.emergency_temp as f32
                || self.temp.is_some_and(|v| t - v >= c.rise as f32)
                || old && t > c.emergency_recover_temp as f32);
        self.temp = Some(t);
        let target = if self.emergency {
            100
        } else {
            curve(&c.curve_points, t).round().clamp(5., 100.) as u8
        };
        let mut step = c.speed_change_threshold as f32;
        if c.dynamic {
            let slope =
                (curve(&c.curve_points, t + 1.) - curve(&c.curve_points, t - 1.)).abs() / 2.;
            step *= (2. / slope.max(0.5)).clamp(0.4, 2.5)
        }
        if let (Some(last), Some(speed)) = (self.last, self.applied) {
            if old == self.emergency
                && (speed == target
                    || (target < 100
                        && ((t - last).abs() < c.temp_change_threshold as f32
                            || (speed.abs_diff(target) as f32) < step)))
            {
                return None;
            }
        }
        self.last = Some(t);
        Some(target)
    }
    fn run(&mut self, c: &Config, op: Op, s: &impl Transport) -> Res<String> {
        let p = match op {
            Op::Reset => {
                self.restore(s)?;
                return Ok("已恢复 BMC 自动模式".into());
            }
            Op::Test | Op::Scan => {
                let prefix = if op == Op::Test {
                    "连接成功 · "
                } else {
                    ""
                };
                self.sensors = discover(s).map_err(|e| format!("{prefix}扫描失败：{e}"))?;
                update(s, &mut self.sensors, None)?;
                self.sync_temperature(c);
                let temps = self.sensors.iter().filter(|s| !s.rpm).count();
                let valid = self
                    .sensors
                    .iter()
                    .filter(|s| !s.rpm && s.value.is_some())
                    .count();
                let fans = self.sensors.len() - temps;
                let hint = if temps == 0 {
                    " · 未发现支持的温度记录"
                } else if valid == 0 {
                    " · 请打开传感器列表查看原因"
                } else if !c.primary.is_empty() && self.temp.is_none() {
                    " · 请重新选择有效温度"
                } else if c.primary.is_empty() {
                    " · 请选择主传感器"
                } else {
                    ""
                };
                return Ok(format!(
                    "{prefix}温度 {valid}/{temps} 可用 · 风扇 {fans}{hint}"
                ));
            }
            Op::Manual => c.speed_percent,
            Op::Auto | Op::Tick => {
                if op == Op::Auto {
                    self.last = None;
                    self.temp = None;
                    self.auto = true;
                }
                update(s, &mut self.sensors, Some(c))?;
                let t = temperature(c, &self.sensors)?;
                let Some(p) = self.decide(c, t) else {
                    return Ok(format!("{t:.1} °C · 保持当前转速"));
                };
                p
            }
        };
        self.controlled = true;
        set(s, p)?;
        self.applied = Some(p);
        Ok(format!("{} · 已下发 {p}%", self.mode()))
    }
    fn restore(&mut self, s: &impl Transport) -> Res<()> {
        self.controlled = true;
        self.auto = false;
        self.emergency = false;
        self.applied = None;
        reset(s)?;
        self.controlled = false;
        self.restored = true;
        Ok(())
    }
    fn execute(&mut self, c: &Config, op: Op) -> Res<String> {
        let bmc = Bmc::open(c);
        if op == Op::Reset
            && !self.controlled
            && let Err(e) = &bmc
        {
            return Err(e.clone());
        }
        let error = match &bmc {
            Ok(s) => match self.run(c, op, s) {
                Ok(msg) => return Ok(msg),
                Err(e) => e,
            },
            Err(e) => e.clone(),
        };
        if matches!(op, Op::Auto | Op::Tick | Op::Scan | Op::Test) {
            self.temp = None;
            for sensor in &mut self.sensors {
                sensor.value = None;
                if sensor.error.is_none() {
                    sensor.error = Some("需要重新刷新".into())
                }
            }
        }
        if op == Op::Reset || self.controlled && matches!(op, Op::Manual | Op::Auto | Op::Tick) {
            self.auto = false;
            self.emergency = false;
            self.applied = None;
            self.controlled = true;
            if op != Op::Reset && bmc.as_ref().is_ok_and(|s| self.restore(s).is_ok())
                || Bmc::open(c).is_ok_and(|s| self.restore(&s).is_ok())
            {
                return Err(format!("{error}，已恢复 BMC 自动"));
            }
            return Err(format!("{error}，恢复失败！请立即检查 BMC"));
        }
        self.auto = false;
        Err(error)
    }
}
pub struct Device {
    pub c: Config,
    pub st: State,
    pub log: VecDeque<String>,
    pub fault: bool,
    job: Option<Receiver<(State, Res<String>)>>,
    due: Instant,
    reset_pending: bool,
    writing: bool,
}
impl Device {
    pub fn new(c: Config) -> Self {
        Self {
            c,
            st: State::default(),
            log: VecDeque::new(),
            fault: false,
            job: None,
            due: Instant::now(),
            reset_pending: false,
            writing: false,
        }
    }
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
    pub fn say(&mut self, r: Res<String>) {
        self.fault = r.is_err();
        self.log.push_front(r.unwrap_or_else(|e| e));
        self.log.truncate(100);
    }
    pub fn start(&mut self, op: Op) {
        if self.busy() {
            if op == Op::Reset {
                self.reset_pending = true
            }
            return;
        }
        if self.st.auto && !matches!(op, Op::Reset | Op::Tick) {
            return;
        }
        if op == Op::Auto {
            if !valid(&self.c.curve_points)
                || self.c.emergency_enabled
                    && self.c.emergency_recover_temp >= self.c.emergency_temp
            {
                return self.say(Err("请检查曲线和高温恢复阈值".into()));
            }
            if !self
                .st
                .sensors
                .iter()
                .any(|s| !s.rpm && s.label == self.c.primary)
            {
                return self.say(Err("请先刷新读数并选择主传感器".into()));
            }
        }
        let (tx, rx) = mpsc::channel();
        self.writing = matches!(op, Op::Manual | Op::Auto | Op::Tick);
        self.job = Some(rx);
        let c = self.c.clone();
        let mut st = self.st.clone();
        std::thread::spawn(move || {
            let result = st.execute(&c, op);
            let _ = tx.send((st, result));
        });
    }
    pub fn start_closing(&mut self) {
        if self.st.controlled || self.writing {
            self.start(Op::Reset)
        }
    }
    pub fn poll(&mut self) {
        if let Some(rx) = &self.job {
            match rx.try_recv() {
                Ok((st, r)) => {
                    self.st = st;
                    self.say(r)
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.st.auto = false;
                    self.st.controlled = true;
                    self.say(Err("通信中断，请检查 BMC".into()))
                }
                Err(_) => return,
            }
            self.job = None;
            self.writing = false;
            self.due = Instant::now() + Duration::from_secs(self.c.auto_interval_sec);
            if std::mem::take(&mut self.reset_pending) {
                self.start(Op::Reset)
            }
        } else if self.st.auto && Instant::now() >= self.due {
            self.start(Op::Tick)
        }
    }
}
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
