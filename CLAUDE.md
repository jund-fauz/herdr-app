# Herdr Advanced (fork of herdrdev/herdr-app)

Read AGENTS.md for how the code is built and tested. This file adds the fork's own rules.

**Read `notes/gotchas.md` before starting work**, and add new traps there (symptom, cause, correct approach). Notes are in Indonesian and follow Seamlink's format (`notes/README.md`): decisions in `notes/decisions/NNNN-short-title.md` (never rewritten, only superseded), daily work in `notes/journal/YYYY-MM-DD.md`. Update the index in `notes/README.md` with each new file.

- **New features are on by default**, labelled ", experimental" in Settings, with a switch; a person's "off" is always kept. Same as Seamlink decision 0130 (a feature that is off never gets tested). Set by the user on 2026-12-16.
- Runs beside the official Herdr: own home (`~/.config/herdr-advanced`), name and app id. Spaces and agents are shared through the official app's core session unless `sync_herdr` is false (then `HC_SESSION=herdr-advanced`). Shared means the layout document must stay readable by the official app: no new node types or fields it would reject (`keep_apart` in src/main.rs). Keep it that way when merging `upstream/master`.
- Never build with `HERDR_APP_RELEASE`: it would update itself to the official release.
- Installer: `cargo +stable-x86_64-pc-windows-msvc build --release --locked`, then `scripts\installer-windows.ps1` (writes `dist\HerdrAdvanced-Setup-<version>.exe`). Needs Zig 0.16.0 and libclang.
- Changing Cargo.toml changes its fingerprint in THIRD-PARTY-NOTICES (tests/notices.rs).
- **Build and test on GitHub Actions** (`fork-windows.yml`, started by a push to `feat/**`): the fork is public, so standard runners don't use the Actions quota the user keeps for private repos such as Seamlink. No Codespaces, and no full builds on the user's PC (2 cores, about an hour) unless they ask (2026-12-16). Don't push to `master` or open PRs here: that starts the upstream workflows too. If a local build is ever needed: dot-source `C:\Users\mujad\.cache\herdr-build\env.ps1`.
- **Every installer handed to the user has a new version** (SemVer, the user's global rule; set again 2026-12-17). Before the build, bump `version` in Cargo.toml and Cargo.lock, add the CHANGELOG.md entry (a test wants it on top), and update THIRD-PARTY-NOTICES. The fork has its own version line from 0.2.0 (on Herdr 0.1.21); keep it when merging upstream. Tag the released commit `advanced-v<version>`: a plain `v*` tag starts upstream's release workflow.
