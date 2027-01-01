#![windows_subsystem = "windows"]
mod bmc;
mod config;
mod controller;
use config::*;
use controller::*;
use eframe::egui::*;
use std::{path::PathBuf, time::Duration};
const TEAL: Color32 = Color32::from_rgb(0, 119, 109);
const INK: Color32 = Color32::from_rgb(25, 44, 64);
const MUTED: Color32 = Color32::from_rgb(82, 105, 126);
const LIGHT: Color32 = Color32::from_rgb(238, 244, 248);
const RED: Color32 = Color32::from_rgb(185, 51, 30);
fn card() -> Frame {
    Frame::new()
        .fill(Color32::WHITE)
        .inner_margin(15)
        .corner_radius(10)
}
fn title(ui: &mut Ui, s: &str) {
    ui.label(RichText::new(s).size(17.).strong().color(INK));
}
fn button(ui: &mut Ui, s: &str, solid: bool) -> bool {
    ui.add(
        Button::new(RichText::new(s).color(if solid { Color32::WHITE } else { INK }))
            .fill(if solid { TEAL } else { LIGHT })
            .stroke(Stroke::NONE)
            .min_size(vec2(s.chars().count() as f32 * 14. + 16., 31.))
            .corner_radius(6),
    )
    .clicked()
}
fn entry(ui: &mut Ui, label: &str, v: &mut String, w: f32, password: bool) -> bool {
    ui.vertical(|ui| {
        ui.label(label);
        ui.add(
            TextEdit::singleline(v)
                .password(password)
                .background_color(LIGHT)
                .hint_text(if password {
                    "输入密码"
                } else {
                    "请输入"
                })
                .desired_width(w)
                .margin(vec2(7., 6.)),
        )
        .changed()
    })
    .inner
}
fn graph(ui: &mut Ui, c: &mut Config, temp: Option<f32>) {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 216.), Sense::hover());
    let r = Rect::from_min_max(area.min + vec2(42., 14.), area.max - vec2(24., 28.));
    let painter = ui.painter_at(area);
    let xy = |t: f32, s: f32| {
        pos2(
            r.left() + r.width() * t / 100.,
            r.bottom() - r.height() * s / 100.,
        )
    };
    for tick in (0..=100).step_by(20) {
        let v = tick as f32;
        painter.line_segment([xy(0., v), xy(100., v)], Stroke::new(1_f32, LIGHT));
        painter.text(
            xy(0., v) - vec2(8., 0.),
            Align2::RIGHT_CENTER,
            format!("{tick}%"),
            FontId::proportional(12.),
            MUTED,
        );
        painter.text(
            xy(v, 0.) + vec2(0., 9.),
            Align2::CENTER_TOP,
            format!("{tick}°"),
            FontId::proportional(12.),
            MUTED,
        );
    }
    let points = &mut c.curve_points;
    let mut prev = xy(0., points[0].speed);
    for i in 0..=points.len() {
        let p = if i == points.len() {
            xy(100., points[i - 1].speed)
        } else {
            xy(points[i].temperature, points[i].speed)
        };
        painter.add(Shape::convex_polygon(
            vec![prev, p, pos2(p.x, r.bottom()), pos2(prev.x, r.bottom())],
            Color32::from_rgb(215, 244, 238),
            Stroke::NONE,
        ));
        painter.line_segment([prev, p], Stroke::new(3_f32, TEAL));
        prev = p;
    }
    if let Some(t) = temp {
        painter.line_segment(
            [xy(t.min(100.), 0.), xy(t.min(100.), 100.)],
            Stroke::new(2_f32, Color32::from_rgb(245, 151, 61)),
        );
    }
    for i in 0..points.len() {
        let p = xy(points[i].temperature, points[i].speed);
        painter.circle(p, 5., Color32::WHITE, Stroke::new(3_f32, TEAL));
        let resp = ui
            .interact(
                Rect::from_center_size(p, vec2(20., 20.)),
                ui.id().with(i),
                Sense::drag(),
            )
            .on_hover_cursor(CursorIcon::Grab);
        if resp.dragged()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let lo = if i == 0 {
                Point {
                    temperature: 0.,
                    speed: 5.,
                }
            } else {
                Point {
                    temperature: points[i - 1].temperature + 1.,
                    speed: points[i - 1].speed,
                }
            };
            let hi = if i + 1 == points.len() {
                Point {
                    temperature: 100.,
                    speed: 100.,
                }
            } else {
                Point {
                    temperature: points[i + 1].temperature - 1.,
                    speed: points[i + 1].speed,
                }
            };
            points[i].temperature = ((pos.x - r.left()) / r.width() * 100.)
                .round()
                .max(lo.temperature)
                .min(hi.temperature);
            points[i].speed = ((r.bottom() - pos.y) / r.height() * 100.)
                .round()
                .max(lo.speed)
                .min(hi.speed);
        }
        if resp.hovered() || resp.dragged() {
            painter.text(
                p + vec2(0., 12.),
                Align2::CENTER_TOP,
                format!("{}° / {}%", points[i].temperature, points[i].speed),
                FontId::proportional(13.),
                INK,
            );
        }
    }
}
fn presets(ui: &mut Ui, c: &mut Config) {
    ui.horizontal(|ui| {
        ui.add(
            TextEdit::singleline(&mut c.active_preset_name)
                .hint_text("预设名称")
                .background_color(LIGHT)
                .desired_width(104.),
        );
        if button(ui, "保存预设", false) && !c.active_preset_name.trim().is_empty() {
            c.presets.retain(|p| p.name != c.active_preset_name);
            c.presets.push(Preset {
                name: c.active_preset_name.clone(),
                points: c.curve_points.clone(),
            })
        }
        ui.menu_button("加载预设", |ui| {
            if c.presets.is_empty() {
                ui.label("暂无预设");
            }
            for p in &c.presets {
                if ui.button(&p.name).clicked() && valid(&p.points) {
                    c.active_preset_name = p.name.clone();
                    c.curve_points = p.points.clone();
                    ui.close_menu();
                }
            }
        });
        if button(ui, "默认曲线", false) {
            c.curve_points = Config::default().curve_points;
        }
    });
}
fn choose_sensor(ui: &mut Ui, c: &mut Config, label: &str) {
    ui.horizontal(|ui| {
        if ui.selectable_label(c.primary == label, "主选").clicked() {
            c.primary = label.into();
            if c.secondary == label {
                c.secondary.clear();
            }
        }
        if ui
            .add_enabled(
                c.primary != label,
                Button::new("辅助").selected(c.secondary == label),
            )
            .clicked()
        {
            if c.secondary == label {
                c.secondary.clear()
            } else {
                c.secondary = label.into()
            }
        }
    });
}
fn readings(ui: &mut Ui, c: &mut Config, st: &mut State, lock: bool, sensors: &mut bool) {
    if st.sensors.is_empty() {
        return;
    }
    card().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.set_height(62.);
            ui.vertical(|ui| {
                title(ui, "最近读数");
                if button(ui, "查看全部", false) {
                    *sensors = true
                }
            });
            ui.add(Separator::default().vertical().spacing(6.));
            if !st.sensors.iter().any(|s| !s.rpm) {
                ui.colored_label(RED, "仅发现风扇记录，无法选择温度。请查看传感器列表。");
            } else {
                ScrollArea::horizontal()
                    .id_salt("temperature_cards")
                    .max_height(66.)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            for s in st.sensors.iter().filter(|s| !s.rpm) {
                                ui.push_id(&s.label, |ui| {
                                    ui.vertical(|ui| {
                                        ui.set_width(184.);
                                        ui.horizontal(|ui| {
                                            ui.add_sized(
                                                [103., 20.],
                                                Label::new(&s.label).truncate(),
                                            )
                                            .on_hover_text(&s.label);
                                            ui.colored_label(
                                                if s.value.is_some() { TEAL } else { RED },
                                                s.reading(),
                                            )
                                            .on_hover_text(
                                                s.error.as_deref().unwrap_or("最近一次有效读数"),
                                            );
                                        });
                                        ui.add_enabled_ui(!lock, |ui| {
                                            choose_sensor(ui, c, &s.label)
                                        });
                                    })
                                });
                                ui.separator();
                            }
                        });
                    });
            }
        });
    });
    st.sync_temperature(c);
    ui.add_space(6.);
}
fn strategy(ui: &mut Ui, c: &mut Config, st: &mut State) {
    title(ui, "温控策略");
    ui.add_space(6.);
    for (label, v) in [
        ("主传感器", &mut c.primary),
        ("辅助传感器", &mut c.secondary),
    ] {
        ui.horizontal(|ui| {
            ui.label(label);
            let selected = if v.is_empty() {
                "未选择".to_string()
            } else {
                st.sensors
                    .iter()
                    .find(|s| !s.rpm && &s.label == v)
                    .map_or_else(
                        || format!("{}  ·  请刷新", v),
                        |s| format!("{}   {}", v, s.reading()),
                    )
            };
            ComboBox::from_id_salt(label)
                .width(252.)
                .selected_text(selected)
                .show_ui(ui, |ui| {
                    ui.selectable_value(v, String::new(), "未选择");
                    if !st.sensors.iter().any(|s| !s.rpm) {
                        ui.label("请先刷新温度读数");
                    }
                    for s in st.sensors.iter().filter(|s| !s.rpm) {
                        ui.selectable_value(
                            v,
                            s.label.clone(),
                            format!("{}    {}", s.label, s.reading()),
                        );
                    }
                });
        });
    }
    if c.secondary == c.primary {
        c.secondary.clear()
    }
    st.sync_temperature(c);
    ui.add_space(4.);
    Grid::new("limits").spacing([9., 8.]).show(ui, |ui| {
        ui.label("轮询间隔");
        ui.add(
            DragValue::new(&mut c.auto_interval_sec)
                .range(3..=120)
                .suffix(" 秒"),
        );
        ui.label("转速步进");
        ui.add(
            DragValue::new(&mut c.speed_change_threshold)
                .range(1..=50)
                .suffix(" %"),
        );
        ui.end_row();
        ui.label("温度步进");
        ui.add(
            DragValue::new(&mut c.temp_change_threshold)
                .range(1..=20)
                .suffix(" °C"),
        );
        ui.checkbox(&mut c.dynamic, "动态步进");
        ui.end_row();
    });
    ui.separator();
    ui.checkbox(&mut c.emergency_enabled, "高温或骤升时全速运行");
    Grid::new("protection").spacing([9., 8.]).show(ui, |ui| {
        ui.label("高温阈值");
        ui.add(
            DragValue::new(&mut c.emergency_temp)
                .range(35..=100)
                .suffix(" °C"),
        );
        ui.label("恢复温度");
        ui.add(
            DragValue::new(&mut c.emergency_recover_temp)
                .range(10..=95)
                .suffix(" °C"),
        );
        ui.end_row();
        ui.label("单次骤升");
        ui.add(DragValue::new(&mut c.rise).range(1..=50).suffix(" °C"));
        ui.end_row();
    });
}
fn dashboard(ui: &mut Ui, d: &mut Device, sensors: &mut bool) -> Option<Op> {
    let mut op = None;
    let busy = d.busy();
    let lock = busy || d.st.auto;
    let st = &mut d.st;
    let c = &mut d.c;
    ui.horizontal(|ui| {
        ui.label(RichText::new("风扇控制台").size(25.).strong().color(INK));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if busy {
                ui.spinner();
                ui.label("正在与 iDRAC 通信…");
            } else {
                ui.colored_label(
                    if d.fault { RED } else { TEAL },
                    d.log.front().map_or("输入地址并测试连接", String::as_str),
                );
            }
        });
    });
    ui.add_space(6.);
    card().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!lock && !st.controlled, |ui| {
                entry(ui, "设备名称", &mut c.name, 125., false);
                if entry(ui, "iDRAC 地址", &mut c.ip, 161., false) {
                    *st = State::default();
                    c.primary.clear();
                    c.secondary.clear();
                }
                entry(ui, "用户名", &mut c.user, 104., false);
                entry(ui, "密码", &mut c.pass, 127., true);
            });
            ui.add_enabled_ui(!lock, |ui| {
                if button(ui, "测试连接", false) {
                    op = Some(Op::Test)
                }
                if button(ui, "刷新读数", true) {
                    op = Some(Op::Scan)
                }
            });
        });
    });
    ui.add_space(6.);
    readings(ui, c, st, lock, sensors);
    ui.columns(3, |cols| {
        for (col, (label, value)) in cols.iter_mut().zip([
            (
                if c.primary.is_empty() && st.temp.is_some() {
                    "最高温度预览 · 未选主传感器"
                } else {
                    "控制温度"
                },
                st.temp.map_or("— °C".into(), |v| format!("{v:.1} °C")),
            ),
            (
                "已下发占空比",
                st.applied.map_or("— %".into(), |v| format!("{v} %")),
            ),
            ("控制状态", st.mode().into()),
        ]) {
            card().show(col, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(label);
                ui.label(RichText::new(value).size(25.).strong().color(TEAL));
            });
        }
    });
    ui.add_space(6.);
    ui.add_enabled_ui(!lock, |ui| {
        ui.horizontal_top(|ui| {
            let w = ui.available_width() - 410.;
            card().show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(w - 30.);
                    ui.set_min_height(294.);
                    ui.horizontal(|ui| {
                        title(ui, "温度曲线");
                        ui.label("  拖动节点调整转速");
                    });
                    graph(ui, c, st.temp);
                    presets(ui, c);
                });
            });
            card().show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(368.);
                    ui.set_min_height(294.);
                    strategy(ui, c, st);
                });
            });
        });
    });
    ui.add_space(6.);
    card().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!lock, |ui| {
                ui.label("手动转速");
                ui.add(
                    DragValue::new(&mut c.speed_percent)
                        .range(5..=100)
                        .suffix(" %"),
                );
                if button(ui, "应用手动", false) {
                    op = Some(Op::Manual)
                }
            });
            if button(ui, "传感器列表", false) {
                *sensors = true
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(ui, "恢复 BMC 自动", false) {
                    op = Some(Op::Reset)
                }
                ui.add_enabled_ui(!lock, |ui| {
                    if button(
                        ui,
                        if st.auto {
                            "温控运行中"
                        } else {
                            "启动曲线温控"
                        },
                        true,
                    ) {
                        op = Some(Op::Auto)
                    }
                });
            });
        });
    });
    ui.add_space(5.);
    ui.collapsing("运行日志", |ui| {
        for msg in &d.log {
            ui.label(msg);
        }
    });
    op
}
struct App {
    devices: Vec<Device>,
    selected: usize,
    path: PathBuf,
    sensors: bool,
    confirm: Option<&'static str>,
    closing: bool,
    exit: bool,
    notice: String,
    blocked: bool,
}
impl App {
    fn new(ctx: &Context) -> Self {
        let mut fonts = FontDefinitions::default();
        for name in ["msyh.ttc", "Deng.ttf", "simhei.ttf", "simsun.ttc"] {
            if let Ok(bytes) = std::fs::read(format!("C:/Windows/Fonts/{name}")) {
                fonts
                    .font_data
                    .insert("zh".into(), FontData::from_owned(bytes).into());
                for family in fonts.families.values_mut() {
                    family.insert(0, "zh".into())
                }
                break;
            }
        }
        ctx.set_fonts(fonts);
        ctx.set_visuals(Visuals::light());
        ctx.style_mut(|s| {
            s.spacing.item_spacing = vec2(10., 7.);
            s.spacing.button_padding = vec2(10., 5.);
            s.visuals.override_text_color = Some(MUTED);
            s.visuals.selection.bg_fill = TEAL;
            s.visuals.extreme_bg_color = LIGHT;
            s.visuals.widgets.inactive.bg_fill = LIGHT;
            for style in [TextStyle::Body, TextStyle::Button] {
                s.text_styles.insert(style, FontId::proportional(14.));
            }
        });
        let path = std::env::current_exe()
            .unwrap()
            .with_file_name("servers.json");
        let result = load(&path);
        let blocked = result.is_err();
        let notice = if blocked {
            "配置读取失败，已停止写入".into()
        } else {
            "配置保存在程序目录".into()
        };
        let devices = result
            .unwrap_or_else(|_| vec![Config::default()])
            .into_iter()
            .map(Device::new)
            .collect();
        Self {
            devices,
            selected: 0,
            path,
            sensors: false,
            confirm: None,
            closing: false,
            exit: false,
            notice,
            blocked,
        }
    }
    fn save(&mut self) -> bool {
        if self.blocked {
            return false;
        }
        match save(
            &self.path,
            self.devices.iter().map(|d| d.c.clone()).collect(),
        ) {
            Ok(()) => {
                self.notice = "配置已保存".into();
                true
            }
            Err(_) => {
                self.notice = "保存失败，请检查目录权限".into();
                false
            }
        }
    }
    fn dispatch(&mut self, i: usize, op: Op) {
        let ip = self.devices[i].c.ip.trim().parse::<std::net::IpAddr>();
        if ip.is_ok()
            && self
                .devices
                .iter()
                .filter(|v| v.c.ip.trim().parse::<std::net::IpAddr>() == ip)
                .count()
                > 1
            && matches!(op, Op::Manual | Op::Auto)
        {
            self.devices[i].say(Err("设备地址重复，请检查配置".into()))
        } else {
            self.devices[i].start(op)
        }
    }
    fn batch(&mut self, op: Op) {
        for i in 0..self.devices.len() {
            self.dispatch(i, op)
        }
    }
    fn sidebar(&mut self, ui: &mut Ui) {
        ui.visuals_mut().override_text_color = Some(Color32::WHITE);
        ui.add_space(6.);
        ui.label(
            RichText::new("Fan Controller")
                .size(23.)
                .strong()
                .color(Color32::WHITE),
        );
        ui.colored_label(
            Color32::from_rgb(104, 224, 211),
            "DELL    /    IPMI      4.0.1",
        );
        ui.add_space(12.);
        if ui
            .add_sized([184., 35.], Button::new("＋  添加服务器").fill(TEAL))
            .clicked()
        {
            self.selected = self.devices.len();
            self.devices.push(Device::new(Config {
                name: format!("服务器 {}", self.selected + 1),
                ..Config::default()
            }));
        }
        ui.add_space(8.);
        let h = (ui.available_height() - 238.).max(72.);
        ScrollArea::vertical()
            .max_height(h)
            .min_scrolled_height(h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (i, d) in self.devices.iter().enumerate() {
                    let desc = format!(
                        "{}    {}",
                        d.st.mode(),
                        d.st.temp.map_or("— °C".into(), |t| format!("{t:.1} °C"))
                    );
                    let (rect, resp) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 62.), Sense::click());
                    if resp.clicked() {
                        self.selected = i;
                        self.sensors = false
                    }
                    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
                    if i == self.selected || resp.hovered() {
                        p.rect_filled(rect, 7., Color32::from_rgb(43, 69, 89));
                    }
                    p.circle_filled(
                        rect.min + vec2(12., 18.),
                        4.,
                        if d.fault {
                            Color32::LIGHT_RED
                        } else if d.st.controlled {
                            Color32::from_rgb(68, 222, 198)
                        } else {
                            Color32::GRAY
                        },
                    );
                    for (y, text, col) in [
                        (8., &d.c.name, Color32::WHITE),
                        (33., &desc, Color32::LIGHT_BLUE),
                    ] {
                        p.text(
                            rect.min + vec2(24., y),
                            Align2::LEFT_TOP,
                            text,
                            FontId::proportional(14.),
                            col,
                        );
                    }
                }
            });
        ui.label("批量操作");
        ui.horizontal(|ui| {
            if button(ui, "全部检测", false) {
                self.batch(Op::Test)
            }
            if button(ui, "全部刷新", false) {
                self.batch(Op::Scan)
            }
        });
        if button(ui, "应用各机手动转速", false) {
            self.confirm = Some("向各台空闲设备下发手动转速？")
        }
        if button(ui, "全部恢复 BMC 自动", true) {
            self.batch(Op::Reset)
        }
        ui.add_space(6.);
        ui.horizontal(|ui| {
            if button(ui, "保存配置", false) {
                self.save();
            }
            let d = &self.devices[self.selected];
            ui.add_enabled_ui(
                self.devices.len() > 1 && !d.st.controlled && !d.busy(),
                |ui| {
                    if button(ui, "移除", false) {
                        self.confirm = Some("移除所选设备？")
                    }
                },
            );
        });
        ui.colored_label(Color32::LIGHT_BLUE, &self.notice);
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(250));
        for d in &mut self.devices {
            d.poll()
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.exit {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if !self.closing {
                self.confirm = None;
                self.closing = true;
                for d in &mut self.devices {
                    if d.st.controlled || d.busy() {
                        d.start_closing()
                    }
                }
            }
        }
        if self.closing && !self.devices.iter().any(Device::busy) {
            let failed = self.devices.iter().any(|v| v.st.controlled);
            let saved = self.save();
            self.closing = false;
            if failed {
                self.confirm = Some("恢复失败，请立即检查 BMC。仍然退出？")
            } else if !saved {
                self.confirm = Some("配置未保存，仍然退出？")
            } else {
                self.exit = true
            }
        }
        if self.exit {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        let enabled = !self.closing && self.confirm.is_none();
        SidePanel::left("rail")
            .exact_width(218.)
            .resizable(false)
            .frame(Frame::new().inner_margin(16).fill(INK))
            .show(ctx, |ui| {
                ui.add_enabled_ui(enabled, |ui| self.sidebar(ui));
            });
        CentralPanel::default()
            .frame(Frame::new().inner_margin(18).fill(LIGHT))
            .show(ctx, |ui| {
                ScrollArea::both()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_min_width(918.);
                        ui.add_enabled_ui(enabled, |ui| {
                            if let Some(op) =
                                dashboard(ui, &mut self.devices[self.selected], &mut self.sensors)
                            {
                                self.dispatch(self.selected, op)
                            }
                        });
                    });
            });
        Window::new("最近传感器读数")
            .open(&mut self.sensors)
            .vscroll(true)
            .show(ctx, |ui| {
                let d = &mut self.devices[self.selected];
                let edit = enabled && !d.busy() && !d.st.auto;
                if d.st.sensors.is_empty() {
                    ui.label(if d.busy() {
                        "正在读取…"
                    } else {
                        "请先刷新读数"
                    });
                }
                Grid::new("values")
                    .striped(true)
                    .spacing([16., 8.])
                    .show(ui, |ui| {
                        for v in &d.st.sensors {
                            ui.label(&v.label);
                            ui.colored_label(
                                if v.value.is_some() { TEAL } else { RED },
                                v.reading(),
                            );
                            ui.push_id(&v.label, |ui| {
                                if !v.rpm {
                                    ui.add_enabled_ui(edit, |ui| {
                                        choose_sensor(ui, &mut d.c, &v.label)
                                    });
                                } else {
                                    ui.label("风扇");
                                }
                            });
                            ui.label(v.error.as_deref().unwrap_or(""));
                            ui.end_row();
                        }
                    });
                d.st.sync_temperature(&d.c);
            });
        if let Some(q) = self.confirm {
            Window::new("确认操作")
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(q);
                    ui.horizontal(|ui| {
                        if button(ui, "取消", false) {
                            self.confirm = None
                        }
                        if button(ui, "确认", true) {
                            self.confirm = None;
                            if q.starts_with("向") {
                                self.batch(Op::Manual)
                            } else if q.starts_with("移除") {
                                self.devices.remove(self.selected);
                                self.selected = 0;
                            } else {
                                self.exit = true
                            }
                        }
                    });
                });
        }
    }
}
fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1220., 835.])
            .with_min_inner_size([860., 650.]),
        ..Default::default()
    };
    eframe::run_native(
        "Dell Fan Controller 4.0.1",
        opts,
        Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))),
    )
}
