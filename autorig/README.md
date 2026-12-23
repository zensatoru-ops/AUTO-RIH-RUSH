# AutoRig (Rust) — rig humanoid berbasis marker, tanpa Blender

Alur seperti Auto-Rig Pro "Smart": tandai titik kunci di model → rig + skin weight otomatis → ekspor `.glb`.
Model boleh pose apa saja (tidak wajib T/A-pose) dan orientasi apa saja; kerangka dibentuk dari marker + bentuk mesh.

## Struktur
- `autorig-core/` — pustaka + CLI tanpa dependensi, **ada tes** (`cargo test --release`).
  OBJ, FBX biner (+inflate sendiri), marker/frame/simetri, ray picking, graf geodesik, skeleton, skinning, GLB.
- `app/` — UI Android (eframe/egui): viewer 3D orbit, tap untuk menaruh marker, hasil + heatmap bobot per tulang.
- `.github/workflows/build-apk.yml` — build APK di GitHub Actions (artifact `AutoRig-apk`, arm64).

## Marker (mirip Smart)
Wajib: `root` (pusat pinggul), `neck` (pangkal leher), `chin` (dagu), `shoulder`, `hand` (pergelangan), `foot` (pergelangan kaki).
Opsional: `elbow`, `knee` (untuk anggota badan sangat tertekuk). Wajah: `eye`, `brow`, `nose`, `mouth`, `lip_top`, `lip_bottom`, `ear`.
Marker berpasangan cukup di satu sisi (sisi lain dicerminkan; boleh ditempatkan keduanya). Marker sendi (root, neck, shoulder, hand, foot…)
ditaruh dengan ray menembus badan lalu diambil titik tengahnya, jadi tap dari depan sudah berada di tengah penampang.
Marker bisa disimpan/dimuat (`<model>.markers`) dan dipakai CLI.

## Keluaran
Skeleton ±50 tulang tubuh+jari (nama gaya Unity Humanoid), +tulang wajah bila ada marker wajah, +bone bantu IK gaya Unreal
(`ik_foot_root/l/r`, `ik_hand_root/gun/l/r`, tanpa bobot). Skin weight top-4 per vertex. GLB: Y-up, menghadap +Z, kaki di y=0.

## CLI
    cd autorig-core
    cargo run --release -- model.fbx hasil.glb --save-markers model.markers      # tebak marker (T/A-pose)
    cargo run --release -- model.fbx hasil.glb --markers model.markers           # pakai marker hasil koreksi di app

## Build APK
Push ke GitHub → Actions → "Build APK" → unduh artifact. Beri izin File/Penyimpanan ke app di Setelan.

## Cara kerja skinning (ringkas)
Jarak efektif per bone = Euclid bila bone "terlihat" dari vertex (garis tidak menembus permukaan lain), selain itu jarak geodesik
di permukaan ×2.2. Dengan begitu lengan yang menempel badan tidak mencuri bobot badan, pose bebas. Lalu smoothing graf mesh.

## Batasan jujur
- Hanya humanoid dua kaki. Belum: kontrol IK/FK di dalam rig, twist bone, ekspor FBX, FBX ASCII, atlas tekstur/material.
- Siku/lutut diestimasi dari bentuk mesh (akurasi ±4% tinggi); untuk lengan/kaki sangat tertekuk pasang marker `elbow`/`knee`.
- Bone wajah dipasang dari proporsi + marker, belum dipoles seperti face rig penuh Auto-Rig Pro.
- Kode `app/` belum pernah dikompilasi di lingkungan pengembangan (tanpa akses crates.io); kirim log Actions bila ada error.
