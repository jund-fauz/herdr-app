# 0001. Build dan tes di GitHub Actions, bukan di PC

- Tanggal: 2026-12-16
- Status: diterima (pengguna)

## Konteks

Build release pertama di PC pengguna (i3-1115G4, 2 core) makan 53 menit. Di GitHub Actions, build release dan tes lengkap selesai dalam 27 menit. Kuota Actions pengguna untuk repo private pernah habis, dan Codespaces disimpan untuk Seamlink.

## Keputusan

- Build dan tes lengkap jalan di GitHub Actions lewat `.github/workflows/fork-windows.yml`, dipicu push ke `feat/**`. Fork ini publik, jadi runner standarnya gratis dan tidak memotong kuota repo private.
- Fork harus tetap publik. Kalau dijadikan private, aturan ini ditinjau ulang dulu.
- Jangan pakai Codespaces.
- Jangan build penuh di PC pengguna, kecuali diminta.
- Jangan push ke `master` atau membuka PR di fork ini, karena workflow bawaan upstream ikut jalan.
- Commit yang hanya mengubah catatan diberi `[skip ci]`.
- Artifact memakai `retention-days: 7`.

## Alternatif yang ditolak

- **Build di PC**: lama dan membuat laptop berat. Sesi lain juga sering build di PC yang sama.
- **Claude cloud**: mesinnya Linux, sedangkan app ini butuh compiler dan SDK Windows.
- **Codespaces**: disimpan untuk Seamlink, dan mesinnya juga Linux.
