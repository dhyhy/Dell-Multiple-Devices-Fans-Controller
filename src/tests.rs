use super::*;

use std::cell::RefCell;

#[derive(Default)]
struct Mock {
    writes: RefCell<Vec<Vec<u8>>>,
    fail: bool,
    missing: bool,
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
                let mut r = if num == 2 { vec![255, 255] } else { vec![1, 0] };
                r.extend_from_slice(&data[p[4] as usize..(p[4] + p[5]) as usize]);
                Ok(r)
            }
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
