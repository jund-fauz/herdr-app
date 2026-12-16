# 0002. Fitur baru nyala bawaan

- Tanggal: 2026-12-16
- Status: diterima (pengguna)
- Terkait: keputusan 0130 di repo Seamlink.

## Konteks

Pengguna meminta pola yang sama dengan Seamlink: fitur yang mati bawaan tidak pernah teruji.

## Keputusan

- Fitur baru nyala bawaan, punya saklar, dan diberi label ", experimental" di Settings.
- Pilihan "mati" dari pengguna selalu dihormati.
- Persetujuan untuk akses sensitif tetap ditanyakan. Contoh: Codex meminta pengguna mempercayai hook-nya sekali, dan itu tidak dilewati.
- Yang pertama memakai aturan ini: `resume_agents` dan `sync_herdr`.

## Konsekuensi

- `resume_agents` menambahkan hook ke setting Claude Code dan Codex saat app pertama kali dibuka.
