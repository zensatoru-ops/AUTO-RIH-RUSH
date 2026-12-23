//! AutoRig — UI Android (egui). Alur: pilih model -> tempatkan marker -> rig -> simpan .glb
use autorig_core::markers::{auto_markers, Frame, Kind, MarkerSet};
use autorig_core::math::*;
use autorig_core::pick::{pick_inside, pick_surface};
use autorig_core::{export_glb, fix_up, load_model, mesh::Mesh, orient, rig_with_markers, Options, Rig, UpAxis};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Sense, Shape, Stroke};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};

#[derive(PartialEq, Clone, Copy)]
enum Tab { Files, Marker, Result, Options }

enum Msg {
    Loaded(Result<(Mesh, PathBuf), String>),
    Rigged(Result<Done, String>),
}

struct Done { mesh: Mesh, rig: Rig, out: PathBuf }

struct Cam { yaw: f32, pitch: f32, zoom: f32, pan: [f32; 2] }
impl Cam { fn new() -> Cam { Cam { yaw: 0.0, pitch: 0.0, zoom: 1.0, pan: [0.0, 0.0] } } }

fn rotm(yaw: f32, pitch: f32) -> [[f32; 3]; 3] {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let ry = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
    let rx = [[1.0, 0.0, 0.0], [0.0, cp, -sp], [0.0, sp, cp]];
    let mut m = [[0.0f32; 3]; 3];
    for i in 0..3 { for j in 0..3 { for k in 0..3 { m[i][j] += rx[i][k] * ry[k][j]; } } }
    m
}
fn mv(m: &[[f32; 3]; 3], v: V3) -> V3 { [dot(m[0], v), dot(m[1], v), dot(m[2], v)] }
fn mtv(m: &[[f32; 3]; 3], v: V3) -> V3 { [m[0][0] * v[0] + m[1][0] * v[1] + m[2][0] * v[2], m[0][1] * v[0] + m[1][1] * v[1] + m[2][1] * v[2], m[0][2] * v[0] + m[1][2] * v[1] + m[2][2] * v[2]] }

struct App {
    tab: Tab,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    dir: PathBuf,
    entries: Vec<(String, bool)>,
    path: Option<PathBuf>,
    mesh: Option<Mesh>,
    markers: MarkerSet,
    active: Kind,
    opts: Options,
    status: String,
    busy: bool,
    done: Option<Done>,
    cam: Cam,
    heat_bone: Option<usize>,
}

fn start_dir() -> PathBuf {
    for p in ["/storage/emulated/0", "/sdcard"] { if Path::new(p).is_dir() { return PathBuf::from(p); } }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"))
}

fn kind_color(k: Kind) -> Color32 {
    if k.face() { Color32::from_rgb(255, 170, 60) } else if k.sided() { Color32::from_rgb(90, 220, 120) } else { Color32::from_rgb(255, 230, 70) }
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.style_mut(|s| {
            s.spacing.item_spacing = egui::vec2(8.0, 8.0);
            s.spacing.button_padding = egui::vec2(12.0, 9.0);
            s.spacing.interact_size.y = 38.0;
        });
        cc.egui_ctx.set_zoom_factor(1.2);
        let (tx, rx) = channel();
        let mut a = App { tab: Tab::Files, tx, rx, dir: start_dir(), entries: vec![], path: None, mesh: None, markers: MarkerSet::default(),
            active: Kind::Root, opts: Options::default(), status: "Pilih file .obj / .fbx".into(), busy: false, done: None, cam: Cam::new(), heat_bone: None };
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
                    let l = name.to_lowercase();
                    if is_dir || l.ends_with(".obj") || l.ends_with(".fbx") { self.entries.push((name, is_dir)); }
                }
                self.entries.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.to_lowercase().cmp(&b.0.to_lowercase())));
            }
            Err(e) => self.status = format!("Tidak bisa membuka folder: {e}. Beri izin File/Penyimpanan di Setelan > Aplikasi > AutoRig."),
        }
    }

    fn load(&mut self, path: PathBuf, ctx: &egui::Context) {
        self.busy = true;
        self.status = "Memuat model...".into();
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = load_model(&path).map(|mut m| { fix_up(&mut m); (m, path) });
            let _ = tx.send(Msg::Loaded(r));
            ctx.request_repaint();
        });
    }

    fn marker_path(&self) -> Option<PathBuf> { self.path.as_ref().map(|p| p.with_extension("markers")) }

    fn run_rig(&mut self, ctx: &egui::Context) {
        let (Some(mesh), Some(path)) = (self.mesh.clone(), self.path.clone()) else { return };
        let (mk, opts, tx, ctx) = (self.markers.clone(), self.opts.clone(), self.tx.clone(), ctx.clone());
        self.busy = true;
        self.status = "Membuat rig...".into();
        std::thread::spawn(move || {
            let r = (|| -> Result<Done, String> {
                let mut m = mesh;
                let rg = rig_with_markers(&mut m, &mk, &opts)?;
                let glb = export_glb(&m, &rg);
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("model");
                let name = format!("{stem}_rigged.glb");
                let mut c: Vec<PathBuf> = vec![];
                if let Some(p) = path.parent() { c.push(p.join(&name)); }
                c.push(PathBuf::from("/storage/emulated/0/Download").join(&name));
                c.push(std::env::temp_dir().join(&name));
                for p in c { if std::fs::write(&p, &glb).is_ok() { return Ok(Done { mesh: m, rig: rg, out: p }); } }
                Err("Gagal menulis .glb (izin penyimpanan?)".into())
            })();
            let _ = tx.send(Msg::Rigged(r));
            ctx.request_repaint();
        });
    }

    fn next_kind(&mut self) {
        for k in Kind::REQUIRED { if !self.markers.is_placed(k) { self.active = k; return; }
        }
    }

    // ---------- viewer 3D (ortografik, orbit) ----------
    fn viewer(&mut self, ui: &mut egui::Ui, result: bool) {
        let mesh: &Mesh = if result { match &self.done { Some(d) => &d.mesh, None => return } } else { match &self.mesh { Some(m) => m, None => { ui.label("Belum ada model."); return } } };
        let size = egui::vec2(ui.available_width(), (ui.available_height() - 4.0).max(220.0));
        let (resp, painter) = ui.allocate_painter(size, Sense::click_and_drag());
        let r = resp.rect;
        painter.rect_filled(r, 4.0, Color32::from_gray(22));

        let (mn, mx) = mesh.bounds();
        let center = [(mn[0] + mx[0]) / 2.0, (mn[1] + mx[1]) / 2.0, (mn[2] + mx[2]) / 2.0];
        let diag = len(sub(mx, mn)).max(1e-6);
        // gestur
        let mt = ui.input(|i| i.multi_touch());
        if let Some(t) = mt {
            self.cam.zoom = (self.cam.zoom * t.zoom_delta).clamp(0.2, 30.0);
            self.cam.pan[0] += t.translation_delta.x;
            self.cam.pan[1] += t.translation_delta.y;
        } else if resp.dragged() {
            let d = resp.drag_delta();
            self.cam.yaw += d.x * 0.01;
            self.cam.pitch = (self.cam.pitch + d.y * 0.01).clamp(-1.5, 1.5);
        }
        if resp.hovered() {
            let sc = ui.input(|i| i.smooth_scroll_delta.y);
            if sc != 0.0 { self.cam.zoom = (self.cam.zoom * (sc * 0.003).exp()).clamp(0.2, 30.0); }
        }
        let rm = rotm(self.cam.yaw, self.cam.pitch);
        let scale = 0.9 * r.width().min(r.height()) / diag * self.cam.zoom;
        let origin = Pos2::new(r.center().x + self.cam.pan[0], r.center().y + self.cam.pan[1]);
        let proj = |p: V3| -> (Pos2, f32) { let v = mv(&rm, sub(p, center)); (Pos2::new(origin.x + v[0] * scale, origin.y - v[1] * scale), v[2]) };

        // heatmap bobot
        let heat: Option<Vec<f32>> = if result { self.heat_bone.and_then(|b| self.done.as_ref().map(|d| {
            d.rig.weights.iter().map(|w| w.iter().filter(|x| x.0 as usize == b).map(|x| x.1).sum::<f32>()).collect()
        })) } else { None };

        let ntri = mesh.indices.len() / 3;
        if ntri <= 60000 {
            let rv: Vec<(Pos2, f32)> = mesh.positions.iter().map(|p| proj(*p)).collect();
            let mut order: Vec<(f32, u32)> = (0..ntri).map(|t| {
                let i = &mesh.indices[t * 3..t * 3 + 3];
                ((rv[i[0] as usize].1 + rv[i[1] as usize].1 + rv[i[2] as usize].1) / 3.0, t as u32)
            }).collect();
            order.sort_unstable_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            let mut em = egui::Mesh::default();
            em.vertices.reserve(ntri * 3);
            for (_, t) in order {
                let i = &mesh.indices[t as usize * 3..t as usize * 3 + 3];
                let (a, b, c) = (mesh.positions[i[0] as usize], mesh.positions[i[1] as usize], mesh.positions[i[2] as usize]);
                let n = mv(&rm, norm(cross(sub(b, a), sub(c, a))));
                let shade = 0.35 + 0.65 * n[2].abs();
                for &vi in i {
                    let g = (150.0 * shade) as u8;
                    let col = match &heat {
                        Some(h) => { let w = h[vi as usize].clamp(0.0, 1.0);
                            Color32::from_rgb(((g as f32) * (1.0 - w) + 255.0 * w * shade) as u8, ((g as f32) * (1.0 - w) + 60.0 * w) as u8, ((g as f32) * (1.0 - w) + 40.0 * w) as u8) }
                        None => Color32::from_gray(g),
                    };
                    em.vertices.push(egui::epaint::Vertex { pos: rv[vi as usize].0, uv: egui::epaint::WHITE_UV, color: col });
                }
            }
            em.indices = (0..em.vertices.len() as u32).collect();
            painter.add(Shape::mesh(em));
        } else {
            let step = (mesh.positions.len() / 25000).max(1);
            for p in mesh.positions.iter().step_by(step) { painter.circle_filled(proj(*p).0, 0.9, Color32::from_gray(130)); }
        }

        // overlay
        if result {
            if let Some(d) = &self.done {
                for (i, b) in d.rig.bones.iter().enumerate() {
                    let col = if !b.deform { Color32::from_rgb(190, 120, 255) } else { match b.xsign { 0 => Color32::YELLOW, 1 => Color32::LIGHT_GREEN, _ => Color32::LIGHT_BLUE } };
                    let w = if Some(i) == self.heat_bone { 4.0 } else { 1.8 };
                    painter.line_segment([proj(b.head).0, proj(b.tail).0], Stroke::new(w, col));
                    painter.circle_filled(proj(b.head).0, 2.5, col);
                }
            }
        } else {
            let fr = self.markers.frame().ok();
            for (k, p) in &self.markers.raw {
                let c = kind_color(*k);
                let q = proj(*p).0;
                painter.circle_filled(q, 6.0, c);
                painter.circle_stroke(q, 7.5, Stroke::new(1.5, Color32::BLACK));
                painter.text(q + egui::vec2(9.0, -9.0), Align2::LEFT_CENTER, k.name(), FontId::proportional(12.0), Color32::WHITE);
                if let (Some(fr), true) = (&fr, k.sided()) {
                    let m = mirror_world(fr, *p);
                    painter.circle_stroke(proj(m).0, 6.0, Stroke::new(1.5, c));
                }
            }
            if resp.clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let vx = (pos.x - origin.x) / scale;
                    let vy = -(pos.y - origin.y) / scale;
                    let o = add(mtv(&rm, [vx, vy, diag * 2.0]), center);
                    let d = mtv(&rm, [0.0, 0.0, -1.0]);
                    let kind = self.active;
                    let hit = if kind.inside() { pick_inside(mesh, o, d) } else { pick_surface(mesh, o, d).map(|p| if kind == Kind::Eye { add(p, mul(d, 0.012 * (mx[1] - mn[1]))) } else { p }) };
                    match hit {
                        Some(p) => match self.markers.place(kind, p) {
                            Ok(()) => { self.status = format!("Marker {} dipasang", kind.name()); self.next_kind(); }
                            Err(e) => self.status = e,
                        },
                        None => self.status = "Tap tidak mengenai model".into(),
                    }
                }
            }
        }
    }

    fn files_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(self.dir.display().to_string());
        ui.horizontal_wrapped(|ui| {
            if ui.button("⬆ Naik").clicked() { if let Some(p) = self.dir.parent() { self.dir = p.to_path_buf(); self.refresh(); } }
            for (l, p) in [("Internal", "/storage/emulated/0"), ("Download", "/storage/emulated/0/Download")] {
                if ui.button(l).clicked() && Path::new(p).is_dir() { self.dir = PathBuf::from(p); self.refresh(); }
            }
        });
        let (mut go, mut pick): (Option<PathBuf>, Option<PathBuf>) = (None, None);
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (name, is_dir) in &self.entries {
                let label = if *is_dir { format!("📁 {name}") } else { format!("📄 {name}") };
                if ui.add_sized([ui.available_width(), 40.0], egui::Button::new(label)).clicked() {
                    if *is_dir { go = Some(self.dir.join(name)); } else { pick = Some(self.dir.join(name)); }
                }
            }
        });
        if let Some(d) = go { self.dir = d; self.refresh(); }
        if let Some(p) = pick { self.load(p, ctx); }
    }

    fn marker_ui(&mut self, ui: &mut egui::Ui) {
        ui.label("Pilih jenis marker, lalu ketuk model. Geser = putar, cubit = zoom/geser. Marker kiri/kanan otomatis simetris.");
        ui.horizontal_wrapped(|ui| {
            for k in Kind::ALL.iter().filter(|k| !k.face()) { self.kind_button(ui, *k); }
        });
        egui::CollapsingHeader::new("Wajah (opsional)").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| { for k in Kind::ALL.iter().filter(|k| k.face()) { self.kind_button(ui, *k); } });
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("🪄 Auto (T/A-pose)").clicked() {
                if let Some(m) = &mut self.mesh {
                    orient(m, UpAxis::Auto);
                    match auto_markers(m) { Ok(mk) => { self.markers = mk; self.status = "Marker otomatis dibuat — periksa & koreksi".into(); } Err(e) => self.status = e }
                }
            }
            if ui.button("🗑 Hapus semua").clicked() { self.markers.clear(); self.active = Kind::Root; }
            if ui.button("💾 Simpan").clicked() {
                if let Some(p) = self.marker_path() { self.status = match std::fs::write(&p, self.markers.to_text()) { Ok(_) => format!("Disimpan: {}", p.display()), Err(e) => e.to_string() }; }
            }
            if ui.button("📂 Muat").clicked() {
                if let Some(p) = self.marker_path() {
                    match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| MarkerSet::from_text(&t)) {
                        Ok(m) => { self.markers = m; self.status = "Marker dimuat".into(); } Err(e) => self.status = e }
                }
            }
        });
        self.viewer(ui, false);
    }

    fn kind_button(&mut self, ui: &mut egui::Ui, k: Kind) {
        let mark = if self.markers.is_placed(k) { "✓ " } else { "" };
        if ui.selectable_label(self.active == k, format!("{mark}{}", k.name())).on_hover_text(k.label()).clicked() { self.active = k; self.status = k.label().to_string(); }
    }

    fn result_ui(&mut self, ui: &mut egui::Ui) {
        let Some(d) = &self.done else { ui.label("Belum ada hasil. Pasang marker lalu tekan Auto-Rig."); return };
        ui.label(format!("{} tulang → {}", d.rig.bones.len(), d.out.display()));
        let names: Vec<String> = d.rig.bones.iter().map(|b| b.name.clone()).collect();
        let cur = self.heat_bone.map(|i| names[i].clone()).unwrap_or_else(|| "(tanpa heatmap)".into());
        egui::ComboBox::from_label("Heatmap bobot").selected_text(cur).height(300.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut self.heat_bone, None, "(tanpa heatmap)");
            for (i, n) in names.iter().enumerate() { if d.rig.bones[i].deform { ui.selectable_value(&mut self.heat_bone, Some(i), n.as_str()); } }
        });
        self.viewer(ui, true);
    }

    fn options_ui(&mut self, ui: &mut egui::Ui) {
        ui.add(egui::Slider::new(&mut self.opts.spine_count, 1..=5).text("Tulang spine"));
        ui.checkbox(&mut self.opts.fingers, "Jari tangan (15 tulang/tangan)");
        ui.checkbox(&mut self.opts.ik_bones, "Bone bantu IK (ik_foot_*, ik_hand_*)");
        ui.add(egui::Slider::new(&mut self.opts.smooth_iters, 0..=30).text("Smoothing bobot"));
        ui.add(egui::Slider::new(&mut self.opts.sharpness, 1.0..=8.0).text("Ketajaman bobot"));
        ui.label("Keluaran: .glb (Y-up, menghadap +Z, kaki di y=0).");
    }
}

fn mirror_world(fr: &Frame, p: V3) -> V3 {
    let l = fr.to_local(p);
    add(fr.o, add(mul(fr.x, -l[0]), add(mul(fr.y, l[1]), mul(fr.z, l[2]))))
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        while let Ok(m) = self.rx.try_recv() {
            self.busy = false;
            match m {
                Msg::Loaded(Ok((mesh, path))) => {
                    self.status = format!("{}: {} vertex", path.file_name().unwrap().to_string_lossy(), mesh.positions.len());
                    self.markers = MarkerSet::default();
                    self.done = None;
                    self.path = Some(path);
                    self.mesh = Some(mesh);
                    self.cam = Cam::new();
                    self.active = Kind::Root;
                    if let Some(p) = self.marker_path() {
                        if let Ok(t) = std::fs::read_to_string(&p) { if let Ok(m) = MarkerSet::from_text(&t) { self.markers = m; } }
                    }
                    self.tab = Tab::Marker;
                }
                Msg::Loaded(Err(e)) => self.status = format!("Gagal memuat: {e}"),
                Msg::Rigged(Ok(d)) => { self.status = format!("Selesai → {}", d.out.display()); self.done = Some(d); self.heat_bone = None; self.cam = Cam::new(); self.tab = Tab::Result; }
                Msg::Rigged(Err(e)) => self.status = format!("Gagal: {e}"),
            }
        }
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(24.0);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Files, "File");
                ui.selectable_value(&mut self.tab, Tab::Marker, "Marker");
                ui.selectable_value(&mut self.tab, Tab::Result, "Hasil");
                ui.selectable_value(&mut self.tab, Tab::Options, "Opsi");
            });
        });
        egui::TopBottomPanel::bottom("bottom").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.label(&self.status);
            let missing = self.markers.missing_required();
            let ready = self.mesh.is_some() && missing.is_empty() && !self.busy;
            if !missing.is_empty() && self.mesh.is_some() { ui.label(format!("Kurang: {}", missing.iter().map(|k| k.name()).collect::<Vec<_>>().join(", "))); }
            ui.add_enabled_ui(ready, |ui| {
                if ui.add_sized([ui.available_width(), 46.0], egui::Button::new(if self.busy { "⏳ Memproses..." } else { "⚙ Auto-Rig → .glb" })).clicked() { self.run_rig(ctx); }
            });
            ui.add_space(14.0);
        });
        egui::CentralPanel::default().show(ctx, |ui| match self.tab {
            Tab::Files => self.files_ui(ui, ctx),
            Tab::Marker => self.marker_ui(ui),
            Tab::Result => self.result_ui(ui),
            Tab::Options => self.options_ui(ui),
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
