//! Claude Code and Codex come back in their conversations after a reboot.
//!
//! The core already restarts a kept terminal's program when that program said
//! how (OSC 7577). These two don't say it themselves, but both run hooks that
//! know the session id. `resume_agents` in settings.json adds a hook to each;
//! the hook is this binary (`herdr-app resume-hook <agent>`), which writes the
//! report to the agent's terminal. Outside a core terminal it does nothing.

use base64::Engine;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};

pub const HOOK: &str = "resume-hook";
/// SessionStart covers start, resume, /clear and compaction. A prompt is what
/// gives a new session something to resume. Session ends need no hook: the
/// core notices the exit itself, and must not be told to forget on shutdown.
const EVENTS: [&str; 2] = ["SessionStart", "UserPromptSubmit"];
/// The core ignores longer reports.
const MAX_REPORT: usize = 8192;
const MAX_ARGS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Agent {
    Claude,
    Codex,
}

/// How a flag of the running agent is carried over.
#[derive(Clone, Copy, PartialEq)]
enum Flag {
    Plain,
    Value,
    /// Every following word up to the next flag.
    Many,
}

impl Agent {
    const ALL: [Agent; 2] = [Agent::Claude, Agent::Codex];

    fn name(self) -> &'static str {
        match self {
            Agent::Claude => "claude",
            Agent::Codex => "codex",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.name() == name)
    }

    /// Flags that shape the session. Prompts, and flags that pick or fork a
    /// session, are left out: the report names the session itself.
    fn flag(self, name: &str) -> Option<Flag> {
        Some(match (self, name) {
            (
                Agent::Claude,
                "--dangerously-skip-permissions" | "--allow-dangerously-skip-permissions" | "--verbose" | "--ide"
                | "--chrome" | "--no-chrome" | "--strict-mcp-config" | "--disable-slash-commands" | "--restricted"
                | "--safe-mode" | "--ax-screen-reader" | "--brief",
            ) => Flag::Plain,
            (
                Agent::Claude,
                "--model" | "--fallback-model" | "--permission-mode" | "--effort" | "--agent" | "--agents" | "--settings"
                | "--setting-sources" | "--system-prompt" | "--append-system-prompt" | "--plugin-dir" | "--autocompact",
            ) => Flag::Value,
            (
                Agent::Claude,
                "--add-dir" | "--mcp-config" | "--allowedTools" | "--allowed-tools" | "--disallowedTools"
                | "--disallowed-tools" | "--tools" | "--betas",
            ) => Flag::Many,
            (
                Agent::Codex,
                "--no-daemon" | "--oss" | "--approve-for-me" | "--search" | "--no-alt-screen" | "--yolo"
                | "--dangerously-bypass-approvals-and-sandbox" | "--strict-config",
            ) => Flag::Plain,
            (
                Agent::Codex,
                "-c" | "--config" | "--enable" | "--disable" | "-m" | "--model" | "--local-provider" | "-p" | "--profile"
                | "-s" | "--sandbox" | "-a" | "--ask-for-approval" | "-C" | "--cd" | "--add-dir",
            ) => Flag::Value,
            _ => return None,
        })
    }

    /// A one-shot or background run isn't a window to bring back.
    fn interactive(self, args: &[String]) -> bool {
        match self {
            Agent::Claude => !args.iter().any(|a| matches!(a.as_str(), "-p" | "--print" | "--bg" | "--background")),
            Agent::Codex => !args.iter().any(|a| matches!(a.as_str(), "exec" | "e" | "review" | "app-server" | "mcp" | "cloud")),
        }
    }

    fn kept_flags(self, args: &[String]) -> Vec<String> {
        let mut kept = Vec::new();
        let mut rest = args.iter().peekable();
        while let Some(arg) = rest.next() {
            if arg == "--" {
                break;
            }
            let (name, joined) = arg.split_once('=').map_or((arg.as_str(), false), |(name, _)| (name, true));
            let Some(flag) = self.flag(name) else { continue };
            if joined || flag == Flag::Plain {
                kept.push(arg.clone());
                continue;
            }
            let mut values = Vec::new();
            while let Some(value) = rest.next_if(|v| values.is_empty() && flag == Flag::Value || !v.starts_with('-')) {
                values.push(value.clone());
                if flag == Flag::Value {
                    break;
                }
            }
            if !values.is_empty() {
                kept.push(arg.clone());
                kept.append(&mut values);
            }
        }
        kept
    }

    /// The command that brings this session back.
    fn command(self, flags: &[String], session: Option<&str>) -> Vec<String> {
        let mut argv = vec![self.name().to_string()];
        argv.extend_from_slice(flags);
        if let Some(id) = session {
            argv.push(if self == Agent::Claude { "--resume" } else { "resume" }.into());
            argv.push(id.into());
        }
        argv
    }

    fn config(self) -> Option<PathBuf> {
        let (var, dir, file) = match self {
            Agent::Claude => ("CLAUDE_CONFIG_DIR", ".claude", "settings.json"),
            Agent::Codex => ("CODEX_HOME", ".codex", "hooks.json"),
        };
        let dir = match std::env::var_os(var).filter(|v| !v.is_empty()) {
            Some(dir) => PathBuf::from(dir),
            None => PathBuf::from(std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?).join(dir),
        };
        Some(dir.join(file))
    }

    fn hook(self, exe: &str) -> Value {
        match self {
            // No shell in between: the same on every system, and faster.
            Agent::Claude => json!({"type": "command", "command": exe, "args": [HOOK, "claude"], "timeout": 10}),
            Agent::Codex => {
                let quoted = if cfg!(windows) {
                    if exe.contains(' ') { format!("\"{exe}\"") } else { exe.to_string() }
                } else {
                    format!("'{}'", exe.replace('\'', r"'\''"))
                };
                json!({"type": "command", "command": format!("{quoted} {HOOK} codex"), "timeout": 10})
            }
        }
    }
}

// ---- The hook ------------------------------------------------------------

/// `herdr-app resume-hook <agent>`. Silent and successful whatever happens:
/// an agent shows a failing hook to the person, and reads a prompt hook's output.
pub fn run_hook(agent: Option<&str>) {
    let Some(agent) = agent.and_then(Agent::from_name) else { return };
    let Some(token) = std::env::var("OSC7577_TOKEN").ok().filter(|t| !t.is_empty()) else { return };
    let mut input = String::new();
    if std::io::stdin().take(16 << 20).read_to_string(&mut input).is_err() {
        return;
    }
    let Ok(input) = serde_json::from_str::<Value>(&input) else { return };
    let Some((pid, args)) = find_agent(agent) else { return };
    if !agent.interactive(&args) {
        return;
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if let Some(report) = report(&agent.command(&agent.kept_flags(&args), session(&input)), pid, now, &token)
        .or_else(|| report(&agent.command(&[], session(&input)), pid, now, &token))
    {
        platform::write_terminal(pid, &report);
    }
}

/// The session to resume, once there is one: a session nobody has written in
/// isn't saved, and resuming it fails.
fn session(input: &Value) -> Option<&str> {
    let id = input["session_id"].as_str()?;
    let empty = input["hook_event_name"] == "SessionStart" && matches!(input["source"].as_str(), Some("startup" | "clear"));
    let safe = !id.is_empty() && !id.starts_with('-') && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b));
    (!empty && safe).then_some(id)
}

fn report(argv: &[String], pid: u32, time: u64, token: &str) -> Option<String> {
    if argv.len() > MAX_ARGS || argv.iter().any(|a| a.chars().any(char::is_control)) {
        return None;
    }
    let argv: Vec<String> = argv.iter().map(|a| base64::engine::general_purpose::STANDARD.encode(a)).collect();
    let body = format!("pid={pid}:time={time}:argv={}", argv.join(","));
    let mac: String = Sha256::digest(format!("{body}:{token}")).iter().map(|b| format!("{b:02x}")).collect();
    let report = format!("\x1b]7577;{body}:mac={mac}\x1b\\");
    (report.len() <= MAX_REPORT).then_some(report)
}

/// The agent this hook runs under, and its arguments.
fn find_agent(agent: Agent) -> Option<(u32, Vec<String>)> {
    let mut pid = std::process::id();
    for _ in 0..16 {
        pid = platform::parent(pid)?;
        let (image, argv) = platform::program(pid)?;
        if let Some(args) = agent_args(agent, &image, &argv) {
            return Some((pid, args));
        }
    }
    None
}

fn agent_args(agent: Agent, image: &str, argv: &[String]) -> Option<Vec<String>> {
    let base = |path: &str| path.rsplit(['/', '\\']).next().unwrap_or_default().to_ascii_lowercase();
    // A prefix: an agent that updated itself runs on from `claude.exe.old.…`.
    let named = |path: &str| base(path).starts_with(agent.name());
    if named(image) || argv.first().is_some_and(|a| named(a)) {
        return Some(argv.get(1..).unwrap_or_default().to_vec());
    }
    let script = argv.get(1)?;
    let interpreter = ["node", "bun"].contains(&base(image).trim_end_matches(".exe"));
    (interpreter && script.to_ascii_lowercase().contains(agent.name())).then(|| argv[2..].to_vec())
}

#[cfg(windows)]
mod platform {
    use std::mem::{size_of, zeroed};
    use std::ptr::{null, null_mut};
    use windows_sys::Wdk::System::Threading::{NtQueryInformationProcess, ProcessBasicInformation, ProcessCommandLineInformation};
    use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE, LocalFree, UNICODE_STRING};
    use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
    use windows_sys::Win32::System::Console::{
        AttachConsole, ENABLE_PROCESSED_OUTPUT, ENABLE_VIRTUAL_TERMINAL_PROCESSING, FreeConsole, GetConsoleMode, SetConsoleMode, WriteConsoleW,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_BASIC_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };
    use windows_sys::Win32::UI::Shell::CommandLineToArgvW;

    struct Handle(HANDLE);

    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: owned, and valid since it was opened.
            unsafe { CloseHandle(self.0) };
        }
    }

    fn open(pid: u32) -> Option<Handle> {
        // SAFETY: no pointers; a null result is refused.
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        (!handle.is_null()).then_some(Handle(handle))
    }

    pub fn parent(pid: u32) -> Option<u32> {
        let process = open(pid)?;
        // SAFETY: plain data the call fills in, with its own size.
        let basic = unsafe {
            let mut basic: PROCESS_BASIC_INFORMATION = zeroed();
            let size = size_of::<PROCESS_BASIC_INFORMATION>() as u32;
            let status = NtQueryInformationProcess(process.0, ProcessBasicInformation, (&raw mut basic).cast(), size, null_mut());
            if status != 0 {
                return None;
            }
            basic
        };
        Some(basic.InheritedFromUniqueProcessId as u32).filter(|&p| p != 0 && p != pid)
    }

    pub fn program(pid: u32) -> Option<(String, Vec<String>)> {
        let process = open(pid)?;
        let mut image = vec![0u16; 32768];
        let mut len = image.len() as u32;
        // SAFETY: `len` is the buffer's length in UTF-16 units.
        if unsafe { QueryFullProcessImageNameW(process.0, 0, image.as_mut_ptr(), &mut len) } == 0 {
            return None;
        }
        let image = String::from_utf16_lossy(&image[..len as usize]);
        Some((image, arguments(&process).unwrap_or_default()))
    }

    fn arguments(process: &Handle) -> Option<Vec<String>> {
        // A UNICODE_STRING, then the text it points to: at most 64 KiB. u64s keep it aligned.
        let mut buffer = vec![0u64; (size_of::<UNICODE_STRING>() + 65536).div_ceil(8)];
        let size = (buffer.len() * 8) as u32;
        // SAFETY: the buffer outlives every read of the string inside it, and
        // CommandLineToArgvW's block is copied before it is freed.
        unsafe {
            if NtQueryInformationProcess(process.0, ProcessCommandLineInformation, buffer.as_mut_ptr().cast(), size, null_mut()) != 0 {
                return None;
            }
            let text = &*buffer.as_ptr().cast::<UNICODE_STRING>();
            if text.Buffer.is_null() || text.Length == 0 {
                return None;
            }
            let mut line = std::slice::from_raw_parts(text.Buffer, text.Length as usize / 2).to_vec();
            line.push(0);
            let mut count = 0;
            let argv = CommandLineToArgvW(line.as_ptr(), &mut count);
            if argv.is_null() {
                return None;
            }
            let args = (0..count as usize)
                .map(|i| {
                    let arg = *argv.add(i);
                    let len = (0..).take_while(|&n| *arg.add(n) != 0).count();
                    String::from_utf16_lossy(std::slice::from_raw_parts(arg, len))
                })
                .collect();
            LocalFree(argv.cast());
            Some(args)
        }
    }

    pub fn write_terminal(pid: u32, text: &str) {
        let name: Vec<u16> = "CONOUT$\0".encode_utf16().collect();
        let text: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: the strings outlive the calls; every handle is checked first.
        unsafe {
            // The agent gave its hook no console, or a hidden one: use the agent's.
            FreeConsole();
            if AttachConsole(pid) == 0 {
                return;
            }
            let out = CreateFileW(
                name.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                0,
                null_mut(),
            );
            if out == INVALID_HANDLE_VALUE {
                return;
            }
            let out = Handle(out);
            let vt = ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING;
            let mut mode = 0;
            if GetConsoleMode(out.0, &mut mode) == 0 || (mode & vt != vt && SetConsoleMode(out.0, mode | vt) == 0) {
                return;
            }
            let mut written = 0;
            // One call, so the agent's own drawing can't land inside it.
            WriteConsoleW(out.0, text.as_ptr(), text.len() as u32, &mut written, null());
            if mode & vt != vt {
                SetConsoleMode(out.0, mode);
            }
        }
    }
}

#[cfg(unix)]
mod platform {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;

    fn ps(pid: u32, field: &str) -> Option<String> {
        let out = std::process::Command::new("ps").args(["-o", field, "-p", &pid.to_string()]).output().ok()?;
        let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
        (out.status.success() && !text.is_empty()).then_some(text)
    }

    pub fn parent(pid: u32) -> Option<u32> {
        ps(pid, "ppid=")?.parse().ok().filter(|&p| p > 1 && p != pid)
    }

    pub fn program(pid: u32) -> Option<(String, Vec<String>)> {
        Some((ps(pid, "comm=")?, arguments(pid)))
    }

    #[cfg(target_os = "linux")]
    fn arguments(pid: u32) -> Vec<String> {
        let raw = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
        let raw = raw.strip_suffix(b"\0").unwrap_or(&raw);
        raw.split(|&b| b == 0).map(|a| String::from_utf8_lossy(a).into_owned()).collect()
    }

    /// Without /proc, arguments with spaces come apart here.
    #[cfg(not(target_os = "linux"))]
    fn arguments(pid: u32) -> Vec<String> {
        ps(pid, "args=").unwrap_or_default().split_whitespace().map(String::from).collect()
    }

    pub fn write_terminal(pid: u32, text: &str) {
        // Hooks have no terminal of their own: open the agent's by name.
        let Some(tty) = ps(pid, "tty=").filter(|t| !t.starts_with('?')) else { return };
        let file = std::fs::OpenOptions::new().write(true).custom_flags(libc::O_NOCTTY | libc::O_NONBLOCK).open(format!("/dev/{tty}"));
        if let Ok(mut file) = file {
            let _ = file.write_all(text.as_bytes());
        }
    }
}

// ---- Adding and removing the hooks ---------------------------------------

/// Makes both agents' hooks match `resume_agents`. An agent that was never
/// set up here (no config folder) is left alone.
pub fn sync(on: bool) -> Result<(), String> {
    // On by default, and tests open windows: they must not edit this person's agents.
    if cfg!(test) {
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = exe.to_str().ok_or("Herdr's own path isn't readable text")?;
    let failed: Vec<String> = Agent::ALL
        .into_iter()
        .filter_map(|agent| {
            let path = agent.config()?;
            let hook = on.then(|| agent.hook(exe));
            sync_file(&path, hook).err().map(|e| format!("{}: {e}", path.display()))
        })
        .collect();
    if failed.is_empty() { Ok(()) } else { Err(failed.join("; ")) }
}

fn sync_file(path: &Path, hook: Option<Value>) -> Result<(), String> {
    if !path.parent().is_some_and(Path::is_dir) {
        return Ok(());
    }
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.to_string()),
    };
    match edited(&text, hook)? {
        Some(text) => crate::persist::write_atomic(path, text).map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

fn is_ours(hook: &Value) -> bool {
    hook["args"][0] == HOOK || hook["command"].as_str().is_some_and(|c| c.contains(&format!(" {HOOK} ")))
}

/// The file with exactly our hook in it (or without it); None if it already is.
fn edited(text: &str, hook: Option<Value>) -> Result<Option<String>, String> {
    let text = text.trim_start_matches('\u{feff}').trim();
    let before: Map<String, Value> =
        if text.is_empty() { Map::new() } else { serde_json::from_str(text).map_err(|e| format!("left unchanged, it isn't valid JSON: {e}"))? };
    let mut root = before.clone();
    let odd = || "left unchanged, its \"hooks\" aren't in the usual form".to_string();
    if hook.is_some() && !root.contains_key("hooks") {
        root.insert("hooks".into(), json!({}));
    }
    if let Some(hooks) = root.get_mut("hooks") {
        let hooks = hooks.as_object_mut().ok_or_else(odd)?;
        for event in EVENTS {
            if hook.is_some() && !hooks.contains_key(event) {
                hooks.insert(event.into(), json!([]));
            }
            let Some(groups) = hooks.get_mut(event) else { continue };
            let groups = groups.as_array_mut().ok_or_else(odd)?;
            let mut found = false;
            let mut removed = false;
            groups.retain_mut(|group| {
                let Some(list) = group.get_mut("hooks").and_then(Value::as_array_mut) else { return true };
                let count = list.len();
                list.retain_mut(|entry| {
                    if !is_ours(entry) {
                        return true;
                    }
                    let Some(hook) = hook.as_ref().filter(|_| !found) else { return false };
                    // In place: Codex asks for trust again when a hook changes or moves.
                    found = true;
                    if entry != hook {
                        *entry = hook.clone();
                    }
                    true
                });
                removed |= list.len() != count;
                !list.is_empty() || count == 0
            });
            if let Some(hook) = hook.as_ref().filter(|_| !found) {
                groups.push(json!({"hooks": [hook]}));
            }
            if removed && groups.is_empty() {
                hooks.remove(event);
            }
        }
        if hook.is_none() && hooks.is_empty() && before["hooks"] != json!({}) {
            root.remove("hooks");
        }
    }
    if root == before {
        return Ok(None);
    }
    serde_json::to_string_pretty(&root).map(|t| Some(t + "\n")).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<String> {
        text.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn a_session_is_resumed_only_once_it_holds_something() {
        let input = |event: &str, source: &str, id: &str| json!({"hook_event_name": event, "source": source, "session_id": id});
        assert_eq!(session(&input("SessionStart", "startup", "a-1")), None);
        assert_eq!(session(&input("SessionStart", "clear", "a-1")), None);
        assert_eq!(session(&input("SessionStart", "resume", "a-1")), Some("a-1"));
        assert_eq!(session(&input("SessionStart", "compact", "a-1")), Some("a-1"));
        assert_eq!(session(&json!({"hook_event_name": "UserPromptSubmit", "session_id": "a-1"})), Some("a-1"));
        for id in ["", "--print", "a b", "a;b"] {
            assert_eq!(session(&input("SessionStart", "resume", id)), None, "{id:?}");
        }
    }

    #[test]
    fn flags_come_back_and_prompts_and_old_sessions_do_not() {
        let claude = |args: &str, id| Agent::Claude.command(&Agent::Claude.kept_flags(&words(args)), id).join(" ");
        assert_eq!(
            claude("--model opus --dangerously-skip-permissions --resume old --add-dir a b --effort=high", Some("new")),
            "claude --model opus --dangerously-skip-permissions --add-dir a b --effort=high --resume new"
        );
        assert_eq!(claude("--continue --fork-session --session-id x fix", None), "claude");
        assert_eq!(claude("--verbose -- --model opus", None), "claude --verbose");
        let codex = |args: &str, id| Agent::Codex.command(&Agent::Codex.kept_flags(&words(args)), id).join(" ");
        assert_eq!(codex("--no-daemon -m gpt resume old", Some("new")), "codex --no-daemon -m gpt resume new");
        assert_eq!(codex("-c a=-1 fix", None), "codex -c a=-1");
    }

    #[test]
    fn one_shot_runs_are_not_brought_back() {
        assert!(Agent::Claude.interactive(&words("--model opus")));
        assert!(!Agent::Claude.interactive(&words("-p hello")));
        assert!(!Agent::Codex.interactive(&words("--no-daemon exec hello")));
    }

    #[test]
    fn the_agent_is_found_by_program_or_script() {
        let find = |agent, image: &str, argv: &str| agent_args(agent, image, &words(argv)).map(|a| a.join(" "));
        assert_eq!(find(Agent::Claude, r"C:\bin\claude.exe", "claude --ide").as_deref(), Some("--ide"));
        assert_eq!(find(Agent::Claude, r"C:\bin\claude.exe.old.17", "claude").as_deref(), Some(""));
        assert_eq!(find(Agent::Claude, "2.1.348", "/x/claude --ide").as_deref(), Some("--ide"));
        assert_eq!(find(Agent::Codex, "/usr/bin/node", "node /lib/codex/cli.js -m x").as_deref(), Some("-m x"));
        assert_eq!(find(Agent::Codex, "/bin/bash", "bash -c codex"), None);
        assert_eq!(find(Agent::Claude, "/bin/bash", "bash"), None);
    }

    /// The published example for OSC 7577, so the core accepts what we write.
    #[test]
    fn reports_match_the_published_format() {
        let argv = words("nvim -S /home/user/.local/state/nvim/sessions/8f2c1d.vim");
        assert_eq!(
            report(&argv, 74877, 1795543200, "dummy-token-replace-me").unwrap(),
            "\x1b]7577;pid=74877:time=1795543200:argv=bnZpbQ==,LVM=,L2hvbWUvdXNlci8ubG9jYWwvc3RhdGUvbnZpbS9zZXNzaW9ucy84ZjJjMWQudmlt:mac=9dbb99bfb856749a87563839d7ce9062818d78cf25909db93f309e0cd3b1909b\x1b\\"
        );
        assert!(report(&["a".repeat(MAX_REPORT)], 1, 1, "t").is_none());
        assert!(report(&vec!["a".to_string(); MAX_ARGS + 1], 1, 1, "t").is_none());
        assert!(report(&words("a \u{1b}]0;x"), 1, 1, "t").is_none());
    }

    #[test]
    fn this_process_can_be_read() {
        let (image, argv) = platform::program(std::process::id()).unwrap();
        assert!(!image.is_empty() && !argv.is_empty());
        assert!(platform::parent(std::process::id()).is_some());
    }

    #[test]
    fn hooks_are_added_once_updated_in_place_and_removed_cleanly() {
        let mine = r#"{"model":"opus","hooks":{"PreToolUse":[{"hooks":[{"type":"command","command":"x"}]}],"SessionStart":[{"matcher":"startup","hooks":[{"type":"command","command":"y"}]}]}}"#;
        let original: Value = serde_json::from_str(mine).unwrap();
        for agent in Agent::ALL {
            let on = edited(mine, Some(agent.hook("/old/herdr-app"))).unwrap().unwrap();
            let value: Value = serde_json::from_str(&on).unwrap();
            assert_eq!(value["hooks"]["SessionStart"][0], original["hooks"]["SessionStart"][0]);
            assert_eq!(value["hooks"]["SessionStart"][1]["hooks"][0], agent.hook("/old/herdr-app"));
            assert_eq!(value["hooks"]["UserPromptSubmit"][0]["hooks"][0], agent.hook("/old/herdr-app"));
            assert_eq!(edited(&on, Some(agent.hook("/old/herdr-app"))).unwrap(), None);

            let moved = edited(&on, Some(agent.hook("/new/herdr-app"))).unwrap().unwrap();
            assert!(!moved.contains("/old/") && moved.matches("/new/").count() == EVENTS.len());

            let off = edited(&moved, None).unwrap().unwrap();
            assert_eq!(serde_json::from_str::<Value>(&off).unwrap(), original);
        }
    }

    #[test]
    fn new_files_are_made_and_broken_ones_are_left_alone() {
        let hook = || Some(Agent::Codex.hook("/herdr-app"));
        let made = edited("", hook()).unwrap().unwrap();
        assert_eq!(edited(&made, None).unwrap().unwrap(), "{}\n");
        assert_eq!(edited("", None).unwrap(), None);
        assert!(edited("\u{feff}{}", hook()).unwrap().is_some());
        assert!(edited("{ // comment\n}", hook()).is_err());
        assert!(edited(r#"{"hooks":[]}"#, hook()).is_err());
    }
}
