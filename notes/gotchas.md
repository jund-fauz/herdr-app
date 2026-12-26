# Jebakan yang sudah pernah ditemui

Baca file ini sebelum mulai kerja. Setiap kali menemukan jebakan baru, tambahkan di sini: gejala, sebab, dan cara yang benar.

## Build

- **Mengubah `Cargo.toml` membuat tes `third_party_notices_are_current_and_complete` gagal.** Sebab: sidik jari file itu dicatat di `THIRD-PARTY-NOTICES`. Perbarui sidik jarinya setiap kali `Cargo.toml` berubah.
- **`cargo` bawaan di PC ini memakai toolchain GNU.** App ini butuh MSVC: pakai `cargo +stable-x86_64-pc-windows-msvc`, Zig 0.16.0, dan libclang. Folder toolchain lama `C:\Users\mujad\.cache\herdr-build` sudah dihapus (2026-12-20); kalau perlu build lokal, siapkan ulang lalu hapus folder target setelahnya.
- **Sesi lain bisa sedang build di PC yang sama.** Sebelum menghentikan `cargo` atau `rustc`, cek proses induknya, dan hentikan hanya milik sendiri.

## Tes

- **`bun run test:scripts` gagal banyak di Windows, juga pada kode resmi** (174 gagal di kode resmi, 172 di fork, daftar tes yang sama). Upstream hanya menjalankannya di Linux. Bandingkan dengan kode resmi sebelum menganggapnya regresi.

## Menjalankan app

- **Sesi Claude sering jalan di dalam Herdr resmi.** Jangan menghentikan app atau core-nya. Untuk uji coba, pakai `HERDR_APP_HOME` dan `HC_SESSION` sementara.
- **Terminal berlabel `herdr.space` yang belum ada di layout langsung ditaruh oleh app Herdr mana pun di core yang sama.** Gejala: susunan panel rusak, id panelnya `adopt:...`. Pasang label setelah layout tersimpan. Kalau dua app menulis layout bersamaan, yang kalah ditimpa seluruhnya.
