//! AutoRig — UI Android (egui). Memilih .obj/.fbx, auto-rig, simpan .glb.
use autorig_core::{export_glb, load_model, mesh::Mesh, rig, Options, Rig, UpAxis};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

#[derive(PartialEq, Clone, Copy)]
enum Tab { Files, Options, Preview }

#[derive(PartialEq, Clone, Copy)]
enum View { Front, Side }

struct Done { mesh: Mesh, rig: Rig, out: PathBuf }

struct App {
    tab: Tab,
    view: View,
    dir: PathBuf,
    entries: Vec<(String, bool)>,
    selected: Option<PathBuf>,
    opts: Options,
    status: String,
    busy: bool,
    rx: Option<Receiver<Result<Done, String>>>,
    result: Option<Done>,
}

fn start_dir() -> PathBuf {
    for p in ["/storage/emulated/0", "/sdcard"] {
        if Path::new(p).is_dir() { return PathBuf::from(p); }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"))
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.style_mut(|s| {
            s.spacing.item_spacing = egui::vec2(10.0, 10.0);
            s.spacing.button_padding = egui::vec2(14.0, 10.0);
            s.spacing.interact_size.y = 40.0;
            s.spacing.slider_width = 200.0;
        });
        cc.egui_ctx.set_zoom_factor(1.25);
        let mut a = App { tab: Tab::Files, view: View::Front, dir: start_dir(), entries: vec![], selected: None,
            opts: Options::default(), status: "Pilih file .obj / .fbx".into(), busy: false, rx: None, result: None };
        a.refresh();
        a
    }

    fn refresh(&mut self) {
        self.entries.clear();
        match std::fs::read_dir(&self.dir) {
            Ok(rd) => {
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if name.starts_with('.') { continue; }
                    let is_dir = e.path().is_dir();
                    let ok = is_dir || { let l = name.to_lowercase(); l.ends_with(".obj") || l.ends_with(".fbx") };
                    if ok { self.entries.push((name, is_dir)); }
                }
                self.entries.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.to_lowercase().cmp(&b.0.to_lowercase())));
            }
            Err(e) => self.status = format!("Tidak bisa membuka folder: {e}. Beri izin Penyimpanan / Akses semua file di Setelan > Aplikasi > AutoRig."),
        }
    }

    fn run(&mut self, ctx: &egui::Context) {
        let Some(path) = self.selected.clone() else { return };
        let opts = self.opts.clone();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.busy = true;
        self.status = "Memproses...".into();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = (|| -> Result<Done, String> {
                let mut mesh = load_model(&path)?;
                let rg = rig(&mut mesh, &opts)?;
                let glb = export_glb(&mesh, &rg);
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("model");
                let name = format!("{stem}_rigged.glb");
                let mut cands: Vec<PathBuf> = vec![];
                if let Some(p) = path.parent() { cands.push(p.join(&name)); }
                cands.push(PathBuf::from("/storage/emulated/0/Download").join(&name));
                cands.push(std::env::temp_dir().join(&name));
                for c in cands {
                    if std::fs::write(&c, &glb).is_ok() { return Ok(Done { mesh, rig: rg, out: c }); }
                }
                Err("Gagal menulis file keluaran (izin penyimpanan?)".into())
            })();
            let _ = tx.send(r);
            ctx.request_repaint();
        });
    }

    fn files_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(self.dir.display().to_string());
        ui.horizontal_wrapped(|ui| {
            if ui.button("⬆ Naik").clicked() {
                if let Some(p) = self.dir.parent() { self.dir = p.to_path_buf(); self.refresh(); }
            }
            for (label, p) in [("Internal", "/storage/emulated/0"), ("Download", "/storage/emulated/0/Download")] {
                if ui.button(label).clicked() && Path::new(p).is_dir() { self.dir = PathBuf::from(p); self.refresh(); }
            }
        });
        ui.separator();
        let mut go: Option<PathBuf> = None;
        let mut pick: Option<PathBuf> = None;
        egui::ScrollArea::vertical().max_height(ui.available_height() - 140.0).show(ui, |ui| {
            for (name, is_dir) in &self.entries {
                let sel = self.selected.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy() == name.as_str()).unwrap_or(false)
                    && self.selected.as_ref().and_then(|p| p.parent()) == Some(self.dir.as_path());
                let label = if *is_dir { format!("📁 {name}") } else { format!("📄 {name}") };
                if ui.add_sized([ui.available_width(), 40.0], egui::SelectableLabel::new(sel, label)).clicked() {
                    if *is_dir { go = Some(self.dir.join(name)); } else { pick = Some(self.dir.join(name)); }
                }
            }
        });
        if let Some(d) = go { self.dir = d; self.refresh(); }
        if let Some(p) = pick { self.status = format!("Dipilih: {}", p.file_name().unwrap().to_string_lossy()); self.selected = Some(p); }
    }

    fn options_ui(&mut self, ui: &mut egui::Ui) {
        egui::ComboBox::from_label("Sumbu atas").selected_text(format!("{:?}", self.opts.up)).show_ui(ui, |ui| {
            ui.selectable_value(&mut self.opts.up, UpAxis::Auto, "Auto");
            ui.selectable_value(&mut self.opts.up, UpAxis::Y, "Y");
            ui.selectable_value(&mut self.opts.up, UpAxis::Z, "Z");
        });
        let mut f = match self.opts.facing { None => 0, Some(v) if v > 0.0 => 1, _ => 2 };
        egui::ComboBox::from_label("Arah hadap").selected_text(["Auto", "+Z", "-Z"][f]).show_ui(ui, |ui| {
            ui.selectable_value(&mut f, 0, "Auto");
            ui.selectable_value(&mut f, 1, "+Z");
            ui.selectable_value(&mut f, 2, "-Z");
        });
        self.opts.facing = match f { 0 => None, 1 => Some(1.0), _ => Some(-1.0) };
        ui.add(egui::Slider::new(&mut self.opts.spine_count, 1..=5).text("Tulang spine"));
        ui.checkbox(&mut self.opts.fingers, "Jari tangan (15 tulang/tangan)");
        ui.add(egui::Slider::new(&mut self.opts.smooth_iters, 0..=30).text("Smoothing bobot"));
        ui.add(egui::Slider::new(&mut self.opts.sharpness, 1.0..=8.0).text("Ketajaman bobot"));
        ui.label("Model harus humanoid T-pose / A-pose, menghadap sumbu Z.");
    }

    fn preview_ui(&mut self, ui: &mut egui::Ui) {
        let Some(d) = &self.result else { ui.label("Belum ada hasil. Jalankan Auto-Rig dulu."); return };
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.view, View::Front, "Depan");
            ui.selectable_value(&mut self.view, View::Side, "Samping");
        });
        let (mn, mx) = d.mesh.bounds();
        let avail = ui.available_size();
        let (resp, painter) = ui.allocate_painter(egui::vec2(avail.x, (avail.y - 20.0).max(200.0)), Sense::hover());
        let r = resp.rect;
        painter.rect_filled(r, 4.0, Color32::from_gray(24));
        let (ax, bx) = if self.view == View::Front { (0usize, (mn[0], mx[0])) } else { (2usize, (mn[2], mx[2])) };
        let by = (mn[1], mx[1]);
        let sc = ((r.width() - 20.0) / (bx.1 - bx.0).max(1e-6)).min((r.height() - 20.0) / (by.1 - by.0).max(1e-6));
        let cx = (bx.0 + bx.1) / 2.0;
        let cy = (by.0 + by.1) / 2.0;
        let proj = |p: [f32; 3]| -> Pos2 { Pos2::new(r.center().x + (p[ax] - cx) * sc, r.center().y - (p[1] - cy) * sc) };
        let step = (d.mesh.positions.len() / 15000).max(1);
        for p in d.mesh.positions.iter().step_by(step) {
            painter.circle_filled(proj(*p), 0.8, Color32::from_gray(110));
        }
        for b in &d.rig.bones {
            let col = match b.xsign { 0 => Color32::YELLOW, s if s as f32 * d.rig.landmarks.facing > 0.0 => Color32::LIGHT_GREEN, _ => Color32::LIGHT_BLUE };
            painter.line_segment([proj(b.head), proj(b.tail)], Stroke::new(2.0, col));
            painter.circle_filled(proj(b.head), 2.5, col);
        }
        let _ = Rect::NOTHING;
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        if let Some(rx) = &self.rx {
            if let Ok(r) = rx.try_recv() {
                self.busy = false;
                self.rx = None;
                match r {
                    Ok(d) => {
                        self.status = format!("Selesai: {} tulang → {}", d.rig.bones.len(), d.out.display());
                        self.result = Some(d);
                        self.tab = Tab::Preview;
                    }
                    Err(e) => self.status = format!("Gagal: {e}"),
                }
            }
        }
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(24.0); // status bar
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Files, "File");
                ui.selectable_value(&mut self.tab, Tab::Options, "Opsi");
                ui.selectable_value(&mut self.tab, Tab::Preview, "Preview");
            });
        });
        egui::TopBottomPanel::bottom("bottom").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.label(&self.status);
            ui.add_enabled_ui(self.selected.is_some() && !self.busy, |ui| {
                if ui.add_sized([ui.available_width(), 48.0], egui::Button::new(if self.busy { "⏳ Memproses..." } else { "⚙ Auto-Rig → .glb" })).clicked() {
                    self.run(ctx);
                }
            });
            ui.add_space(16.0); // nav bar
        });
        egui::CentralPanel::default().show(ctx, |ui| match self.tab {
            Tab::Files => self.files_ui(ui),
            Tab::Options => self.options_ui(ui),
            Tab::Preview => self.preview_ui(ui),
        });
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info));
    let options = eframe::NativeOptions {
        event_loop_builder: Some(Box::new(move |b| { b.with_android_app(app); })),
        ..Default::default()
    };
    let _ = eframe::run_native("AutoRig", options, Box::new(|cc| Ok(Box::new(App::new(cc)))));
}
