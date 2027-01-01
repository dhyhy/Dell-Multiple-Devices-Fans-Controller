use super::*;

use std::cell::RefCell;

#[derive(Default)]
struct Mock {
    writes: RefCell<Vec<Vec<u8>>>,
    fail: bool,
    missing: bool,
    ten: bool,
    failed_sensor: Option<u8>,
}
impl Transport for Mock {
    fn request(&self, n: u8, cmd: u8, p: &[u8]) -> Res<Vec<u8>> {
        match (n, cmd) {
            (10, 0x22) => Ok(vec![1, 0]),
            (10, 0x23) => {
                assert_eq!(&p[..2], &[1, 0]);
                let num = p[2] + 1;
                let mut data = vec![0u8; 51];
                data[3] = 1;
                data[4] = 46;
                data[5] = 32;
                data[7] = num;
                data[12] = 1;
                data[21] = 1;
                data[24] = 1;
                data[47] = 0xc3;
                data[48..].copy_from_slice(b"CPU");
                if self.ten && num > 4 {
                    data[12] = 4;
                    data[21] = 18;
                    data[29] = 0x20;
                    data[48..].copy_from_slice(b"Fan");
                }
                let mut r = if num == if self.ten { 10 } else { 2 } {
                    vec![255, 255]
                } else {
                    vec![num, 0]
                };
                r.extend_from_slice(&data[p[4] as usize..(p[4] + p[5]) as usize]);
                Ok(r)
            }
            (4, 0x2d) if self.failed_sensor == Some(p[0]) => Err("读取失败".into()),
            (4, 0x2d) => Ok(vec![
                if p[0] == 1 { 45 } else { 65 },
                if self.missing && p[0] == 2 { 96 } else { 64 },
            ]),
            (48, 48) => {
                self.writes.borrow_mut().push(p.to_vec());
                if self.fail && p[0] == 2 {
                    return Err("write".into());
                }
                Ok(vec![])
            }
            _ => panic!("Unexpected request"),
        }
    }
}
fn sample() -> Config {
    Config {
        primary: "CPU · 01".into(),
        secondary: "CPU · 02".into(),
        ..Config::default()
    }
}
#[test]
fn dual_sensor() {
    let m = Mock::default();
    let c = sample();
    let mut st = State::default();
    st.run(&c, Op::Scan, &m).unwrap();
    assert_eq!(st.temp, Some(65.));
    st.run(&c, Op::Auto, &m).unwrap();
    assert_eq!(st.applied, Some(75));
    assert_eq!(m.writes.take(), vec![vec![1, 0], vec![2, 255, 75]]);
    st.run(&c, Op::Tick, &m).unwrap();
    assert!(m.writes.take().is_empty());
}
#[test]
fn missing_secondary() {
    let m = Mock {
        missing: true,
        ..Mock::default()
    };
    let mut st = State::default();
    st.run(&sample(), Op::Scan, &m).unwrap();
    assert!(st.run(&sample(), Op::Auto, &m).is_err());
    assert!(m.writes.take().is_empty());
}
#[test]
fn write_failure() {
    let m = Mock {
        fail: true,
        ..Mock::default()
    };
    let mut st = State::default();
    assert!(st.run(&sample(), Op::Manual, &m).is_err());
    assert!(st.controlled);
    assert_eq!(st.applied, None);
    st.restore(&m).unwrap();
    assert!(!st.controlled);
    assert_eq!(m.writes.take().last().unwrap(), &vec![1, 1]);
}
#[test]
fn emergency() {
    let mut st = State::default();
    let c = sample();
    assert_eq!(st.decide(&c, 75.), Some(100));
    st.applied = Some(100);
    assert_eq!(st.decide(&c, 70.), None);
    assert!(st.emergency);
    assert_eq!(st.decide(&c, 65.), Some(75));
    assert!(!st.emergency);
}
#[test]
fn rapid_rise() {
    let mut st = State::default();
    let c = sample();
    st.decide(&c, 40.);
    assert_eq!(st.decide(&c, 50.), Some(100));
}
#[test]
fn bounds() {
    let m = Mock::default();
    assert!(set(&m, 4).is_err());
    assert!(set(&m, 101).is_err());
    assert!(m.writes.take().is_empty())
}
#[test]
fn curve_validation() {
    let mut c = sample();
    assert!(valid(&c.curve_points));
    assert_eq!(curve(&c.curve_points, 55.), 57.5);
    assert_eq!(curve(&c.curve_points, 110.), 100.);
    c.curve_points.reverse();
    assert!(!valid(&c.curve_points));
}
#[test]
fn step_filter() {
    let mut st = State::default();
    let mut c = sample();
    c.dynamic = true;
    st.applied = st.decide(&c, 55.);
    assert_eq!(st.decide(&c, 56.), None);
}
#[test]
fn round_trip() {
    let path = std::env::temp_dir().join(format!("dfc-test-{}.json", std::process::id()));
    let mut c = sample();
    c.pass = "demo-password!中文".into();
    c.presets.push(Preset {
        name: "测试".into(),
        points: c.curve_points.clone(),
    });
    save(&path, vec![c.clone(), sample()]).unwrap();
    assert!(
        !std::fs::read_to_string(&path)
            .unwrap()
            .contains("demo-password")
    );
    let list = load(&path).unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].pass, c.pass);
    assert_eq!(list[0].presets[0].points, c.curve_points);
    std::fs::remove_file(path).unwrap()
}
#[test]
fn no_connection_without_credentials() {
    assert!(
        Bmc::open(&Config {
            ip: "192.0.2.1".into(),
            ..sample()
        })
        .is_err()
    );
}
#[test]
fn ten_sensor_preview_does_not_select_or_control() {
    let m = Mock {
        ten: true,
        ..Mock::default()
    };
    let c = Config::default();
    let mut st = State::default();
    let msg = st.run(&c, Op::Test, &m).unwrap();
    assert!(msg.contains("4/4") && msg.contains("风扇 6"));
    assert_eq!(st.sensors.len(), 10);
    assert_eq!(st.sensors[4].reading(), "6500 RPM");
    assert_eq!(st.temp, Some(65.));
    assert!(c.primary.is_empty() && !st.controlled && !st.auto);
    assert!(temperature(&c, &st.sensors).is_err());
    assert!(m.writes.take().is_empty());
}
#[test]
fn failed_channel_is_isolated() {
    let m = Mock {
        ten: true,
        failed_sensor: Some(2),
        ..Mock::default()
    };
    let mut c = sample();
    let mut st = State::default();
    let msg = st.run(&c, Op::Scan, &m).unwrap();
    assert!(msg.contains("3/4"));
    assert_eq!(st.sensors.len(), 10);
    assert_eq!(st.sensors[1].error.as_deref(), Some("读取失败"));
    assert!(st.temp.is_none());
    c.secondary.clear();
    st.sync_temperature(&c);
    assert_eq!(st.temp, Some(45.));
    assert!(m.writes.take().is_empty());
}
#[test]
fn select_temperature_from_rendered_dashboard() {
    use eframe::egui::*;
    let m = Mock {
        ten: true,
        ..Mock::default()
    };
    let mut d = Device::new(Config::default());
    let mut other = Device::new(Config::default());
    for v in [&mut d, &mut other] {
        v.st.run(&v.c, Op::Scan, &m).unwrap();
    }
    let ctx = Context::default();
    let frame = |d: &mut Device, events: Vec<Event>| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(990., 850.))),
            events,
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                ScrollArea::both()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        crate::dashboard(ui, d, &mut false);
                    });
            });
        });
        out.shapes
            .into_iter()
            .filter_map(|item| match item.shape {
                Shape::Text(t) => Some((t.galley.text().to_string(), t.pos + t.galley.size() / 2.)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let click = |dev: &mut Device, name: &str, index: usize| {
        let labels = frame(dev, vec![]);
        let pos = labels
            .iter()
            .filter(|(s, _)| s == name)
            .nth(index)
            .expect("button")
            .1;
        assert!(pos.x < 990. && pos.y < 850., "{pos:?}");
        frame(dev, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(
                dev,
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
    };
    frame(&mut d, vec![]);
    let labels = frame(&mut d, vec![]);
    assert!(labels.iter().any(|(s, p)| s == "45.0 °C" && p.y < 450.));
    click(&mut d, "主选", 0);
    assert_eq!(d.c.primary, "CPU · 01");
    assert_eq!(d.st.temp, Some(45.));
    click(&mut d, "辅助", 1);
    assert_eq!(d.c.secondary, "CPU · 02");
    assert_eq!(d.st.temp, Some(65.));
    frame(&mut other, vec![]);
    assert!(other.c.primary.is_empty());
    click(&mut d, "辅助", 1);
    assert!(d.c.secondary.is_empty());
    assert_eq!(d.st.temp, Some(45.));
    click(&mut d, "CPU · 01   45.0 °C", 0);
    frame(&mut d, vec![]);
    click(&mut d, "CPU · 03    65.0 °C", 0);
    assert_eq!(d.c.primary, "CPU · 03");
    assert_eq!(d.st.temp, Some(65.));
    assert!(m.writes.take().is_empty());
}
