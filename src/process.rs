use std::collections::{HashMap, VecDeque};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::sync::mpsc::UnboundedSender;

use crate::events::BgMsg;
use crate::i18n::{Lang, t, t_fmt};
use crate::java;
use crate::launch;
use crate::log;
use crate::model::{AppConfig, JavaInstallation, Server, ServerLaunchType, ServerStatus};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_CONSOLE_LINES: usize = 2000;
/// Longest server output line kept for the UI/log; the rest is discarded.
const MAX_CONSOLE_LINE_BYTES: usize = 8 * 1024;
const STOP_TIMEOUT: Duration = Duration::from_secs(60);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Normal,
    Info,
    Command,
    Error,
    Success,
}

#[derive(Debug, Clone)]
pub struct ConsoleLine {
    pub text: String,
    pub kind: LineKind,
}

#[derive(Clone, Default)]
pub struct ConsoleBuffer {
    lines: Arc<Mutex<VecDeque<ConsoleLine>>>,
    revision: Arc<AtomicU64>,
}

impl ConsoleBuffer {
    pub fn push(&self, kind: LineKind, text: impl Into<String>) {
        let text = sanitize_line(&text.into());
        if let Ok(mut lines) = self.lines.lock() {
            if lines.len() >= MAX_CONSOLE_LINES {
                lines.pop_front();
            }
            lines.push_back(ConsoleLine { text, kind });
        }
        self.revision.fetch_add(1, Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> Vec<ConsoleLine> {
        self.lines
            .lock()
            .map(|lines| lines.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Relaxed)
    }

    pub fn clear(&self) {
        if let Ok(mut lines) = self.lines.lock() {
            lines.clear();
        }
        self.revision.fetch_add(1, Ordering::Relaxed);
    }
}

/// Collects error-ish output from both pipes to summarize a crash on exit.
#[derive(Default)]
struct ErrorCapture {
    lines: Vec<String>,
    capture_block: bool,
}

const MAX_CAPTURED_ERROR_LINES: usize = 200;

impl ErrorCapture {
    fn feed(&mut self, line: &str, from_stderr: bool) {
        let trimmed = line.trim_start();
        let is_stack = trimmed.starts_with("at ");
        if is_mod_incompatibility(line) {
            self.capture_block = true;
        }
        let lower = line.to_lowercase();
        let has_keyword =
            lower.contains("error") || lower.contains("exception") || lower.contains("failed");
        let capture = from_stderr || (self.capture_block && !is_stack) || has_keyword;
        if capture && self.lines.len() < MAX_CAPTURED_ERROR_LINES {
            self.lines.push(line.to_string());
        }
        if self.capture_block && is_stack {
            self.capture_block = false;
        }
    }

    fn extract(&self) -> ExtractedError {
        extract_error_block(&self.lines)
    }
}

#[derive(Debug, PartialEq, Eq)]
enum ExtractedError {
    None,
    ClassFile(String),
    Block(Vec<String>),
}

fn is_mod_incompatibility(line: &str) -> bool {
    let lower = line.to_lowercase();
    lower.contains("incompatible mods found")
        || lower.contains("some of your mods are incompatible with the game or each other")
}

/// Mirrors the original error block rules: class-file version first, then a
/// mod incompatibility block up to the stack trace, otherwise the first 2 lines.
fn extract_error_block(lines: &[String]) -> ExtractedError {
    let cleaned: Vec<&str> = lines
        .iter()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();
    for line in &cleaned {
        if line.to_lowercase().contains("class file version") {
            return ExtractedError::ClassFile((*line).to_string());
        }
    }
    if let Some(start) = cleaned.iter().position(|l| is_mod_incompatibility(l)) {
        let block: Vec<String> = cleaned[start..]
            .iter()
            .take_while(|l| !l.starts_with("at "))
            .map(|l| (*l).to_string())
            .collect();
        if !block.is_empty() {
            return ExtractedError::Block(block);
        }
    }
    let take: Vec<String> = cleaned.iter().take(2).map(|l| (*l).to_string()).collect();
    if take.is_empty() {
        ExtractedError::None
    } else {
        ExtractedError::Block(take)
    }
}

fn format_exit_error(
    capture: &ErrorCapture,
    lang: Lang,
    java_name: &str,
    java_major: u32,
) -> Vec<String> {
    let mut out = Vec::new();
    match capture.extract() {
        ExtractedError::None => return out,
        ExtractedError::ClassFile(_) => {
            out.push(t_fmt(
                lang,
                "log_java_class_file_version",
                &[java_name, &java_major.to_string()],
            ));
        }
        ExtractedError::Block(lines) => {
            out.extend(lines);
            out.push(t(lang, "log_server_config_problem").to_string());
            out.push(t(lang, "log_memory_problem").to_string());
        }
    }
    out
}

struct ServerRuntime {
    status: ServerStatus,
    players: u32,
    ready: bool,
    console: ConsoleBuffer,
    pid: Option<u32>,
    stdin: Option<Arc<Mutex<ChildStdin>>>,
    manual_stop: Arc<AtomicBool>,
    stopping_since: Option<Instant>,
}

impl ServerRuntime {
    fn new() -> Self {
        Self {
            status: ServerStatus::Stopped,
            players: 0,
            ready: false,
            console: ConsoleBuffer::default(),
            pid: None,
            stdin: None,
            manual_stop: Arc::new(AtomicBool::new(false)),
            stopping_since: None,
        }
    }

    fn is_active(&self) -> bool {
        matches!(
            self.status,
            ServerStatus::Starting | ServerStatus::Running | ServerStatus::Stopping
        )
    }
}

pub struct ProcessManager {
    runtimes: HashMap<String, ServerRuntime>,
}

impl ProcessManager {
    pub fn new() -> Self {
        Self {
            runtimes: HashMap::new(),
        }
    }

    pub fn status(&self, id: &str) -> ServerStatus {
        self.runtimes
            .get(id)
            .map(|r| r.status)
            .unwrap_or(ServerStatus::Stopped)
    }

    pub fn is_active(&self, id: &str) -> bool {
        self.runtimes
            .get(id)
            .map(|r| r.is_active())
            .unwrap_or(false)
    }

    pub fn running_count(&self) -> usize {
        self.runtimes
            .values()
            .filter(|r| matches!(r.status, ServerStatus::Starting | ServerStatus::Running))
            .count()
    }

    /// PIDs of server processes that have been spawned and not yet reported exited.
    pub fn active_pids(&self) -> Vec<u32> {
        self.runtimes.values().filter_map(|r| r.pid).collect()
    }

    pub fn lines(&self, id: &str) -> Vec<ConsoleLine> {
        self.runtimes
            .get(id)
            .map(|r| r.console.snapshot())
            .unwrap_or_default()
    }

    pub fn console_version(&self, id: &str) -> u64 {
        self.runtimes
            .get(id)
            .map(|r| r.console.revision())
            .unwrap_or(0)
    }

    pub fn console_revision(&self) -> u64 {
        self.runtimes
            .values()
            .fold(0u64, |acc, r| acc.wrapping_add(r.console.revision()))
    }

    pub fn push_line(&self, id: &str, kind: LineKind, text: impl Into<String>) {
        if let Some(rt) = self.runtimes.get(id) {
            rt.console.push(kind, text);
        }
    }

    pub fn clear_console(&mut self, id: &str) {
        if let Some(rt) = self.runtimes.get_mut(id) {
            rt.console.clear();
        }
    }

    /// Kills any process owned by `id` and forgets its runtime state.
    pub fn remove(&mut self, id: &str) {
        if let Some(rt) = self.runtimes.remove(id) {
            rt.manual_stop.store(true, Ordering::Relaxed);
            kill_tree(rt.pid);
        }
    }

    pub fn start(
        &mut self,
        server: &Server,
        config: &AppConfig,
        lang: Lang,
        tx: &UnboundedSender<BgMsg>,
        notify: &crate::notify::Notify,
    ) -> Result<(), Vec<String>> {
        let (console, manual_stop) = {
            let rt = self
                .runtimes
                .entry(server.id.clone())
                .or_insert_with(ServerRuntime::new);
            if rt.is_active() {
                return Err(vec![t(lang, "err_already_running").to_string()]);
            }
            rt.status = ServerStatus::Starting;
            rt.players = 0;
            rt.ready = false;
            rt.pid = None;
            rt.stdin = None;
            rt.stopping_since = None;
            rt.manual_stop.store(false, Ordering::Relaxed);
            (rt.console.clone(), rt.manual_stop.clone())
        };

        console.push(LineKind::Info, "========================================");
        console.push(
            LineKind::Info,
            t_fmt(lang, "log_server_starting", &[&server.name]),
        );
        console.push(
            LineKind::Info,
            t_fmt(
                lang,
                "log_server_info",
                &[
                    &server.id,
                    server.loader_type().display_name(),
                    server.mod_loader.loader_version.as_deref().unwrap_or("-"),
                    &server.mc_version,
                ],
            ),
        );

        match launch(server, config, lang, &console, tx, notify) {
            Ok((pid, stdin)) => {
                if let Some(rt) = self.runtimes.get_mut(&server.id) {
                    rt.pid = Some(pid);
                    rt.stdin = Some(stdin);
                    rt.manual_stop = manual_stop;
                }
                Ok(())
            }
            Err(issues) => {
                for msg in &issues {
                    console.push(LineKind::Error, format!("[ERROR] {msg}"));
                }
                if let Some(rt) = self.runtimes.get_mut(&server.id) {
                    rt.status = ServerStatus::Error;
                    rt.ready = false;
                    rt.pid = None;
                    rt.stdin = None;
                }
                Err(issues)
            }
        }
    }

    pub fn stop(&mut self, id: &str, lang: Lang) {
        let Some(rt) = self.runtimes.get_mut(id) else {
            return;
        };
        if !rt.is_active() || rt.status == ServerStatus::Stopping {
            return;
        }
        rt.manual_stop.store(true, Ordering::Relaxed);
        let console = rt.console.clone();
        if rt.ready {
            rt.status = ServerStatus::Stopping;
            rt.stopping_since = Some(Instant::now());
            console.push(LineKind::Command, "> stop");
            let wrote = rt
                .stdin
                .as_ref()
                .and_then(|stdin| stdin.lock().ok())
                .map(|mut s| s.write_all(b"stop\n").is_ok() && s.flush().is_ok())
                .unwrap_or(false);
            if !wrote {
                kill_tree(rt.pid);
            }
        } else {
            rt.status = ServerStatus::Stopping;
            rt.stopping_since = Some(Instant::now());
            console.push(LineKind::Info, t(lang, "log_server_force_stopping"));
            kill_tree(rt.pid);
        }
    }

    pub fn send_command(&mut self, id: &str, command: &str) -> Result<(), &'static str> {
        let command = command.trim();
        if command.is_empty() {
            return Ok(());
        }
        let Some(rt) = self.runtimes.get_mut(id) else {
            return Err("err_server_not_running");
        };
        if !matches!(rt.status, ServerStatus::Starting | ServerStatus::Running) {
            return Err("err_server_not_running");
        }
        let Some(stdin) = rt.stdin.as_ref() else {
            return Err("err_server_not_running");
        };
        rt.console.push(LineKind::Command, format!("> {command}"));
        let mut guard = stdin.lock().map_err(|_| "err_command_send")?;
        guard
            .write_all(format!("{command}\n").as_bytes())
            .and_then(|_| guard.flush())
            .map_err(|_| "err_command_send")
    }

    pub fn handle_ready(&mut self, id: &str, pid: u32, lang: Lang) {
        if let Some(rt) = self.runtimes.get_mut(id)
            && rt.pid == Some(pid)
            && rt.status == ServerStatus::Starting
        {
            rt.ready = true;
            rt.status = ServerStatus::Running;
            rt.console
                .push(LineKind::Success, t(lang, "log_server_started"));
        }
    }

    /// Returns true when the error belongs to the current process.
    pub fn handle_error(&mut self, id: &str, pid: u32) -> bool {
        // Keep the runtime active: a stderr error line does not mean the JVM exited.
        if let Some(rt) = self.runtimes.get(id) {
            return rt.pid == Some(pid) && rt.is_active();
        }
        false
    }

    pub fn handle_players(&mut self, id: &str, pid: u32, players: u32) {
        if let Some(rt) = self.runtimes.get_mut(id)
            && rt.pid == Some(pid)
        {
            rt.players = players;
        }
    }

    /// Returns `Some((manual, had_error))` when the exit belongs to the current process.
    pub fn handle_exited(
        &mut self,
        id: &str,
        pid: u32,
        code: Option<i32>,
        error_lines: &[String],
        lang: Lang,
    ) -> Option<(bool, bool)> {
        let rt = self.runtimes.get_mut(id)?;
        if rt.pid != Some(pid) {
            return None;
        }
        let manual = rt.manual_stop.swap(false, Ordering::Relaxed);
        let had_error = rt.status == ServerStatus::Error;
        rt.ready = false;
        rt.pid = None;
        rt.stdin = None;
        rt.stopping_since = None;
        rt.players = 0;

        let failed = !manual && code != Some(0);
        if failed && !had_error {
            let code_text = code
                .map(|c| c.to_string())
                .unwrap_or_else(|| "?".to_string());
            rt.console.push(
                LineKind::Error,
                format!(
                    "[ERROR] {}",
                    t_fmt(lang, "log_server_exited", &[&code_text])
                ),
            );
            for line in error_lines {
                rt.console.push(LineKind::Error, format!("[ERROR] {line}"));
            }
        }
        if had_error || failed {
            rt.status = ServerStatus::Error;
        } else {
            rt.status = ServerStatus::Stopped;
            rt.console
                .push(LineKind::Info, t(lang, "log_server_stopped_success"));
        }
        Some((manual, had_error))
    }

    /// Kills processes that ignored `stop` for longer than the timeout.
    pub fn tick(&mut self, lang: Lang) {
        let now = Instant::now();
        for rt in self.runtimes.values_mut() {
            if rt.status != ServerStatus::Stopping {
                continue;
            }
            let Some(since) = rt.stopping_since else {
                continue;
            };
            if now.duration_since(since) >= STOP_TIMEOUT {
                rt.stopping_since = None;
                rt.console.push(LineKind::Info, t(lang, "log_stop_timeout"));
                kill_tree(rt.pid);
            }
        }
    }

    /// Sends a graceful stop to ready servers and kills starting ones.
    /// The returned token waits outside the UI thread.
    pub fn begin_shutdown(&mut self) -> ShutdownToken {
        let mut pids = Vec::new();
        for rt in self.runtimes.values_mut() {
            rt.manual_stop.store(true, Ordering::Relaxed);
            let Some(pid) = rt.pid else {
                continue;
            };
            if rt.ready {
                if let Some(stdin) = &rt.stdin
                    && let Ok(mut s) = stdin.lock()
                {
                    let _ = s.write_all(b"stop\n");
                    let _ = s.flush();
                }
            } else {
                kill_tree(Some(pid));
            }
            pids.push(pid);
        }
        ShutdownToken { pids }
    }

    /// Clears process handles after shutdown completed.
    pub fn finish_shutdown(&mut self) {
        for rt in self.runtimes.values_mut() {
            if let Some(pid) = rt.pid
                && pid_alive(pid)
            {
                kill_tree(Some(pid));
            }
            rt.pid = None;
            rt.stdin = None;
        }
    }
}

/// Handles for waiting until managed servers exit after `begin_shutdown`.
pub struct ShutdownToken {
    pids: Vec<u32>,
}

impl ShutdownToken {
    pub fn is_empty(&self) -> bool {
        self.pids.is_empty()
    }

    /// Waits up to `SHUTDOWN_TIMEOUT` for graceful exit, then kills survivors.
    pub fn wait(self) {
        let deadline = Instant::now() + SHUTDOWN_TIMEOUT;
        while self.pids.iter().any(|pid| pid_alive(*pid)) {
            if Instant::now() >= deadline {
                for pid in self.pids {
                    if pid_alive(pid) {
                        kill_tree(Some(pid));
                    }
                }
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

struct PreparedLaunch {
    dir: PathBuf,
    java_path: PathBuf,
    display_name: String,
    major: u32,
    args: Vec<String>,
}

fn prepare_launch(
    server: &Server,
    config: &AppConfig,
    lang: Lang,
    console: &ConsoleBuffer,
) -> Result<PreparedLaunch, Vec<String>> {
    let dir = PathBuf::from(&server.path);
    if !dir.is_dir() {
        return Err(vec![t(lang, "err_server_folder_missing").to_string()]);
    }
    let mut issues: Vec<String> = Vec::new();

    match check_eula(&dir) {
        Ok(()) => console.push(LineKind::Info, t(lang, "log_eula_accepted")),
        Err(key) => issues.push(t(lang, key).to_string()),
    }

    let launch_type = launch::detect_launch_type(&dir);
    let jar = launch::find_launch_jar(&dir);
    let jar_required = jar.is_none()
        && !matches!(
            launch_type,
            ServerLaunchType::Forge | ServerLaunchType::NeoForge
        );
    if jar_required {
        issues.push(t(lang, "err_jar_not_found").to_string());
    }
    if let Some(j) = &jar {
        let name = j
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("server.jar");
        let size_mb = std::fs::metadata(j)
            .map(|m| (m.len() / (1024 * 1024)).max(1))
            .unwrap_or(1);
        console.push(
            LineKind::Info,
            t_fmt(lang, "log_jar_file", &[name, &size_mb.to_string()]),
        );
    }

    let required = java::required_java_major(&server.mc_version);
    let (java_path, display_name) = select_java(server, config, required, lang, console);
    let mut major = None;
    match java::detect_java_version(&java_path) {
        Some((version, found)) => {
            if found < required {
                console.push(
                    LineKind::Error,
                    t_fmt(
                        lang,
                        "log_java_info",
                        &[&display_name, &version, &required.to_string()],
                    ),
                );
                issues.push(t_fmt(
                    lang,
                    "err_java_version_mismatch",
                    &[
                        &required.to_string(),
                        &server.mc_version,
                        &found.to_string(),
                        &version,
                    ],
                ));
            } else {
                console.push(
                    LineKind::Info,
                    t_fmt(
                        lang,
                        "log_java_info",
                        &[&display_name, &version, &required.to_string()],
                    ),
                );
                if found == 8
                    && matches!(
                        launch_type,
                        ServerLaunchType::Forge | ServerLaunchType::NeoForge
                    )
                {
                    let update = version
                        .split('_')
                        .nth(1)
                        .and_then(|s| s.parse::<u32>().ok())
                        .unwrap_or(0);
                    if update >= 400 {
                        console.push(
                            LineKind::Info,
                            format!("[WARN] {}", t(lang, "log_java8_warning")),
                        );
                    }
                }
                major = Some(found);
            }
        }
        None => issues.push(format!(
            "{}: {}",
            t(lang, "err_java_not_found"),
            java_path.display()
        )),
    }

    let mut args = None;
    if !jar_required {
        let major_for_args = major.unwrap_or(required);
        match build_args(server, &dir, launch_type, jar.as_deref(), major_for_args) {
            Ok(built) => args = Some(built),
            Err(key) => {
                let msg = t(lang, key).to_string();
                if !issues.contains(&msg) {
                    issues.push(msg);
                }
            }
        }
    }

    if !issues.is_empty() {
        return Err(issues);
    }

    let major = major.expect("java major is present when no issues were found");
    let args = args.expect("launch arguments are built when no issues were found");
    console.push(
        LineKind::Info,
        t_fmt(lang, "log_java_args", &[&args.join(" ")]),
    );
    console.push(LineKind::Info, t(lang, "log_launching"));

    Ok(PreparedLaunch {
        dir,
        java_path,
        display_name,
        major,
        args,
    })
}

fn launch(
    server: &Server,
    config: &AppConfig,
    lang: Lang,
    console: &ConsoleBuffer,
    tx: &UnboundedSender<BgMsg>,
    notify: &crate::notify::Notify,
) -> Result<(u32, Arc<Mutex<ChildStdin>>), Vec<String>> {
    let PreparedLaunch {
        dir,
        java_path,
        display_name,
        major,
        args,
    } = prepare_launch(server, config, lang, console)?;

    let props = dir.join("server.properties");
    if !props.exists() {
        let _ = std::fs::write(&props, "");
    }

    let mut cmd = Command::new(&java_path);
    cmd.args(&args)
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn().map_err(|e| {
        let msg = if e.kind() == std::io::ErrorKind::NotFound {
            t(lang, "err_java_not_found").to_string()
        } else {
            format!("{}: {e}", t(lang, "err_process_launch"))
        };
        vec![msg]
    })?;

    let pid = child.id();
    let Some(stdin) = child.stdin.take() else {
        kill_tree(Some(pid));
        return Err(vec![t(lang, "err_process_launch").to_string()]);
    };
    let stdin = Arc::new(Mutex::new(stdin));
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    console.push(
        LineKind::Info,
        t_fmt(lang, "log_process_started", &[&pid.to_string()]),
    );
    console.push(LineKind::Info, t(lang, "log_waiting_startup"));
    console.push(LineKind::Info, "========================================");

    let ready = Arc::new(AtomicBool::new(false));
    let players = Arc::new(AtomicU32::new(0));
    let errors = Arc::new(Mutex::new(ErrorCapture::default()));
    if let Some(out) = stdout {
        spawn_reader(ReaderArgs {
            pipe: out,
            is_stderr: false,
            id: server.id.clone(),
            pid,
            console: console.clone(),
            tx: tx.clone(),
            notify: notify.clone(),
            lang,
            ready: ready.clone(),
            players: players.clone(),
            errors: errors.clone(),
        });
    }
    if let Some(err) = stderr {
        spawn_reader(ReaderArgs {
            pipe: err,
            is_stderr: true,
            id: server.id.clone(),
            pid,
            console: console.clone(),
            tx: tx.clone(),
            notify: notify.clone(),
            lang,
            ready: ready.clone(),
            players: players.clone(),
            errors: errors.clone(),
        });
    }

    let exit_id = server.id.clone();
    let exit_tx = tx.clone();
    let notify_exit = notify.clone();
    std::thread::spawn(move || {
        let status = child.wait();
        // Give the pipe readers a moment to flush the last output lines.
        std::thread::sleep(Duration::from_millis(200));
        let code = status.ok().and_then(|s| s.code());
        let error_lines = if code != Some(0) {
            errors
                .lock()
                .map(|capture| format_exit_error(&capture, lang, &display_name, major))
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let _ = exit_tx.send(BgMsg::ProcExited {
            id: exit_id,
            pid,
            code,
            error_lines,
        });
        notify_exit();
    });

    Ok((pid, stdin))
}

fn select_java(
    server: &Server,
    config: &AppConfig,
    required: u32,
    lang: Lang,
    console: &ConsoleBuffer,
) -> (PathBuf, String) {
    if !server.settings.java_auto_select
        && let Some(id) = &server.settings.java_id
        && let Some(inst) = config.java_installations.iter().find(|j| &j.id == id)
    {
        let path = PathBuf::from(&inst.path);
        if path.exists() {
            return (path, inst.name.clone());
        }
    }

    if server.settings.java_auto_select {
        let existing: Vec<&JavaInstallation> = config
            .java_installations
            .iter()
            .filter(|j| Path::new(&j.path).exists())
            .collect();
        if let Some(exact) = existing
            .iter()
            .filter(|j| j.major_version == required)
            .max_by_key(|j| j.major_version)
        {
            return (PathBuf::from(&exact.path), exact.name.clone());
        }
        if let Some(newer) = existing
            .iter()
            .filter(|j| j.major_version > required)
            .min_by_key(|j| j.major_version)
        {
            if newer.major_version - required > 4 {
                console.push(
                    LineKind::Info,
                    format!(
                        "[WARN] {}",
                        t_fmt(
                            lang,
                            "log_java_too_new",
                            &[
                                &newer.name,
                                &newer.major_version.to_string(),
                                &required.to_string(),
                            ],
                        )
                    ),
                );
            }
            return (PathBuf::from(&newer.path), newer.name.clone());
        }
    }

    let path = java::default_java_executable(config);
    let name = if path.to_string_lossy().eq_ignore_ascii_case("java") {
        "PATH".to_string()
    } else {
        path.file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Java".to_string())
    };
    (path, name)
}

fn build_args(
    server: &Server,
    dir: &Path,
    launch_type: ServerLaunchType,
    jar: Option<&Path>,
    java_major: u32,
) -> Result<Vec<String>, &'static str> {
    let settings = &server.settings;
    let mut args: Vec<String> = Vec::new();
    args.push(format!("-Xms{}M", settings.ram_min));
    args.push(format!("-Xmx{}M", settings.ram_max));
    for flag in [
        "-Dfile.encoding=UTF-8",
        "-Dstdout.encoding=UTF-8",
        "-Dstderr.encoding=UTF-8",
        "-Dterminal.jline=false",
        "-Dterminal.ansi=false",
    ] {
        args.push(flag.to_string());
    }
    for arg in &settings.java_args {
        let arg = arg.trim();
        if arg.is_empty() {
            continue;
        }
        // ParallelRefProcEnabled was removed in Java 26 and fails the JVM startup.
        if java_major >= 26 && arg.to_lowercase().contains("parallelrefproc") {
            continue;
        }
        args.push(arg.to_string());
    }

    match launch_type {
        ServerLaunchType::NeoForge => {
            let cfg = load_neoforge_config(dir).ok_or("err_launch_config")?;
            if !launch::validate_main_class(&cfg.main_class)
                || !launch::validate_classpath(&cfg.class_path)
            {
                return Err("err_launch_config");
            }
            if cfg.args_file.is_some() {
                let explicit = dir.join(&cfg.class_path);
                let args_path = if explicit.is_file() {
                    Some(explicit)
                } else {
                    find_args_file(&dir.join("libraries").join("net").join("neoforged"))
                };
                let Some(args_path) = args_path else {
                    return Err("err_launch_config");
                };
                append_args_file(&mut args, &args_path);
                args.push("nogui".to_string());
            } else {
                args.push("-cp".to_string());
                args.push(cfg.class_path);
                args.push(cfg.main_class);
                args.push("nogui".to_string());
            }
        }
        ServerLaunchType::Forge if jar.map(|j| !launch::jar_has_main_class(j)).unwrap_or(true) => {
            let Some(args_path) =
                find_args_file(&dir.join("libraries").join("net").join("minecraftforge"))
            else {
                return Err("err_jar_not_found");
            };
            append_args_file(&mut args, &args_path);
            args.push("nogui".to_string());
        }
        _ => {
            let jar = jar.ok_or("err_jar_not_found")?;
            let rel = jar
                .strip_prefix(dir)
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|_| {
                    jar.file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default()
                });
            args.push("-jar".to_string());
            args.push(rel);
            args.push("nogui".to_string());
        }
    }
    Ok(args)
}

#[derive(serde::Deserialize)]
struct NeoLaunchConfig {
    #[serde(rename = "ClassPath", default)]
    class_path: String,
    #[serde(rename = "MainClass", default = "default_main_class")]
    main_class: String,
    #[serde(rename = "ArgsFile", default)]
    args_file: Option<String>,
}

fn default_main_class() -> String {
    "net.neoforged.bootstrap.Bootstrap".to_string()
}

fn load_neoforge_config(dir: &Path) -> Option<NeoLaunchConfig> {
    let text = std::fs::read_to_string(dir.join(".neoforge-launch.json")).ok()?;
    serde_json::from_str(&text).ok()
}

/// Finds `win_args.txt` (or `unix_args.txt`) in the newest version folder under `base`.
fn find_args_file(base: &Path) -> Option<PathBuf> {
    let candidates = [base.join("forge"), base.join("neoforge")];
    for dir in candidates {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        versions.sort();
        for version_dir in versions.iter().rev() {
            for name in ["win_args.txt", "unix_args.txt"] {
                let candidate = version_dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

/// Parses a Java argument file the way the `java` launcher does.
fn parse_args_text(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < chars.len() {
        loop {
            match chars.get(i) {
                Some(' ' | '\t' | '\n' | '\r' | '\x0c') => i += 1,
                Some('#') => {
                    while i < chars.len() && chars[i] != '\n' && chars[i] != '\r' {
                        i += 1;
                    }
                }
                _ => break,
            }
        }
        if i >= chars.len() {
            break;
        }
        let mut token = String::new();
        let mut quote: Option<char> = None;
        while i < chars.len() {
            let c = chars[i];
            i += 1;
            match c {
                '\n' | '\r' => break,
                ' ' | '\t' | '\x0c' if quote.is_none() => break,
                '\'' | '"' => {
                    if quote == Some(c) {
                        quote = None;
                    } else if quote.is_none() {
                        quote = Some(c);
                    } else {
                        token.push(c);
                    }
                }
                '\\' if quote.is_some() => {
                    let Some(&next) = chars.get(i) else {
                        break;
                    };
                    i += 1;
                    match next {
                        '\n' | '\r' => {
                            while matches!(chars.get(i), Some(' ' | '\n' | '\r' | '\t' | '\x0c')) {
                                i += 1;
                            }
                        }
                        'n' => token.push('\n'),
                        'r' => token.push('\r'),
                        't' => token.push('\t'),
                        'f' => token.push('\x0c'),
                        other => token.push(other),
                    }
                }
                _ => token.push(c),
            }
        }
        out.push(token);
    }
    out
}

fn append_args_file(args: &mut Vec<String>, path: &Path) {
    let Ok(text) = std::fs::read_to_string(path) else {
        log::warn("server", format!("args file not found: {}", path.display()));
        return;
    };
    args.extend(parse_args_text(&text));
}

/// Resolves a Windows system utility to its absolute System32 path.
pub(crate) fn system_tool(name: &str) -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(root) = std::env::var_os("SystemRoot").or_else(|| std::env::var_os("WINDIR")) {
            let candidate = PathBuf::from(root).join("System32").join(name);
            if candidate.is_file() {
                return candidate;
            }
        }
        PathBuf::from("C:\\Windows\\System32").join(name)
    }
    #[cfg(not(windows))]
    {
        PathBuf::from(name)
    }
}

struct ReaderArgs<R: Read + Send + 'static> {
    pipe: R,
    is_stderr: bool,
    id: String,
    pid: u32,
    console: ConsoleBuffer,
    tx: UnboundedSender<BgMsg>,
    notify: crate::notify::Notify,
    lang: Lang,
    ready: Arc<AtomicBool>,
    players: Arc<AtomicU32>,
    errors: Arc<Mutex<ErrorCapture>>,
}

fn spawn_reader<R: Read + Send + 'static>(args: ReaderArgs<R>) {
    let ReaderArgs {
        pipe,
        is_stderr,
        id,
        pid,
        console,
        tx,
        notify,
        lang,
        ready,
        players,
        errors,
    } = args;
    std::thread::spawn(move || {
        let mut reader = BufReader::new(pipe);
        let mut buf = Vec::new();
        loop {
            match read_line_limited(&mut reader, &mut buf, MAX_CONSOLE_LINE_BYTES) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            let raw = String::from_utf8_lossy(&buf);
            let line = raw.trim_end_matches(['\r', '\n']);
            if line.is_empty() {
                continue;
            }
            let kind = if is_stderr {
                LineKind::Error
            } else {
                LineKind::Normal
            };
            console.push(kind, line);
            if let Ok(mut capture) = errors.lock() {
                capture.feed(line, is_stderr);
            }

            if !is_stderr && is_ready_line(line) && !ready.swap(true, Ordering::Relaxed) {
                let _ = tx.send(BgMsg::ProcReady {
                    id: id.clone(),
                    pid,
                });
            }

            let lower = line.to_lowercase();
            if is_port_in_use_line(&lower) {
                console.push(
                    LineKind::Error,
                    format!("[ERROR] {}", t(lang, "err_port_in_use")),
                );
                let _ = tx.send(BgMsg::ProcError {
                    id: id.clone(),
                    pid,
                    key: "err_port_in_use",
                });
            }

            let new_players = if let Some(n) = parse_players_count(&lower) {
                let old = players.swap(n, Ordering::Relaxed);
                (old != n).then_some(n)
            } else if line.contains("joined the game") {
                Some(players.fetch_add(1, Ordering::Relaxed) + 1)
            } else if line.contains("left the game") {
                let old = players
                    .try_update(Ordering::Relaxed, Ordering::Relaxed, |v| {
                        Some(v.saturating_sub(1))
                    })
                    .unwrap_or(0);
                Some(old.saturating_sub(1))
            } else {
                None
            };
            if let Some(n) = new_players {
                let _ = tx.send(BgMsg::ProcPlayers {
                    id: id.clone(),
                    pid,
                    players: n,
                });
            }
            notify();
        }
    });
}

fn check_eula(dir: &Path) -> Result<(), &'static str> {
    match std::fs::read_to_string(dir.join("eula.txt")) {
        Ok(text) => {
            let accepted = text.lines().any(|line| {
                let line = line.trim();
                !line.starts_with('#')
                    && line
                        .split_once('=')
                        .map(|(k, v)| {
                            k.trim().eq_ignore_ascii_case("eula")
                                && v.trim().eq_ignore_ascii_case("true")
                        })
                        .unwrap_or(false)
            });
            if accepted {
                Ok(())
            } else {
                Err("err_eula_not_accepted")
            }
        }
        Err(_) => Err("err_eula_missing"),
    }
}

fn is_ready_line(line: &str) -> bool {
    line.contains("Done (")
        || line.contains("Done!")
        || line.contains("For help, type")
        || (line.contains("NEOFORGE") && line.contains("Loaded"))
}

fn is_port_in_use_line(lower: &str) -> bool {
    lower.contains("failed to bind")
        || lower.contains("address already in use")
        || lower.contains("bindexception")
}

/// Parses "there are N players of a max of M" from a lowercased line.
fn parse_players_count(lower: &str) -> Option<u32> {
    let idx = lower.find("there are ")? + "there are ".len();
    let rest = &lower[idx..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    if !rest[digits.len()..].starts_with(" player") {
        return None;
    }
    digits.parse().ok()
}

/// Reads one line, keeping at most `limit` bytes in `buf`.
/// The rest of a very long line is read and discarded so memory stays bounded.
fn read_line_limited<R: BufRead>(
    reader: &mut R,
    buf: &mut Vec<u8>,
    limit: usize,
) -> io::Result<usize> {
    buf.clear();
    let mut total = 0usize;
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            return Ok(total);
        }
        let (consume, done) = match available.iter().position(|&b| b == b'\n') {
            Some(idx) => (idx + 1, true),
            None => (available.len(), false),
        };
        if buf.len() < limit {
            let take = consume.min(limit - buf.len());
            buf.extend_from_slice(&available[..take]);
        }
        reader.consume(consume);
        total += consume;
        if done {
            return Ok(total);
        }
    }
}

/// Strips ANSI escape sequences, carriage returns and control characters
/// (except tab) from server output.
pub fn sanitize_line(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if matches!(chars.peek(), Some('[')) {
                chars.next();
                for ch in chars.by_ref() {
                    if ('@'..='~').contains(&ch) {
                        break;
                    }
                }
            }
            continue;
        }
        if c.is_control() && c != '\t' {
            continue;
        }
        out.push(c);
    }
    out
}

pub(crate) fn kill_tree(pid: Option<u32>) {
    let Some(pid) = pid else {
        return;
    };
    let mut cmd = Command::new(system_tool("taskkill.exe"));
    cmd.args(["/PID", &pid.to_string(), "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let _ = cmd.status();
}

fn pid_alive(pid: u32) -> bool {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
        use windows_sys::Win32::System::Threading::{
            GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut code: u32 = 0;
        let ok = GetExitCodeProcess(handle, &mut code);
        CloseHandle(handle);
        ok != 0 && code == STILL_ACTIVE as u32
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ansi_sequences_are_stripped() {
        let input = "\x1b[32m[12:00:00 INFO]\x1b[0m Done (0.5s)!\r";
        assert_eq!(sanitize_line(input), "[12:00:00 INFO] Done (0.5s)!");
        assert_eq!(sanitize_line("plain text"), "plain text");
    }

    #[test]
    fn control_chars_are_stripped_except_tab() {
        assert_eq!(sanitize_line("a\tb\u{7}c\u{0}d\u{7f}"), "a\tbcd");
    }

    #[test]
    fn long_lines_are_truncated_but_fully_consumed() {
        let data = format!("{}\nnext\n", "x".repeat(MAX_CONSOLE_LINE_BYTES + 100));
        let mut reader = BufReader::new(data.as_bytes());
        let mut buf = Vec::new();
        let n = read_line_limited(&mut reader, &mut buf, MAX_CONSOLE_LINE_BYTES).unwrap();
        assert_eq!(n, MAX_CONSOLE_LINE_BYTES + 101);
        assert_eq!(buf.len(), MAX_CONSOLE_LINE_BYTES);
        read_line_limited(&mut reader, &mut buf, MAX_CONSOLE_LINE_BYTES).unwrap();
        assert_eq!(buf, b"next\n");
        assert_eq!(
            read_line_limited(&mut reader, &mut buf, MAX_CONSOLE_LINE_BYTES).unwrap(),
            0
        );
    }

    #[test]
    fn players_count_parsing() {
        assert_eq!(
            parse_players_count("there are 2 players of a max of 20"),
            Some(2)
        );
        assert_eq!(
            parse_players_count("there are 0 players of a max of 20"),
            Some(0)
        );
        assert_eq!(parse_players_count("there are 2 players"), Some(2));
        assert_eq!(parse_players_count("there are none"), None);
    }

    #[test]
    fn console_buffer_caps_lines() {
        let buf = ConsoleBuffer::default();
        for i in 0..(MAX_CONSOLE_LINES + 10) {
            buf.push(LineKind::Normal, format!("line {i}"));
        }
        let lines = buf.snapshot();
        assert_eq!(lines.len(), MAX_CONSOLE_LINES);
        assert_eq!(lines[0].text, "line 10");
        assert_eq!(buf.revision(), (MAX_CONSOLE_LINES + 10) as u64);
        buf.clear();
        assert!(buf.snapshot().is_empty());
        assert_eq!(buf.revision(), (MAX_CONSOLE_LINES + 11) as u64);
    }

    #[test]
    fn error_block_prefers_class_file_version() {
        let lines = vec![
            "Exception in thread main".to_string(),
            "UnsupportedClassVersionError: class file version 65.0".to_string(),
        ];
        match extract_error_block(&lines) {
            ExtractedError::ClassFile(l) => assert!(l.contains("class file version")),
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn error_block_captures_mod_incompatibility_until_stack_trace() {
        let lines = vec![
            "Some error before".to_string(),
            "Incompatible mods found!".to_string(),
            "A potential solution has been determined".to_string(),
            "at net.fabricmc.Loader.main(Loader.java:1)".to_string(),
            "at other.Frame".to_string(),
        ];
        assert_eq!(
            extract_error_block(&lines),
            ExtractedError::Block(vec![
                "Incompatible mods found!".to_string(),
                "A potential solution has been determined".to_string(),
            ])
        );
    }

    #[test]
    fn error_block_falls_back_to_first_two_lines() {
        let lines = vec![
            "first".to_string(),
            "second".to_string(),
            "third".to_string(),
        ];
        assert_eq!(
            extract_error_block(&lines),
            ExtractedError::Block(vec!["first".to_string(), "second".to_string()])
        );
        assert_eq!(extract_error_block(&[]), ExtractedError::None);
    }

    #[test]
    fn readiness_and_port_checks() {
        assert!(is_ready_line(
            "[12:00:00 INFO]: Done (1.234s)! For help, type \"help\""
        ));
        assert!(is_ready_line("NEOFORGE Loaded"));
        assert!(!is_ready_line("Starting minecraft server"));
        assert!(is_port_in_use_line(
            "java.net.bindexception: address already in use"
        ));
        assert!(!is_port_in_use_line("all good"));
    }

    #[test]
    fn eula_check_requires_eula_true() {
        let dir = std::env::temp_dir().join(format!("konserva-eula-check-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(check_eula(&dir), Err("err_eula_missing"));
        std::fs::write(dir.join("eula.txt"), "eula=false\n").unwrap();
        assert_eq!(check_eula(&dir), Err("err_eula_not_accepted"));
        std::fs::write(dir.join("eula.txt"), "# comment\nEULA=TRUE\n").unwrap();
        assert_eq!(check_eula(&dir), Ok(()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn args_file_tokens_are_appended() {
        let dir = std::env::temp_dir().join(format!("konserva-args-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("win_args.txt");
        std::fs::write(&file, "-p lib/a.jar\ncom.example.Main\n").unwrap();
        let mut args = Vec::new();
        append_args_file(&mut args, &file);
        assert_eq!(args, vec!["-p", "lib/a.jar", "com.example.Main"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn args_file_parser_preserves_quoted_paths_and_comments() {
        let text = r#"# comment
"C:\\Program Files\\mods\\a.jar"
-Dname='two words' C:\plain\path.jar
"-Dquote=\"x\""
"#;
        assert_eq!(
            parse_args_text(text),
            vec![
                "C:\\Program Files\\mods\\a.jar",
                "-Dname=two words",
                "C:\\plain\\path.jar",
                "-Dquote=\"x\"",
            ]
        );
    }
}
