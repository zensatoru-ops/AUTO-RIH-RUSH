# AutoRig (Rust)

Auto-rig mesh humanoid `.obj` / `.fbx` (biner) → `.glb` ber-skeleton + skin weights, jalan di Android (APK) dan CLI desktop.

## Struktur
- `autorig-core/` — pustaka + CLI, **tanpa dependensi** (parser OBJ, parser FBX biner + inflate sendiri, deteksi landmark, skeleton 52 tulang, skinning, ekspor GLB). Ada tes.
- `app/` — UI Android (eframe/egui), memakai core.
- `.github/workflows/build-apk.yml` — build APK di GitHub Actions (artifact `AutoRig-apk`).

## Pakai CLI (desktop / Termux)
    cd autorig-core
    cargo run --release -- model.fbx hasil.glb [--no-fingers] [--spine 3] [--up y|z] [--facing +z|-z] [--iters 8]

## Build APK
Push repo ke GitHub → tab Actions → "Build APK" → unduh artifact. Target: arm64 (aarch64).
Izin penyimpanan: Setelan > Aplikasi > AutoRig > Izin > beri akses File/Penyimpanan (Android 11+: "Akses semua file").

## Algoritma (ringkas)
1. Orientasi otomatis (Y-up, lengan sepanjang X; FBX membaca UpAxis/UnitScale/transform Model).
2. Slicing mesh per tinggi → leher (lebar minimum), selangkangan (celah tengah), ujung tangan, kaki/arah hadap (bentuk telapak).
3. Skeleton dari proporsi + re-center ke penampang mesh. Nama tulang gaya Unity Humanoid (Hips, Spine, Chest, UpperChest, Neck, Head, Left/Right…).
4. Skinning: jarak-ke-segmen berpangkat + aturan anatomi (kiri/kanan, tangan/kaki) + smoothing graf mesh, top-4 bobot.

## Batasan
Hanya humanoid dua kaki T/A-pose menghadap ±Z. Tidak ada kontrol IK/FK, face rig, atau retarget seperti Auto-Rig Pro penuh. Keluaran GLB (bisa diimpor Blender/Unity/Unreal/Godot); ekspor FBX belum ada. FBX ASCII belum didukung.
