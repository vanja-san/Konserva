use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::mpsc::UnboundedSender;

use crate::api;
use crate::events::BgMsg;
use crate::i18n::{Lang, t, t_fmt};
use crate::java;
use crate::log;
use crate::model::{AppConfig, Server, validate_loader_version, validate_mc_version};
use crate::paths::Paths;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const INSTALL_TIMEOUT: Duration = Duration::from_secs(300);

static INSTALLER_FILE_SEQ: AtomicU64 = AtomicU64::new(0);

/// Removes a temporary installer jar on every return path, including cancellation.
struct TempFile(PathBuf);

impl TempFile {
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn installer_temp_file_in(dir: &Path, label: &str) -> TempFile {
    let seq = INSTALLER_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let name = format!("{label}-{}-{nanos:x}-{seq}.jar", std::process::id());
    TempFile(dir.join(name))
}

fn installer_temp_file(label: &str) -> TempFile {
    installer_temp_file_in(&Paths::get().downloads_dir(), label)
}

#[derive(Clone)]
pub struct Reporter {
    tx: UnboundedSender<BgMsg>,
    notify: crate::notify::Notify,
    lang: Lang,
}

impl Reporter {
    pub fn new(tx: UnboundedSender<BgMsg>, notify: crate::notify::Notify, lang: Lang) -> Self {
        Self { tx, notify, lang }
    }

    pub fn progress(&self, line: impl Into<String>, percent: Option<f32>) {
        let _ = self.tx.send(BgMsg::InstallProgress {
            line: line.into(),
            percent,
        });
        (self.notify)();
    }

    pub fn status(&self, key: &str, percent: Option<f32>) {
        self.progress(t(self.lang, key), percent);
    }
}

pub async fn install_server(
    client: &reqwest::Client,
    config: &AppConfig,
    server: &Server,
    reporter: &Reporter,
    cancel: Arc<AtomicBool>,
) -> Result<(), String> {
    if !validate_mc_version(&server.mc_version) {
        return Err("err_invalid_version".to_string());
    }
    if let Some(loader) = server.mod_loader.loader_version.as_deref() {
        let loader = loader.trim();
        if !loader.is_empty() && !validate_loader_version(loader) {
            return Err("err_invalid_version".to_string());
        }
    }
    let dir = PathBuf::from(&server.path);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| format!("err_install_files|cannot create server folder: {e}"))?;

    match server.loader_type() {
        crate::model::ModLoaderType::Vanilla => {
            install_vanilla(client, config, server, &dir, reporter, &cancel).await?
        }
        crate::model::ModLoaderType::Paper => {
            install_paper(client, server, &dir, reporter, &cancel).await?
        }
        crate::model::ModLoaderType::Fabric => {
            install_fabric(client, config, server, &dir, reporter, &cancel).await?
        }
        crate::model::ModLoaderType::Quilt => {
            install_quilt(client, config, server, &dir, reporter, &cancel).await?
        }
        crate::model::ModLoaderType::Forge => {
            install_forge(client, config, server, &dir, reporter, &cancel).await?
        }
        crate::model::ModLoaderType::NeoForge => {
            install_neoforge(client, config, server, &dir, reporter, &cancel).await?
        }
    };

    write_eula(&dir)?;
    reporter.status("installer_complete", Some(100.0));
    log::info(
        "installer",
        format!(
            "installed {} for {}",
            server.loader_type().display_name(),
            server.name
        ),
    );
    Ok(())
}

fn write_eula(dir: &Path) -> Result<(), String> {
    let date = chrono::Local::now().format("%a %b %d %H:%M:%S %Z %Y");
    let content = format!(
        "#By changing the setting below to TRUE you are indicating your agreement to our EULA (https://aka.ms/MinecraftEULA).\n#{} \neula=true\n",
        date
    );
    fs::write(dir.join("eula.txt"), content)
        .map_err(|e| format!("err_install_files|cannot write eula.txt: {e}"))
}

async fn download_range(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    range: (f32, f32),
    label: &str,
    reporter: &Reporter,
    cancel: &Arc<AtomicBool>,
) -> Result<(), String> {
    let (start, end) = range;
    let rep = reporter.clone();
    let label = label.to_string();
    let text = t_fmt(reporter.lang, "installer_downloading_file", &[&label]);
    reporter.progress(text.clone(), Some(start));
    let mut last = -2.0f32;
    let res = api::download_file(
        client,
        url,
        dest,
        move |done, total| {
            if let Some(total) = total.filter(|t| *t > 0) {
                let pct = done as f32 / total as f32;
                let mapped = start + (end - start) * pct;
                if (mapped - last).abs() >= 1.0 {
                    last = mapped;
                    rep.progress(text.clone(), Some(mapped));
                }
            }
        },
        cancel,
    )
    .await;
    if let Err(e) = &res
        && e != "err_install_cancelled"
    {
        log::warn("installer", format!("download {url} failed: {e}"));
    }
    res
}

/// Returns the URL that succeeded.
async fn download_first(
    client: &reqwest::Client,
    urls: &[String],
    dest: &Path,
    range: (f32, f32),
    label: &str,
    reporter: &Reporter,
    cancel: &Arc<AtomicBool>,
) -> Result<String, String> {
    let mut last_err = String::from("err_download_failed");
    for url in urls {
        match download_range(client, url, dest, range, label, reporter, cancel).await {
            Ok(()) => return Ok(url.clone()),
            Err(e) if e == "err_install_cancelled" => return Err(e),
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

/// Checks an installer jar against the `.sha1` file on its Maven host.
/// Refuses to run an installer whose checksum cannot be verified.
async fn verify_installer_checksum(
    client: &reqwest::Client,
    url: &str,
    path: &Path,
) -> Result<(), String> {
    let Some(expected) = api::fetch_maven_sha1(client, url).await else {
        return Err(format!("err_checksum_missing|no SHA-1 published for {url}"));
    };
    if let Err(e) = api::verify_file_sha1(path, &expected, None).await {
        let _ = tokio::fs::remove_file(path).await;
        return Err(e);
    }
    Ok(())
}

async fn install_vanilla(
    client: &reqwest::Client,
    config: &AppConfig,
    server: &Server,
    dir: &Path,
    reporter: &Reporter,
    cancel: &Arc<AtomicBool>,
) -> Result<(), String> {
    reporter.status("installer_fetch_mc_list", Some(2.0));
    let versions = api::fetch_mc_versions(client, config.download_source).await?;
    let entry = versions
        .iter()
        .find(|v| v.id == server.mc_version)
        .ok_or_else(|| "err_version_not_found".to_string())?;
    reporter.status("installer_fetch_version_details", Some(8.0));
    let dl = api::fetch_vanilla_server_download(client, &entry.url).await?;
    if dl.size > api::MAX_DOWNLOAD_BYTES {
        return Err("err_download_too_large|server download exceeds size limit".to_string());
    }
    let dest = dir.join("server.jar");
    download_range(
        client,
        &dl.url,
        &dest,
        (10.0, 95.0),
        "server.jar",
        reporter,
        cancel,
    )
    .await?;
    if let Err(e) = api::verify_file_sha1(&dest, &dl.sha1, Some(dl.size)).await {
        let _ = tokio::fs::remove_file(&dest).await;
        return Err(e);
    }
    Ok(())
}

async fn install_paper(
    client: &reqwest::Client,
    server: &Server,
    dir: &Path,
    reporter: &Reporter,
    cancel: &Arc<AtomicBool>,
) -> Result<(), String> {
    reporter.status("installer_fetch_paper", Some(5.0));
    let builds = api::fetch_paper_builds(client, &server.mc_version).await?;
    if builds.is_empty() {
        return Err("err_version_not_found".to_string());
    }
    let chosen = if let Some(lv) = server
        .mod_loader
        .loader_version
        .as_deref()
        .filter(|v| !v.trim().is_empty())
    {
        let wanted: String = lv.chars().take_while(|c| c.is_ascii_digit()).collect();
        builds
            .iter()
            .find(|b| b.id == wanted || b.id == lv.trim())
            .cloned()
    } else {
        None
    }
    .or_else(|| {
        builds
            .iter()
            .find(|b| b.channel.eq_ignore_ascii_case("STABLE"))
            .cloned()
    })
    .or_else(|| builds.first().cloned())
    .ok_or_else(|| "err_version_not_found".to_string())?;

    let dest = dir.join("server.jar");
    download_range(
        client,
        &chosen.url,
        &dest,
        (10.0, 95.0),
        "server.jar",
        reporter,
        cancel,
    )
    .await?;
    if let Err(e) = api::verify_file_sha256(&dest, &chosen.sha256).await {
        let _ = tokio::fs::remove_file(&dest).await;
        return Err(e);
    }
    Ok(())
}

async fn install_fabric(
    client: &reqwest::Client,
    config: &AppConfig,
    server: &Server,
    dir: &Path,
    reporter: &Reporter,
    cancel: &Arc<AtomicBool>,
) -> Result<(), String> {
    let loader = match server
        .mod_loader
        .loader_version
        .as_deref()
        .filter(|v| !v.trim().is_empty())
    {
        Some(v) => v.to_string(),
        None => {
            reporter.status("installer_fetch_fabric_loaders", Some(5.0));
            api::fetch_fabric_loaders(client, &server.mc_version)
                .await?
                .into_iter()
                .next()
                .ok_or_else(|| "err_version_not_found".to_string())?
        }
    };
    if !validate_loader_version(&loader) {
        return Err("err_invalid_version".to_string());
    }
    reporter.status("installer_fetch_fabric_installer", Some(10.0));
    let installer = api::fetch_fabric_installer(client).await?;
    if !validate_loader_version(&installer) {
        return Err("err_invalid_version".to_string());
    }
    let installer_file = installer_temp_file("fabric-installer");
    let installer_path = installer_file.path();
    let installer_url = api::fabric_installer_url(&installer);
    download_range(
        client,
        &installer_url,
        installer_path,
        (10.0, 30.0),
        "fabric-installer.jar",
        reporter,
        cancel,
    )
    .await?;
    verify_installer_checksum(client, &installer_url, installer_path).await?;

    let required = java::required_java_major(&server.mc_version);
    let java = java::executable_for_major(config, required);
    let args = vec![
        "-jar".to_string(),
        installer_path.to_string_lossy().to_string(),
        "server".to_string(),
        "-dir".to_string(),
        dir.to_string_lossy().to_string(),
        "-mcversion".to_string(),
        server.mc_version.clone(),
        "-loader".to_string(),
        loader,
        "-downloadMinecraft".to_string(),
    ];
    let result = run_java_process(&java, &args, dir, reporter, cancel).await?;
    drop(installer_file);

    let installed = dir.join("fabric-server-launch.jar").is_file();
    if (result.code != Some(0) && !result.success_marker) || !installed {
        return Err("err_installer_failed".to_string());
    }
    wait_for_files_stable(dir, 60).await;
    Ok(())
}

async fn install_quilt(
    client: &reqwest::Client,
    config: &AppConfig,
    server: &Server,
    dir: &Path,
    reporter: &Reporter,
    cancel: &Arc<AtomicBool>,
) -> Result<(), String> {
    reporter.status("installer_fetch_quilt_installer", Some(3.0));
    let installer = api::fetch_quilt_installer(client).await?;
    let installer_file = installer_temp_file("quilt-installer");
    let installer_path = installer_file.path();
    download_range(
        client,
        &installer.url,
        installer_path,
        (5.0, 20.0),
        "quilt-installer.jar",
        reporter,
        cancel,
    )
    .await?;
    match installer.sha1.as_deref() {
        Some(sha1) => api::verify_file_sha1(installer_path, sha1, None).await?,
        None => verify_installer_checksum(client, &installer.url, installer_path).await?,
    }

    let required = java::required_java_major(&server.mc_version);
    let java = java::executable_for_major(config, required);
    let args = vec![
        "-Dfile.encoding=UTF-8".to_string(),
        "-jar".to_string(),
        installer_path.to_string_lossy().to_string(),
        "install".to_string(),
        "server".to_string(),
        server.mc_version.clone(),
        "--download-server".to_string(),
    ];
    let result = run_java_process(&java, &args, dir, reporter, cancel).await?;
    drop(installer_file);

    // Quilt installs into `server\`; move the files up into the server folder.
    let nested = dir.join("server");
    if nested.is_dir() {
        if let Ok(entries) = fs::read_dir(&nested) {
            for entry in entries.flatten() {
                let target = dir.join(entry.file_name());
                let src = entry.path();
                move_replace(&src, &target).map_err(|e| {
                    format!(
                        "err_install_files|failed to move Quilt files ({} -> {}): {e}",
                        src.display(),
                        target.display()
                    )
                })?;
            }
        }
        let _ = fs::remove_dir_all(&nested);
    }

    let has_quilt_jar = fs::read_dir(dir)
        .ok()
        .map(|rd| {
            rd.flatten().any(|e| {
                let n = e.file_name().to_string_lossy().to_lowercase();
                n.starts_with("quilt-server-") && n.ends_with(".jar")
            })
        })
        .unwrap_or(false);
    if result.code != Some(0) && !result.success_marker && !has_quilt_jar {
        return Err("err_installer_failed".to_string());
    }
    wait_for_files_stable(dir, 60).await;
    Ok(())
}

async fn resolve_forge_version(
    client: &reqwest::Client,
    mc: &str,
    selected: Option<&str>,
) -> Result<String, String> {
    if let Some(v) = selected.filter(|v| !v.trim().is_empty()) {
        let v = v.trim();
        if !validate_loader_version(v) {
            return Err("err_invalid_version".to_string());
        }
        return Ok(v.to_string());
    }
    if let Some(v) = api::fetch_forge_promo(client, mc, true).await
        && validate_loader_version(&v)
    {
        return Ok(v);
    }
    if let Some(v) = api::fetch_forge_promo(client, mc, false).await
        && validate_loader_version(&v)
    {
        return Ok(v);
    }
    api::fetch_forge_versions(client, mc)
        .await?
        .into_iter()
        .find(|v| validate_loader_version(v))
        .ok_or_else(|| "err_version_not_found".to_string())
}

async fn install_forge(
    client: &reqwest::Client,
    config: &AppConfig,
    server: &Server,
    dir: &Path,
    reporter: &Reporter,
    cancel: &Arc<AtomicBool>,
) -> Result<(), String> {
    reporter.status("installer_resolve_forge", Some(2.0));
    let version = resolve_forge_version(
        client,
        &server.mc_version,
        server.mod_loader.loader_version.as_deref(),
    )
    .await?;
    let installer_file = installer_temp_file("forge-installer");
    let installer_path = installer_file.path();
    let urls = api::forge_installer_urls(&server.mc_version, &version);
    let installer_url = download_first(
        client,
        &urls,
        installer_path,
        (5.0, 25.0),
        "forge-installer.jar",
        reporter,
        cancel,
    )
    .await?;
    verify_installer_checksum(client, &installer_url, installer_path).await?;

    let required = java::required_java_major(&server.mc_version);
    let java = java::executable_for_major(config, required);
    let args = vec![
        "-Dfile.encoding=UTF-8".to_string(),
        "-jar".to_string(),
        installer_path.to_string_lossy().to_string(),
        "--installServer".to_string(),
    ];
    let result = run_java_process(&java, &args, dir, reporter, cancel).await?;
    drop(installer_file);

    let has_forge = dir.join("run.bat").exists()
        || dir.join("libraries").is_dir()
        || fs::read_dir(dir)
            .ok()
            .map(|rd| {
                rd.flatten().any(|e| {
                    let n = e.file_name().to_string_lossy().to_lowercase();
                    n.starts_with("forge-") && n.ends_with(".jar")
                })
            })
            .unwrap_or(false);
    if result.code != Some(0) && !result.success_marker && !has_forge {
        return Err("err_installer_failed".to_string());
    }

    // Copy the universal jar to the server root for older Forge launches.
    let lib_forge = dir
        .join("libraries")
        .join("net")
        .join("minecraftforge")
        .join("forge");
    if let Some(universal) = find_file(&lib_forge, |n: &str| n.ends_with("-universal.jar")) {
        let target = dir.join(format!("forge-{version}.jar"));
        if let Err(e) = fs::copy(&universal, &target) {
            log::warn("installer", format!("failed to copy universal jar: {e}"));
        }
    }
    wait_for_files_stable(dir, 60).await;
    Ok(())
}

async fn resolve_neoforge_version(
    client: &reqwest::Client,
    mc: &str,
    selected: Option<&str>,
) -> Result<String, String> {
    if let Some(v) = selected.filter(|v| !v.trim().is_empty()) {
        let v = v.trim();
        if !validate_loader_version(v) {
            return Err("err_invalid_version".to_string());
        }
        return Ok(v.to_string());
    }
    api::fetch_neoforge_versions(client, mc)
        .await?
        .into_iter()
        .find(|v| validate_loader_version(v))
        .ok_or_else(|| "err_version_not_found".to_string())
}

#[derive(serde::Serialize)]
struct NeoForgeLaunch {
    #[serde(rename = "ClassPath")]
    class_path: String,
    #[serde(rename = "MainClass")]
    main_class: String,
    #[serde(rename = "ArgsFile")]
    args_file: Option<String>,
}

async fn install_neoforge(
    client: &reqwest::Client,
    config: &AppConfig,
    server: &Server,
    dir: &Path,
    reporter: &Reporter,
    cancel: &Arc<AtomicBool>,
) -> Result<(), String> {
    reporter.status("installer_resolve_neoforge", Some(2.0));
    let version = resolve_neoforge_version(
        client,
        &server.mc_version,
        server.mod_loader.loader_version.as_deref(),
    )
    .await?;
    let installer_file = installer_temp_file("neoforge-installer");
    let installer_path = installer_file.path();
    let urls = api::neoforge_installer_urls(&server.mc_version, &version);
    let installer_url = download_first(
        client,
        &urls,
        installer_path,
        (5.0, 25.0),
        "neoforge-installer.jar",
        reporter,
        cancel,
    )
    .await?;
    verify_installer_checksum(client, &installer_url, installer_path).await?;

    let required = java::required_java_major(&server.mc_version);
    let java = java::executable_for_major(config, required);
    let args = vec![
        "-Dfile.encoding=UTF-8".to_string(),
        "-jar".to_string(),
        installer_path.to_string_lossy().to_string(),
        "--installServer".to_string(),
    ];
    let result = run_java_process(&java, &args, dir, reporter, cancel).await?;
    drop(installer_file);

    let has_neoforge = dir.join("run.bat").exists()
        || dir.join("libraries").is_dir()
        || fs::read_dir(dir)
            .ok()
            .map(|rd| {
                rd.flatten().any(|e| {
                    let n = e.file_name().to_string_lossy().to_lowercase();
                    n.starts_with("neoforge-") && n.ends_with(".jar")
                })
            })
            .unwrap_or(false);
    if result.code != Some(0) && !result.success_marker && !has_neoforge {
        return Err("err_installer_failed".to_string());
    }

    // Locate win_args.txt (or a universal jar fallback) and persist the launch description.
    let mut args_rel: Option<String> = None;
    for artifact in ["neoforge", "forge"] {
        let base = dir
            .join("libraries")
            .join("net")
            .join("neoforged")
            .join(artifact);
        if let Some(found) = find_file(&base, |n: &str| n == "win_args.txt")
            && let Ok(rel) = found.strip_prefix(dir)
        {
            args_rel = Some(rel.to_string_lossy().to_string());
            break;
        }
    }
    let (class_path, args_file) = if let Some(rel) = args_rel {
        (rel, Some("win_args.txt".to_string()))
    } else {
        let mut fallback = None;
        for artifact in ["neoforge", "forge"] {
            let base = dir
                .join("libraries")
                .join("net")
                .join("neoforged")
                .join(artifact);
            if let Some(found) = find_file(&base, |n: &str| n.ends_with("-universal.jar"))
                && let Ok(rel) = found.strip_prefix(dir)
            {
                fallback = Some(rel.to_string_lossy().to_string());
                break;
            }
        }
        let Some(rel) = fallback else {
            return Err("err_installer_failed".to_string());
        };
        (rel, None)
    };
    let launch = NeoForgeLaunch {
        class_path,
        main_class: "net.neoforged.bootstrap.Bootstrap".to_string(),
        args_file,
    };
    let json = serde_json::to_string_pretty(&launch)
        .map_err(|e| format!("err_install_files|cannot serialize .neoforge-launch.json: {e}"))?;
    fs::write(dir.join(".neoforge-launch.json"), json)
        .map_err(|e| format!("err_install_files|cannot write .neoforge-launch.json: {e}"))?;

    wait_for_files_stable(dir, 60).await;
    Ok(())
}

struct ProcessResult {
    code: Option<i32>,
    success_marker: bool,
}

async fn run_java_process(
    java: &Path,
    args: &[String],
    cwd: &Path,
    reporter: &Reporter,
    cancel: &Arc<AtomicBool>,
) -> Result<ProcessResult, String> {
    let mut cmd = tokio::process::Command::new(java);
    cmd.args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);
    let mut child = cmd.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            "err_java_not_found".to_string()
        } else {
            format!("err_process_launch|failed to start Java: {e}")
        }
    })?;

    let marker = Arc::new(AtomicBool::new(false));
    let mut readers = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        readers.push(spawn_reader(stdout, reporter.clone(), marker.clone()));
    }
    if let Some(stderr) = child.stderr.take() {
        readers.push(spawn_reader(stderr, reporter.clone(), marker.clone()));
    }

    let started = Instant::now();
    let status = loop {
        if cancel.load(Ordering::Relaxed) {
            terminate_child(&mut child).await;
            return Err("err_install_cancelled".to_string());
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if started.elapsed() > INSTALL_TIMEOUT {
                    terminate_child(&mut child).await;
                    return Err("err_install_timeout".to_string());
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            Err(e) => {
                terminate_child(&mut child).await;
                return Err(format!(
                    "err_install_failed|failed to wait for installer: {e}"
                ));
            }
        }
    };
    for reader in readers {
        let _ = reader.await;
    }
    Ok(ProcessResult {
        code: status.code(),
        success_marker: marker.load(Ordering::Relaxed),
    })
}

fn spawn_reader<R: tokio::io::AsyncRead + Unpin + Send + 'static>(
    pipe: R,
    reporter: Reporter,
    marker: Arc<AtomicBool>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut reader = BufReader::new(pipe);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let line = String::from_utf8_lossy(&buf);
                    let line = line.trim_end_matches(['\r', '\n']);
                    let lower = line.to_lowercase();
                    if lower.contains("installed successfully")
                        || lower.contains("successfully installed")
                    {
                        marker.store(true, Ordering::Relaxed);
                    }
                    reporter.progress(line.to_string(), None);
                }
            }
        }
    })
}

/// Waits until root jar files can be opened exclusively twice in a row (max `timeout_secs`).
async fn wait_for_files_stable(dir: &Path, timeout_secs: u64) {
    let dir = dir.to_path_buf();
    let _ = tokio::task::spawn_blocking(move || {
        let deadline = Instant::now() + Duration::from_secs(timeout_secs);
        let mut stable = 0;
        while Instant::now() < deadline {
            let jars: Vec<PathBuf> = fs::read_dir(&dir)
                .ok()
                .map(|rd| {
                    rd.flatten()
                        .map(|e| e.path())
                        .filter(|p| {
                            p.extension()
                                .and_then(|e| e.to_str())
                                .map(|e| e.eq_ignore_ascii_case("jar"))
                                .unwrap_or(false)
                        })
                        .collect()
                })
                .unwrap_or_default();
            if jars.is_empty() {
                return;
            }
            let all_free = jars.iter().all(|p| {
                #[cfg(windows)]
                {
                    use std::os::windows::fs::OpenOptionsExt;
                    fs::OpenOptions::new()
                        .read(true)
                        .share_mode(0)
                        .open(p)
                        .is_ok()
                }
                #[cfg(not(windows))]
                {
                    fs::File::open(p).is_ok()
                }
            });
            if all_free {
                stable += 1;
                if stable >= 2 {
                    return;
                }
            } else {
                stable = 0;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    })
    .await;
}

fn find_file(dir: &Path, pred: impl Fn(&str) -> bool) -> Option<PathBuf> {
    let mut stack = vec![dir.to_path_buf()];
    let mut found = Vec::new();
    while let Some(current) = stack.pop() {
        let Ok(entries) = fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if let Some(name) = path.file_name().and_then(|n| n.to_str())
                && pred(&name.to_lowercase())
            {
                found.push(path);
            }
        }
    }
    found.sort();
    found.pop()
}

/// Kills the installer JVM and its children (Forge/NeoForge spawn processors)
/// so they release server files before the install is reported as failed.
async fn terminate_child(child: &mut tokio::process::Child) {
    #[cfg(windows)]
    {
        crate::process::kill_tree(child.id());
    }
    #[cfg(not(windows))]
    {
        let _ = child.kill().await;
    }
    let _ = child.wait().await;
}

/// Moves `src` onto `target` without losing an existing target when the move fails.
fn move_replace(src: &Path, target: &Path) -> std::io::Result<()> {
    if std::fs::rename(src, target).is_ok() {
        return Ok(());
    }
    if !target.exists() {
        copy_recursive(src, target)?;
        if src.is_dir() {
            std::fs::remove_dir_all(src)?;
        } else {
            std::fs::remove_file(src)?;
        }
        return Ok(());
    }
    let mut backup_name = target.as_os_str().to_os_string();
    backup_name.push(format!(".konserva-old-{}", std::process::id()));
    let backup = PathBuf::from(backup_name);
    let _ = std::fs::remove_file(&backup);
    let _ = std::fs::remove_dir_all(&backup);
    std::fs::rename(target, &backup)?;
    match std::fs::rename(src, target).or_else(|_| {
        copy_recursive(src, target)?;
        if src.is_dir() {
            std::fs::remove_dir_all(src)
        } else {
            std::fs::remove_file(src)
        }
    }) {
        Ok(()) => {
            if backup.is_dir() {
                let _ = std::fs::remove_dir_all(&backup);
            } else {
                let _ = std::fs::remove_file(&backup);
            }
            Ok(())
        }
        Err(e) => {
            let _ = std::fs::rename(&backup, target);
            Err(e)
        }
    }
}

fn copy_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    if src.is_dir() {
        fs::create_dir_all(dst)?;
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            copy_recursive(&entry.path(), &dst.join(entry.file_name()))?;
        }
    } else {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(src, dst)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eula_written_with_true() {
        let dir = std::env::temp_dir().join(format!("konserva-eula-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        write_eula(&dir).unwrap();
        let text = fs::read_to_string(dir.join("eula.txt")).unwrap();
        assert!(text.contains("eula=true"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn find_file_searches_recursively() {
        let dir = std::env::temp_dir().join(format!("konserva-find-{}", std::process::id()));
        let nested = dir.join("a").join("b");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("win_args.txt"), "x").unwrap();
        let found = find_file(&dir, |n: &str| n == "win_args.txt");
        assert!(found.is_some());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn temp_installer_is_unique_and_removed_on_drop() {
        let dir = std::env::temp_dir().join(format!(
            "konserva-installer-temp-{}-{}",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::create_dir_all(&dir).unwrap();
        let first = installer_temp_file_in(&dir, "forge-installer");
        let second = installer_temp_file_in(&dir, "forge-installer");
        assert_ne!(first.path(), second.path());
        assert_eq!(first.path().parent(), Some(dir.as_path()));
        fs::write(first.path(), b"jar").unwrap();
        let path = first.path().to_path_buf();
        drop(first);
        assert!(!path.exists());
        drop(second);
        let _ = fs::remove_dir_all(&dir);
    }
}
