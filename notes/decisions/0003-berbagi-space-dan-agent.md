# 0003. Berdampingan dengan Herdr resmi, space dan agent dibagi

- Tanggal: 2026-12-16
- Status: diterima (pengguna). Belum dicoba dengan dua app terbuka bersamaan.

## Konteks

Pengguna ingin Herdr Advanced terpasang di samping Herdr resmi, lalu meminta space dan agent-nya sinkron. Herdr menyimpan space, tab, panel, dan agent di core, bukan di jendela app.

## Keputusan

- Nama, app id, dan folder setting terpisah (`~/.config/herdr-advanced`).
- Herdr Advanced memakai sesi core yang sama dengan Herdr resmi, jadi sinkronnya langsung dan dua arah.
- `sync_herdr: false` memberi sesi core sendiri (`HC_SESSION=herdr-advanced`). Setting dibaca saat app dibuka.
- Jangan build dengan `HERDR_APP_RELEASE`, karena app akan memperbarui diri ke rilis resmi.

## Alternatif yang ditolak

- **Menyalin space dan agent antar dua core**: hanya salinan, bisa berbeda, dan agent yang sama jalan dua kali.

## Konsekuensi

- Menutup panel di satu app juga menutupnya di app lain, termasuk agent di dalamnya.
- Dokumen layout harus tetap terbaca oleh app resmi: jangan menambah jenis node atau field yang ditolaknya.
