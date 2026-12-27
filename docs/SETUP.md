# Setup GitHub — Live Wallpaper (Tauri 2, Rust)

Checklist yang harus ada di repo sebelum dua orang mulai ngoding.

## Yang dibutuhkan

**Akun & akses**
- Akun GitHub kamu (owner repo) dan akun GitHub temanmu (username asli, bukan email).
- Repo: public (gratis) atau private (butuh GitHub Pro di salah satu sisi untuk branch protection / CODEOWNERS review wajib — di repo private biasa, aturan branch tetap bisa, tapi review wajib CODEOWNERS butuh Pro).

**Di mesin masing-masing**
- Git
- Rust (`rustup`, toolchain stable) + komponen `rustfmt`, `clippy`
- Node.js LTS + npm
- Microsoft C++ Build Tools (Desktop development with C++)
- WebView2 Runtime (sudah ada di Windows 11; Windows 10 mungkin perlu install)
- Untuk build installer: Wix / NSIS diurus Tauri CLI saat `tauri build`

**Di repo**
- `.github/CODEOWNERS` — isi username asli
- `.github/workflows/ci.yml` — CI `windows-latest`
- `.github/pull_request_template.md` — checklist definisi selesai
- `.github/ISSUE_TEMPLATE/task.md` — template Issues
- `.gitignore` — jangan abaikan `package-lock.json` & `src-tauri/Cargo.lock`
- `docs/API.md` — kontrak yang disetujui berdua

**Tidak butuh secrets.** CI ini tidak manggil API eksternal dan tidak signing build.

## Langkah bikin repo & push

1. Di GitHub: **New repository** → nama `live-wallpaper` → **Create repository** (jangan centang README).
2. Di folder proyek lokal, setelah `npm create tauri-app@latest`:

```bash
cd live-wallpaper
git init
git add .
git commit -m "chore: init tauri project + kontrak API"
git branch -M main
git remote add origin https://github.com/<username-kamu>/live-wallpaper.git
git push -u origin main
```

3. **Settings → Collaborators → Add people** → undang temanmu → tunggu dia accept.
4. **Settings → Branches → Add branch protection rule** untuk `main`:
   - Require a pull request before merging: ON
   - Require approvals: 1
   - Require review from Code Owners: ON
   - Require status checks to pass: ON → pilih check `ci` (muncul setelah CI jalan sekali di PR pertama; kalau belum muncul, push dulu PR dummy)
   - Require branches to be up to date before merging: ON
   - Do not allow bypassing the above settings: ON (kalau ingin admin juga kena)
   - Allow squash merging: ON; Merge commit dimatikan biar history lurus
5. **Org/repo Settings → Actions → General**: Workflow permissions → baca saja; tidak perlu buka tulis.
6. **Projects** → New project → Board → kolom `Todo`, `Doing`, `Review`, `Done`.
7. **Issues** → New issue pakai template `Tugas`. Masukin item ke Project, pindahin statusnya di board.

## Aturan branch & PR (satu sumber)

- `main` selalu bisa dijalankan; **jangan push langsung**.
- Branch: `feat/be-...`, `feat/fe-...`, `fix/...`.
- Satu fitur satu PR kecil → squash merge.
- Review silang: perubahan `/src/` direview @temanmu, `/src-tauri/` direview @kamu, `/docs/API.md` disetujui berdua.
- PR wajib lolos check `ci` (`.github/workflows/ci.yml`).

## Alur temanmu join

```bash
git clone https://github.com/<username-kamu>/live-wallpaper.git
cd live-wallpaper
npm install
npm run tauri dev
```

## Catatan CI

- Runner `windows-latest`, jalan di setiap PR dan push ke `main`.
- Urutan: `npm ci` → `npm run build` → `cargo fmt --check` → `cargo clippy -- -D warnings` → `cargo test` (semua cargo di `src-tauri/`).
- `Cargo.lock` wajib di-commit supaya build CI deterministik.
- `ci.yml` cuma menguji; build installer & rilis dikerjakan terpisah di minggu 5.
