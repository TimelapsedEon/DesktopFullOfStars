use crate::{model::*, shell::*};
#[cfg(windows)]
use eframe::egui::*;
#[cfg(not(windows))]
use egui::*;
#[cfg(windows)]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::Ordering,
        mpsc::{self, Receiver, Sender},
    },
    time::{Duration, Instant},
};
const PAPER: [&str; 3] = ["Black", "Observer", "Campsite"];
const MINT: Color32 = Color32::from_rgb(139, 239, 215);
fn fonts(c: &Context) -> Vec<String> {
    let mut list = vec!["Default".to_owned(), "Monospace".to_owned()];
    let mut defs = FontDefinitions::default();
    if let Some(root) = std::env::var_os("WINDIR") {
        for (name, file) in [
            ("Segoe UI", "segoeui.ttf"),
            ("Arial", "arial.ttf"),
            ("Calibri", "calibri.ttf"),
            ("Verdana", "verdana.ttf"),
            ("Consolas", "consola.ttf"),
            ("Georgia", "georgia.ttf"),
            ("Tahoma", "tahoma.ttf"),
            ("Trebuchet MS", "trebuc.ttf"),
            ("Times New Roman", "times.ttf"),
        ] {
            if let Ok(data) = fs::read(PathBuf::from(&root).join("Fonts").join(file)) {
                let mut stack = defs.families[&FontFamily::Proportional].clone();
                defs.font_data
                    .insert(name.into(), FontData::from_owned(data).into());
                stack.insert(0, name.to_owned());
                defs.families.insert(FontFamily::Name(name.into()), stack);
                list.push(name.to_owned());
            }
        }
    }
    c.set_fonts(defs);
    list
}
fn title_font(name: &str, available: &[String], size: f32) -> FontId {
    let family = match name {
        "Monospace" => FontFamily::Monospace,
        "Default" => FontFamily::Proportional,
        other if available.iter().any(|s| s == other) => FontFamily::Name(other.into()),
        _ => FontFamily::Proportional,
    };
    FontId::new(size, family)
}
fn label(s: &str) -> String {
    Path::new(s)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(s)
        .to_owned()
}
fn background(i: usize) -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .join("wallpapers")
        .join(format!("{}.png", PAPER[i]))
}
fn config() -> PathBuf {
    data().join("sky.json")
}
#[cfg(windows)]
pub fn run() -> eframe::Result {
    sta();
    if !start() {
        return Ok(());
    }
    let desktop = !std::env::args().any(|arg| arg == "--preview");
    let opt = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_drag_and_drop(true)
            .with_active(!desktop)
            .with_decorations(!desktop)
            .with_taskbar(!desktop)
            .with_inner_size([1100., 660.])
            .with_min_inner_size([580., 430.])
            .with_transparent(true),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        TITLE,
        opt,
        Box::new(|cc| {
            let hwnd = match cc.window_handle()?.as_raw() {
                RawWindowHandle::Win32(h) => h.hwnd.get() as usize,
                _ => unreachable!(),
            };
            let mut style = (*cc.egui_ctx.style()).clone();
            style.visuals = Visuals::dark();
            style.visuals.window_fill = Color32::from_rgba_unmultiplied(14, 24, 35, 247);
            style.visuals.selection.bg_fill = Color32::from_rgb(32, 110, 105);
            style.visuals.hyperlink_color = MINT;
            cc.egui_ctx.set_style(style);
            let sky: Sky = if config().exists() {
                serde_json::from_slice(&fs::read(config())?)?
            } else {
                Sky::default()
            };
            if sky.wallpaper > 2 || sky.links.iter().any(|&(a, b)| a.max(b) >= sky.stars.len()) {
                return Err("Invalid sky.json indices".into());
            }
            let (tx, rx) = mpsc::channel::<String>();
            let (it, ir) = mpsc::channel();
            let ctx = cc.egui_ctx.clone();
            std::thread::spawn(move || {
                sta();
                while let Ok(path) = rx.recv() {
                    let im = icon(&path);
                    if it.send((path, im)).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            });
            tray(hwnd, true);
            let mut app = App::default();
            app.sky = sky;
            app.fonts = fonts(&cc.egui_ctx);
            app.boot_desktop = desktop;
            if desktop {
                tool_window(hwnd);
                if let Err(e) = cleanup_old_menu() {
                    notice(&format!("Could not remove the old Explorer submenu: {e}"))
                }
            }
            app.hwnd = hwnd;
            app.tx = Some(tx);
            app.ir = Some(ir);
            Ok(Box::new(app))
        }),
    )
}
struct Listing {
    rx: Receiver<Result<Vec<String>, String>>,
    items: Vec<String>,
    status: String,
}
fn listing(path: String, ctx: Context, token: u64) -> Listing {
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let mut prev = None;
        loop {
            let stamp = fs::metadata(&path).and_then(|m| m.modified()).ok();
            if prev != Some(stamp) {
                let result = fs::read_dir(&path)
                    .map(|it| {
                        let mut list: Vec<_> = it
                            .flatten()
                            .filter_map(|e| e.path().into_os_string().into_string().ok())
                            .collect();
                        list.sort_by_cached_key(|s| s.to_lowercase());
                        list
                    })
                    .map_err(|e| e.to_string());
                if tx.send(result).is_err() {
                    break;
                }
                ctx.request_repaint();
                prev = Some(stamp);
            }
            std::thread::sleep(Duration::from_millis(950));
            if ctx
                .data(|d| d.get_temp::<u64>(Id::new("scan")))
                .unwrap_or_default()
                != token
            {
                break;
            }
        }
    });
    Listing {
        rx,
        items: vec![],
        status: "Reading folder…".into(),
    }
}
#[derive(Default)]
struct App {
    sky: Sky,
    hwnd: usize,
    fonts: Vec<String>,
    desktop: bool,
    boot_desktop: bool,
    resize: Option<(usize, Pos2, Rect, bool)>,
    outside: Option<Pos2>,
    pass: bool,
    settings: bool,
    menu: Option<Pos2>,
    edit: Option<(Option<usize>, Star)>,
    open: Option<usize>,
    listing: Option<Listing>,
    wall: Option<(usize, TextureHandle)>,
    drag: Option<(usize, bool, Pos2)>,
    timer: Option<Instant>,
    prev_down: bool,
    click: Option<(Instant, i32, i32)>,
    scan: u64,
    icons: HashMap<String, Option<TextureHandle>>,
    tx: Option<Sender<String>>,
    ir: Option<Receiver<(String, Option<ColorImage>)>>,
    dirty: bool,
    error: String,
    remove: Option<usize>,
}
impl Drop for App {
    fn drop(&mut self) {
        tray(self.hwnd, false);
        if self.dirty {
            self.save()
        }
    }
}
impl App {
    fn save(&mut self) {
        let write = || -> std::io::Result<()> {
            fs::create_dir_all(data())?;
            let t = data().join("sky.tmp");
            fs::write(&t, serde_json::to_vec_pretty(&self.sky)?)?;
            fs::rename(t, config())
        };
        if let Err(e) = write() {
            self.error = e.to_string()
        }
        self.dirty = false;
    }
    fn close(&mut self, c: &Context) {
        self.scan += 1;
        c.data_mut(|d| d.insert_temp(Id::new("scan"), self.scan));
        self.resize = None;
        self.outside = None;
        self.listing = None;
        self.open = None;
        self.menu = None;
        self.remove = None;
    }
    fn act(&mut self, k: usize, p: Pos2, c: &Context, r: Rect) {
        self.close(c);
        self.settings = false;
        self.edit = None;
        match k {
            1..=4 => {
                let kind = [Kind::File, Kind::Folder, Kind::Command, Kind::Container][k - 1];
                self.edit = Some((
                    None,
                    Star::new(
                        kind,
                        (p.x / r.width()).clamp(0.02, 0.98),
                        (p.y / r.height()).clamp(0.02, 0.98),
                    ),
                ))
            }
            5 => self.settings = true,
            6 => {
                self.sky.lines = !self.sky.lines;
                self.dirty = true
            }
            7 => self.settings = true,
            8 => c.send_viewport_cmd(ViewportCommand::Close),
            _ => {}
        }
    }
    fn mode(&mut self, c: &Context, on: bool) {
        self.close(c);
        self.desktop = on;
        monitor(on, c.clone());
        self.settings = false;
        self.drag = None;
        let r = work();
        let f = c.pixels_per_point();
        for cmd in [
            ViewportCommand::Decorations(!on),
            ViewportCommand::OuterPosition(if on {
                pos2(r.left as f32 / f, r.top as f32 / f)
            } else {
                pos2(60., 60.)
            }),
            ViewportCommand::InnerSize(if on {
                vec2((r.right - r.left) as f32 / f, (r.bottom - r.top) as f32 / f)
            } else {
                vec2(1000., 600.)
            }),
            ViewportCommand::WindowLevel(if on {
                WindowLevel::AlwaysOnBottom
            } else {
                WindowLevel::Normal
            }),
            ViewportCommand::MousePassthrough(false),
        ] {
            c.send_viewport_cmd(cmd)
        }
        self.pass = false;
    }
    fn activate(&mut self, i: usize, c: &Context) {
        let same = self.open == Some(i);
        self.close(c);
        let s = &self.sky.stars[i];
        match s.kind {
            Kind::File | Kind::Command => launch(&s.path, &s.args, &s.cwd),
            _ if !same => {
                self.open = Some(i);
                self.timer = Some(Instant::now());
                if s.kind == Kind::Folder {
                    self.listing = Some(listing(s.path.clone(), c.clone(), self.scan))
                }
            }
            _ => {}
        }
    }
    fn panel(&mut self, c: &Context, i: usize, r: Rect) {
        let s = &self.sky.stars[i];
        let mut status = "";
        let list = if let Some(l) = &mut self.listing {
            if let Ok(msg) = l.rx.try_recv() {
                match msg {
                    Ok(v) => {
                        l.items = v;
                        l.status.clear()
                    }
                    Err(e) => {
                        l.status = e;
                        l.items.clear()
                    }
                }
            }
            status = &l.status;
            &l.items
        } else {
            &s.members
        };

        let mut remove = None;
        let mut exit = false;
        let t = (self.timer.unwrap().elapsed().as_secs_f32() / 0.15).min(1.);
        if t < 1. {
            c.request_repaint()
        }
        Area::new("panel".into())
            .fixed_pos(r.min)
            .default_size(r.size())
            .constrain(false)
            .order(Order::Middle)
            .movable(false)
            .show(c, |ui| {
                ui.set_min_size(r.size());
                ui.set_opacity(0.1 + 0.9 * t);
                let p = ui.painter().clone();
                let radius = self.sky.radius.min(24);
                let fill =
                    Color32::from_rgba_unmultiplied(12, 32, 47, (self.sky.opacity * 255.) as u8);
                p.rect_filled(r, radius, fill);
                let height = self.sky.header_size + 15.;
                let strip = Rect::from_min_size(r.min, vec2(r.width(), height));
                let show = !self.sky.hover_header
                    || c.input(|input| input.pointer.hover_pos().is_some_and(|pt| r.contains(pt)));
                let alpha = c.animate_bool_with_time(Id::new(("header", i)), show, 0.12);
                let x =
                    Rect::from_min_size(strip.right_top() - vec2(height, 0.), Vec2::splat(height));
                if alpha > 0. {
                    let corners = CornerRadius {
                        nw: radius,
                        ne: radius,
                        sw: 0,
                        se: 0,
                    };
                    p.rect_filled(
                        strip,
                        corners,
                        Color32::from_black_alpha((94. * alpha) as u8),
                    );
                    let color = Color32::from_white_alpha((255. * alpha) as u8);
                    let title = Rect::from_min_max(strip.min + vec2(12., 0.), x.left_bottom());
                    let font = title_font(&self.sky.header_font, &self.fonts, self.sky.header_size);
                    p.with_clip_rect(title).text(
                        title.left_center(),
                        Align2::LEFT_CENTER,
                        &s.name,
                        font,
                        color,
                    );
                    if s.kind == Kind::Folder
                        && ui
                            .interact(title, Id::new(("folder-title", i)), Sense::click())
                            .on_hover_text("Open in Explorer")
                            .double_clicked()
                    {
                        launch(&s.path, "", "")
                    }
                    let close = ui
                        .interact(x, Id::new(("dismiss", i)), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    let ink = if close.hovered() {
                        Color32::WHITE
                    } else {
                        color
                    };
                    for sign in [-1., 1.] {
                        let d = vec2(4., 4. * sign);
                        p.line_segment([x.center() - d, x.center() + d], Stroke::new(1.4, ink));
                    }
                    exit = close.clicked();
                }
                let contents =
                    Rect::from_min_max(r.min + vec2(16., height + 9.), r.max - vec2(16., 14.));
                ui.scope_builder(UiBuilder::new().max_rect(contents), |ui| {
                    if !status.is_empty() {
                        ui.label(status);
                    } else if list.is_empty() {
                        ui.label(if s.kind == Kind::Container {
                            "Drop files or folders here"
                        } else {
                            "Empty folder"
                        });
                    }
                    let cols = ((r.width() - 45.) / 86.).floor().max(1.) as usize;
                    ScrollArea::vertical()
                        .id_salt(("files", i))
                        .max_height((r.height() - 80.).max(70.))
                        .show_rows(ui, 78., list.len().div_ceil(cols), |ui, rows| {
                            for row in rows {
                                ui.horizontal(|ui| {
                                    for (idx, path) in
                                        list.iter().enumerate().skip(row * cols).take(cols)
                                    {
                                        let (tile, res) =
                                            ui.allocate_exact_size(vec2(78., 78.), Sense::click());
                                        if res.hovered() {
                                            ui.painter().rect_filled(
                                                tile,
                                                9,
                                                Color32::from_white_alpha(24),
                                            );
                                        }
                                        let entry =
                                            self.icons.entry(path.clone()).or_insert_with(|| {
                                                let _ =
                                                    self.tx.as_ref().unwrap().send(path.clone());
                                                None
                                            });
                                        let center = tile.center() - vec2(0., 11.);
                                        if let Some(tex) = entry {
                                            ui.painter().image(
                                                tex.id(),
                                                Rect::from_center_size(center, Vec2::splat(32.)),
                                                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                                Color32::WHITE,
                                            );
                                        } else {
                                            ui.painter().circle_filled(center, 4., MINT);
                                        }
                                        let mut name = label(path);
                                        if name.chars().count() > 11 {
                                            name = format!(
                                                "{}…",
                                                name.chars().take(10).collect::<String>()
                                            )
                                        }
                                        ui.painter()
                                            .with_clip_rect(tile.intersect(ui.clip_rect()))
                                            .text(
                                                center + vec2(0., 26.),
                                                Align2::CENTER_CENTER,
                                                name,
                                                FontId::proportional(12.),
                                                Color32::WHITE,
                                            );
                                        if res.clicked() {
                                            launch(path, "", "")
                                        }
                                        if res.secondary_clicked() {
                                            if let Err(e) = native_menu(self.hwnd, path) {
                                                notice(&e.to_string())
                                            }
                                        }
                                        if s.kind == Kind::Container
                                            && res.hovered()
                                            && ui.input(|i| i.key_pressed(Key::Delete))
                                        {
                                            remove = Some(idx)
                                        }
                                        res.on_hover_text(path);
                                    }
                                });
                            }
                        });
                });
            });
        if let Some(j) = remove {
            self.sky.stars[i].members.remove(j);
            self.dirty = true;
        }
        if exit {
            self.close(c)
        }
    }
    fn panel_input(
        &mut self,
        c: &Context,
        i: usize,
        b: Rect,
        anchor: Pos2,
        at: Pos2,
        pressed: bool,
        held: bool,
        screen: Rect,
    ) {
        let left = b.center().x < anchor.x;
        let grip = if left {
            b.left_bottom() + vec2(16., -16.)
        } else {
            b.right_bottom() - vec2(16., 16.)
        };
        let p = c.layer_painter(LayerId::new(Order::Foreground, Id::new("grip")));
        for d in [-3., 1., 5.] {
            let a = grip + vec2(if left { -d } else { d }, d);
            p.line_segment(
                [a - vec2(0., 6.), a - vec2(if left { -6. } else { 6. }, 0.)],
                Stroke::new(1., Color32::from_white_alpha(145)),
            );
        }
        if at.distance(grip) < 16. || self.resize.is_some() {
            c.set_cursor_icon(if left {
                CursorIcon::ResizeNeSw
            } else {
                CursorIcon::ResizeNwSe
            });
            if pressed {
                self.resize = Some((i, at, b, left))
            }
            if c.input(|input| input.pointer.button_double_clicked(PointerButton::Primary)) {
                self.resize = None;
                self.sky.stars[i].panel_size = None;
                self.dirty = true;
            }
        }
        if let Some((idx, start, old, west)) = self.resize {
            if idx == i && at.x >= 0. && at.y >= 0. {
                let delta = at - start;
                let max_w = if west {
                    old.right() - 8.
                } else {
                    screen.width() - old.left() - 8.
                };
                let size = [
                    (old.width() + if west { -delta.x } else { delta.x })
                        .clamp(280., max_w.max(280.)),
                    (old.height() + delta.y * 2.).clamp(166., (screen.height() - 16.).max(166.)),
                ];
                if delta.length() > 1. {
                    self.sky.stars[i].panel_size = Some(size);
                    self.dirty = true
                }
            }
            if !held {
                self.resize = None
            }
        }
        if b.contains(at) && self.sky.stars[i].kind == Kind::Container {
            if c.input(|input| !input.raw.hovered_files.is_empty()) {
                p.rect_stroke(
                    b.shrink(3.),
                    self.sky.radius,
                    Stroke::new(2., MINT),
                    StrokeKind::Inside,
                );
            }
            let files = c.input(|input| {
                input
                    .raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone()?.into_os_string().into_string().ok())
                    .collect::<Vec<_>>()
            });
            if self.sky.stars[i].add_paths(files) {
                self.dirty = true;
                c.request_repaint();
            }
        }
    }
    fn dialogs(&mut self, c: &Context, r: Rect) {
        if let Some(pos) = self.menu {
            let mut action = 0;
            let picker = Area::new("menu".into())
                .order(Order::Foreground)
                .fixed_pos(pos)
                .movable(false)
                .show(c, |ui| {
                    Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_min_width(190.);
                        for (i, name) in LABELS.iter().take(4).enumerate() {
                            if ui.button(*name).clicked() {
                                action = i + 1
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            action = 9
                        }
                    });
                });
            if picker.response.clicked_elsewhere() && !c.input(|i| i.pointer.secondary_released()) {
                action = 9;
            }
            if action != 0 {
                self.act(action, pos, c, r)
            }
        }
        if let Some((index, s)) = &mut self.edit {
            let mut finish = false;
            let mut cancel = false;
            let mut delete = false;
            Window::new(format!("{:?} star", s.kind))
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(c, |ui| {
                    ui.set_width(385.);
                    ui.label("Hover title");
                    ui.add(TextEdit::singleline(&mut s.name).desired_width(f32::INFINITY));
                    if s.kind != Kind::Container {
                        ui.label(if s.kind == Kind::Command {
                            "Program or script"
                        } else {
                            "Target"
                        });
                        ui.horizontal(|ui| {
                            ui.add(TextEdit::singleline(&mut s.path).desired_width(294.));
                            if ui.button("Browse…").clicked() {
                                if let Some(p) = pick(s.kind == Kind::Folder) {
                                    if s.name.is_empty() {
                                        s.name = label(&p)
                                    }
                                    s.path = p
                                }
                            }
                        });
                        if s.kind == Kind::Command {
                            ui.label("Arguments");
                            ui.text_edit_singleline(&mut s.args);
                            ui.label("Working directory (optional)");
                            ui.text_edit_singleline(&mut s.cwd);
                        }
                    } else {
                        ui.label("Drop files or folders into the open panel.");
                    }
                    ui.separator();
                    ui.horizontal(|ui| {
                        finish = ui
                            .add_enabled(
                                !s.name.trim().is_empty()
                                    && (s.kind == Kind::Container || !s.path.trim().is_empty()),
                                Button::new("Save star"),
                            )
                            .clicked();
                        cancel = ui.button("Cancel").clicked();
                        if let Some(i) = index {
                            if ui
                                .button(if self.remove == Some(*i) {
                                    "Confirm removal"
                                } else {
                                    "Remove star"
                                })
                                .clicked()
                            {
                                if self.remove == Some(*i) {
                                    delete = true
                                } else {
                                    self.remove = Some(*i)
                                }
                            }
                        }
                    });
                });
            if finish {
                if let Some(i) = *index {
                    self.sky.stars[i] = s.clone()
                } else {
                    self.sky.stars.push(s.clone())
                }
                self.dirty = true
            }
            if delete {
                self.sky.remove(index.unwrap());
                self.dirty = true
            }
            if finish || cancel || delete {
                self.edit = None;
                self.remove = None
            }
        }
        if self.settings {
            let mut done = false;
            let mut action = None;
            Window::new("Constellation Desktop").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER,Vec2::ZERO).show(c,|ui|{
 ui.set_width(416.);
 ScrollArea::vertical().max_height((r.height()-85.).max(250.)).show(ui,|ui|{
 ui.label(RichText::new("CREATE STAR").color(MINT));ui.horizontal(|ui|{for(i,k)in ["File","Folder","Command","Container"].iter().enumerate(){if ui.button(*k).clicked(){action=Some(i+1)}}});
 ui.separator();ui.horizontal(|ui|{ui.checkbox(&mut self.sky.lines,"Show lines");ui.checkbox(&mut self.sky.pulse,"Pulse");ui.checkbox(&mut self.sky.twinkle,"Twinkle");});
 ui.add(Slider::new(&mut self.sky.size,0.6..=2.5).text("Star scale"));
 ui.add(Slider::new(&mut self.sky.intensity,0.0..=0.65).text("Twinkle depth"));
 ui.add(Slider::new(&mut self.sky.speed,0.2..=3.).text("Animation speed"));
 ui.separator();ui.checkbox(&mut self.sky.left,"Prefer opening to the left");
 ui.add(Slider::new(&mut self.sky.opacity,0.10..=1.).text("Panel opacity"));
 ui.add(Slider::new(&mut self.sky.radius,0..=24).text("Corner radius"));
 ui.checkbox(&mut self.sky.hover_header,"Show title and close button only on hover");
 ComboBox::from_label("Header font").selected_text(&self.sky.header_font).show_ui(ui,|ui|{
 for name in &self.fonts{ui.selectable_value(&mut self.sky.header_font,name.clone(),RichText::new(name).font(title_font(name,&self.fonts,15.)));}
 });
 ui.add(Slider::new(&mut self.sky.header_size,11.0..=24.).text("Header text size"));
 ui.separator();ui.label(RichText::new("WALLPAPER").color(MINT));
 ui.horizontal(|ui|{for(i,name)in PAPER.iter().enumerate(){ui.selectable_value(&mut self.sky.wallpaper,i,*name);}});
 if ui.button("Apply selection to Windows wallpaper").clicked(){apply_wallpaper(&background(self.sky.wallpaper))}
 ui.separator();
 ComboBox::from_label("Create star · modifier + right-click").selected_text(self.sky.shortcut.label()).show_ui(ui,|ui|{
 for key in [Shortcut::Alt,Shortcut::Ctrl,Shortcut::Shift,Shortcut::AltShift,Shortcut::Off]{ui.selectable_value(&mut self.sky.shortcut,key,key.label());}
 });
 ui.label("Right-drag between stars to link or unlink. Right-click a star to edit. Double-click empty sky to toggle lines.");
 ui.label("Desktop mode uses the current Windows wallpaper. Use the tray icon to return here.");
 });
 ui.separator();ui.horizontal(|ui|{done=ui.button("Done").clicked();if ui.button("Quit").clicked(){c.send_viewport_cmd(ViewportCommand::Close)}});
 });
            if c.input(|i| i.pointer.any_released()) {
                self.dirty = true
            }
            if done {
                self.settings = false;
                self.dirty = true
            }
            if let Some(k) = action {
                self.act(
                    k,
                    r.center() + vec2(0., (self.sky.stars.len() % 6) as f32 * 30. - 80.),
                    c,
                    r,
                )
            }
        }
    }
}
fn shine(p: &Painter, at: Pos2, size: f32, b: f32, tint: Color32) {
    for (r, a) in [
        (4.8, 0.025),
        (3.2, 0.05),
        (2., 0.16),
        (1.3, 0.33),
        (0.85, 0.93),
    ] {
        p.circle_filled(at, r * size, tint.gamma_multiply((b * a).min(1.)));
    }
    p.circle_filled(at, size * 0.49, Color32::WHITE.gamma_multiply(b.min(1.)));
}
#[cfg(windows)]
impl eframe::App for App {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, c: &Context, _: &mut eframe::Frame) {
        self.draw(c)
    }
}
impl App {
    fn draw(&mut self, c: &Context) {
        if self.boot_desktop {
            self.boot_desktop = false;
            self.mode(c, true);
            c.request_repaint();
            return;
        }
        let r = c.screen_rect();
        let w = r.width();
        let h = r.height();
        let (m, l, rt, up, rup, esc, dbl, tm, held) = c.input(|i| {
            (
                i.pointer.hover_pos().unwrap_or(pos2(-500., -500.)),
                i.pointer.primary_pressed(),
                i.pointer.secondary_pressed(),
                i.pointer.primary_released(),
                i.pointer.secondary_released(),
                i.key_pressed(Key::Escape),
                i.pointer.button_double_clicked(PointerButton::Primary),
                i.time as f32,
                i.pointer.any_down(),
            )
        });
        let press = right_press();
        let cmd = ACTION.swap(0, Ordering::AcqRel);
        if cmd != 0 {
            let pos = if self.desktop {
                let (x, y, ..) = cursor();
                let wr = work();
                pos2((x - wr.left) as f32, (y - wr.top) as f32) / c.pixels_per_point()
            } else {
                m
            };
            self.act(cmd, if r.contains(pos) { pos } else { r.center() }, c, r)
        }
        if esc {
            if self.open.is_some() || self.menu.is_some() || self.settings || self.edit.is_some() {
                self.close(c);
                self.edit = None;
                self.settings = false
            } else if self.desktop {
                self.settings = true
            } else {
                self.settings = true
            }
        }
        if c.input(|i| i.key_pressed(Key::F10)) {
            self.settings = true
        }
        while let Ok((path, im)) = self.ir.as_ref().unwrap().try_recv() {
            if let Some(img) = im {
                self.icons
                    .insert(path, Some(c.load_texture("icon", img, Default::default())));
            }
        }
        let p = c.layer_painter(LayerId::background());
        if !self.desktop {
            p.rect_filled(r, 0, Color32::BLACK);
            if self.wall.as_ref().map(|x| x.0) != Some(self.sky.wallpaper) {
                if let Ok(img) = image::open(background(self.sky.wallpaper)) {
                    let im = img.to_rgba8();
                    self.wall = Some((
                        self.sky.wallpaper,
                        c.load_texture(
                            "wallpaper",
                            ColorImage::from_rgba_unmultiplied(
                                [im.width() as _, im.height() as _],
                                &im,
                            ),
                            Default::default(),
                        ),
                    ))
                } else {
                    self.error =
                        "Wallpaper missing. Keep the wallpapers folder beside the executable."
                            .into()
                }
            }
            if let Some((_, t)) = &self.wall {
                p.image(
                    t.id(),
                    r,
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color32::WHITE,
                );
            }
        } else {
            self.wall = None
        }
        let points: Vec<_> = self
            .sky
            .stars
            .iter()
            .map(|s| pos2(s.x * w, s.y * h))
            .collect();
        let hit = |at: Pos2| {
            points
                .iter()
                .enumerate()
                .filter(|(_, pt)| pt.distance(at) < 13.)
                .min_by(|(_, a), (_, b)| a.distance(at).total_cmp(&b.distance(at)))
                .map(|(i, _)| i)
        };
        let panel = self.open.map(|i| {
            let a = points[i];
            let s = &self.sky.stars[i];
            let count = self
                .listing
                .as_ref()
                .map_or(s.members.len(), |l| l.items.len());
            let [pw, ph] = s.dimensions(count);
            let pw = pw.min((w - 16.).max(1.));
            let ph = ph.min((h - 16.).max(1.));
            let (x, y) = place(a.x, a.y, pw, ph, w, h, self.sky.left);
            Rect::from_min_size(pos2(x, y), vec2(pw, ph))
        });
        let modal = self.settings || self.edit.is_some() || self.menu.is_some();
        let over = |at| panel.is_some_and(|b| b.contains(at));
        let mut drop_point = m;
        let keys = if self.desktop {
            modifiers()
        } else {
            c.input(|i| {
                u8::from(i.modifiers.alt)
                    | u8::from(i.modifiers.ctrl) << 1
                    | u8::from(i.modifiers.shift) << 2
            })
        };
        let armed = self.sky.shortcut.matches(keys);
        let create = press.and_then(|(x, y, mask)| {
            let pt = pos2(x as f32, y as f32) / c.pixels_per_point();
            (self.desktop
                && self.sky.shortcut.matches(mask)
                && r.contains(pt)
                && hit(pt).is_none()
                && !over(pt))
            .then_some(pt)
        });
        #[cfg(windows)]
        if !self.desktop && c.input(|i| !i.raw.dropped_files.is_empty()) {
            let (x, y) = client_cursor(self.hwnd);
            drop_point = pos2(x as f32, y as f32) / c.pixels_per_point();
        }
        if self.desktop {
            let (x, y, desk, down) = cursor();
            let wr = work();
            let raw = pos2((x - wr.left) as f32, (y - wr.top) as f32) / c.pixels_per_point();
            drop_point = raw;
            let pass = !armed
                && self.resize.is_none()
                && !modal
                && !held
                && self.drag.is_none()
                && hit(raw).is_none()
                && !over(raw);
            if pass != self.pass {
                self.pass = pass;
                c.send_viewport_cmd(ViewportCommand::MousePassthrough(pass))
            }
            // Explorer starts a file drag outside our window. Wait for release
            // before dismissing a panel and keep it open across Explorer visits.
            if !down && self.prev_down {
                if let Some(start) = self.outside.take() {
                    if desk && pass && raw.distance(start) < 5. {
                        self.close(c)
                    }
                }
            }
            if pass && down && !self.prev_down {
                self.outside = Some(raw);
                if desk && r.contains(raw) {
                    if self.click.is_some_and(|(t, a, b)| {
                        t.elapsed().as_millis() <= double_time() as u128
                            && (a - x).abs() < 5
                            && (b - y).abs() < 5
                    }) {
                        self.sky.lines = !self.sky.lines;
                        self.dirty = true;
                        self.click = None
                    } else {
                        self.click = Some((Instant::now(), x, y))
                    }
                }
            }
            self.prev_down = down;
        }
        if self.sky.lines {
            let bright = if self.sky.pulse {
                73. + (tm * self.sky.speed * 1.7).sin() * 46.
            } else {
                82.
            };
            for &(a, b) in &self.sky.links {
                p.line_segment(
                    [points[a], points[b]],
                    Stroke::new(0.9, Color32::from_white_alpha(bright as u8)),
                );
            }
        }
        let active = hit(m).filter(|_| !modal && !self.pass && !over(m));
        for (i, &at) in points.iter().enumerate() {
            let seed = i as f32 * 37.113 + 0.45;
            let t = tm * self.sky.speed;
            let value = if self.sky.twinkle {
                1. + self.sky.intensity
                    * ((t * (1.4 + seed.cos()) + seed).sin() * 0.7
                        + (t * 3.1 + seed * 4.).sin() * 0.3)
            } else {
                1.
            };
            let zoom = c.animate_bool_with_time(Id::new(("hover", i)), active == Some(i), 0.115);
            if zoom > 0. {
                p.circle_filled(at, 20. * zoom, Color32::from_black_alpha(142));
                p.circle_stroke(
                    at,
                    20. * zoom,
                    Stroke::new(0.8, Color32::from_white_alpha((65. * zoom) as u8)),
                );
            }
            let tint = [
                Color32::WHITE,
                Color32::from_rgb(215, 232, 255),
                Color32::from_rgb(255, 237, 215),
            ][i % 3];
            shine(
                &p,
                at,
                (2.1 + seed.sin() * 0.49) * self.sky.size * (1. + 0.45 * zoom),
                value,
                tint,
            );
        }
        if !self.desktop && points.is_empty() && !modal {
            p.text(
                r.center() - vec2(0., 14.),
                Align2::CENTER_CENTER,
                "Your sky is empty",
                FontId::proportional(23.),
                Color32::WHITE,
            );
            p.text(
                r.center() + vec2(0., 20.),
                Align2::CENTER_CENTER,
                "Right-click to create a star     ·     F10 for settings",
                FontId::proportional(15.),
                Color32::LIGHT_GRAY,
            );
        }
        if !self.error.is_empty() {
            p.text(
                pos2(14., 14.),
                Align2::LEFT_TOP,
                &self.error,
                FontId::proportional(14.),
                Color32::LIGHT_RED,
            );
        }
        if !modal && self.resize.is_none() {
            if let Some(pt) = create {
                self.close(c);
                self.menu = Some(pt);
                c.request_repaint();
            } else if let Some(i) = active {
                c.set_cursor_icon(CursorIcon::PointingHand);
                let a = points[i];
                let gal = p.layout_no_wrap(
                    self.sky.stars[i].name.clone(),
                    FontId::proportional(14.),
                    Color32::WHITE,
                );
                let b = Rect::from_center_size(
                    pos2(
                        a.x.clamp(
                            (gal.size().x / 2. + 9.).min(w / 2.),
                            (w - gal.size().x / 2. - 9.).max(w / 2.),
                        ),
                        a.y + if a.y < 60. { 39. } else { -39. },
                    ),
                    gal.size(),
                );
                p.rect_filled(b.expand2(vec2(8., 4.)), 9, Color32::from_black_alpha(189));
                p.galley(b.min, gal, Color32::WHITE);
                if l || rt {
                    self.drag = Some((i, rt, m))
                }
            } else if !over(m) {
                if l || rt {
                    self.close(c)
                }
                if rt && !self.desktop {
                    self.menu = Some(m)
                }
                if dbl && !self.desktop {
                    self.sky.lines = !self.sky.lines;
                    self.dirty = true
                }
            }
            if let Some((i, right, from)) = self.drag {
                let moved = from.distance(m) > 5.;
                if right && moved {
                    p.line_segment([points[i], m], Stroke::new(1., Color32::WHITE));
                }
                if !right && moved && r.contains(m) {
                    self.sky.stars[i].x = (m.x / w).clamp(0.01, 0.99);
                    self.sky.stars[i].y = (m.y / h).clamp(0.02, 0.98);
                }
                if (if right { rup } else { up }) || !held {
                    self.drag = None;
                    if right && moved {
                        if let Some(j) = active {
                            self.sky.connect(i, j);
                            self.dirty = true
                        }
                    } else if right {
                        self.close(c);
                        self.edit = Some((Some(i), self.sky.stars[i].clone()))
                    } else if moved {
                        self.dirty = true
                    } else {
                        self.activate(i, c)
                    }
                }
            }
        }
        if let (Some(i), Some(b)) = (self.open, panel) {
            self.panel(c, i, b);
            if self.open == Some(i) && !modal {
                self.panel_input(c, i, b, points[i], drop_point, l, held, r);
            }
        }
        self.dialogs(c, r);
        if self.dirty && !held {
            self.save()
        }
        let ms = if (self.sky.twinkle || self.sky.pulse && self.sky.lines) && !points.is_empty() {
            33
        } else {
            250
        };
        c.request_repaint_after(Duration::from_millis(ms));
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;
    #[test]
    fn drag_drop_and_grip() {
        let c = Context::default();
        let mut app = App::default();
        app.sky.stars.push(Star::new(Kind::Container, 0.1, 0.5));
        let b = Rect::from_min_size(pos2(100., 100.), vec2(303., 167.));
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(960., 640.));
        let frame = |a: &mut App, at: Pos2, pressed: bool, held: bool, paths: &[&str]| {
            let input = RawInput {
                screen_rect: Some(screen),
                dropped_files: paths
                    .iter()
                    .map(|s| DroppedFile {
                        path: Some(PathBuf::from(s)),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            };
            let _ = c.run(input, |ctx| {
                a.panel_input(ctx, 0, b, pos2(82., 180.), at, pressed, held, screen)
            });
        };
        frame(&mut app, pos2(50., 50.), false, false, &["ignored"]);
        assert!(app.sky.stars[0].members.is_empty());
        frame(
            &mut app,
            b.center(),
            false,
            false,
            &["D:/a.txt", "D:/Folder", "D:/a.txt"],
        );
        assert_eq!(app.sky.stars[0].members, ["D:/a.txt", "D:/Folder"]);
        let grip = b.right_bottom() - Vec2::splat(16.);
        frame(&mut app, grip, true, true, &[]);
        frame(&mut app, grip + vec2(80., 25.), false, false, &[]);
        assert_eq!(app.sky.stars[0].panel_size, Some([383., 217.]));
        app.dirty = false;
    }
    #[test]
    fn desktop_picker() {
        let ctx = Context::default();
        let mut app = App::default();
        app.desktop = true;
        app.ir = Some(mpsc::channel().1);
        app.fonts = fonts(&ctx);
        let frame = |app: &mut App, mask: u8| {
            PRESS.with(|p| p.set(Some((305, 280, mask))));
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200., 800.))),
                    ..Default::default()
                },
                |c| app.draw(c),
            );
        };
        frame(&mut app, 0);
        assert!(app.menu.is_none());
        frame(&mut app, 1);
        assert_eq!(app.menu, Some(pos2(305., 280.)));
        app.menu = None;
        app.sky.shortcut = Shortcut::Ctrl;
        frame(&mut app, 1);
        assert!(app.menu.is_none());
        frame(&mut app, 2);
        assert_eq!(app.menu, Some(pos2(305., 280.)));
        app.menu = None;
        app.sky.shortcut = Shortcut::Off;
        frame(&mut app, 2);
        assert!(app.menu.is_none());
    }
    #[test]
    fn pointer_sequence() {
        let ctx = Context::default();
        let mut app = App::default();
        app.ir = Some(mpsc::channel().1);
        app.tx = Some(mpsc::channel().0);
        let mut a = Star::new(Kind::Container, 0.9, 0.5);
        a.name = "AI".into();
        a.members.push("example.txt".into());
        app.sky.stars.push(a);
        app.sky.stars.push(Star::new(Kind::Container, 0.1, 0.5));
        let frame = |app: &mut App, x: f32, pressed: bool, button: PointerButton| {
            let pos = pos2(x, 400.);
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200., 800.))),
                events: vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button,
                        pressed,
                        modifiers: Modifiers::default(),
                    },
                ],
                ..Default::default()
            };
            let out = ctx.run(input, |c| app.draw(c));
            assert!(!out.shapes.is_empty());
        };
        use PointerButton::*;
        frame(&mut app, 1080., true, Primary);
        frame(&mut app, 1080., false, Primary);
        assert_eq!(app.open, Some(0));
        frame(&mut app, 900., true, Primary);
        frame(&mut app, 900., false, Primary);
        assert_eq!(app.open, Some(0));
        frame(&mut app, 450., true, Primary);
        frame(&mut app, 450., false, Primary);
        assert_eq!(app.open, None);
        frame(&mut app, 120., true, Secondary);
        frame(&mut app, 1080., false, Secondary);
        assert_eq!(app.sky.links, [(0, 1)]);
        frame(&mut app, 450., true, Secondary);
        frame(&mut app, 450., false, Secondary);
        assert!(app.menu.is_some());
        assert_eq!(app.sky.stars.len(), 2);
        let _ = fs::remove_file(config());
    }
}
