//! DPIMech background service: runs DPI engines with the privileges they need
//! and exposes them to the unprivileged GUI over IPC.
//!
//! Usage:
//!   dpimech-service run [--data-dir <path>]   run in the console (development)
//!   dpimech-service install | uninstall       register with the OS service manager
//!                                             (Windows SCM, systemd on Linux, launchd on macOS)
//!   dpimech-service service                   entry point used by the service manager
//!   dpimech-service unit --exe <path>         print the systemd unit (used to build packages)

mod acl;
mod crash;
mod defender;
mod dnscheck;
mod dohdns;
#[cfg(windows)]
mod firewall;
mod foreign;
mod health;
mod job;
mod lab;
mod launch;
#[cfg(target_os = "macos")]
mod launchd;
mod logs;
#[cfg(any(windows, target_os = "linux"))]
mod migrate;
mod netdns;
#[cfg(target_os = "linux")]
mod nfqueue;
mod packages;
mod perapp;
#[cfg(target_os = "linux")]
mod perapp_linux;
mod server;
#[cfg(target_os = "linux")]
mod sni;
mod supervisor;
#[cfg(target_os = "linux")]
mod systemd;
#[cfg(windows)]
mod winsvc;

use std::path::PathBuf;

use dpimech_core::paths::{DataDir, default_service_data_dir};
use tokio::sync::broadcast;

use crate::supervisor::Supervisor;

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let command = args.next().unwrap_or_else(|| "run".into());
    let mut data_dir = default_service_data_dir();
    let mut exe: Option<PathBuf> = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--data-dir" => {
                data_dir = PathBuf::from(
                    args.next()
                        .ok_or_else(|| anyhow::anyhow!("--data-dir needs a path"))?,
                )
            }
            "--exe" => {
                exe = Some(PathBuf::from(
                    args.next()
                        .ok_or_else(|| anyhow::anyhow!("--exe needs a path"))?,
                ))
            }
            other => anyhow::bail!("unknown argument: {other}"),
        }
    }
    let data = DataDir::new(data_dir);
    #[cfg(not(target_os = "linux"))]
    let _ = exe; // only the Linux `unit` command takes --exe

    match command.as_str() {
        "run" => {
            init_tracing(None);
            run_until(data, shutdown_signal())
        }
        #[cfg(windows)]
        "install" => log_install(&data, winsvc::install(&data)),
        #[cfg(windows)]
        "uninstall" => {
            netdns::restore_on_uninstall(&data);
            winsvc::uninstall()
        }
        #[cfg(windows)]
        "service" => {
            std::fs::create_dir_all(data.logs_dir())?;
            init_tracing(Some(data.logs_dir().join("service.log")));
            winsvc::run_dispatcher(data)
        }
        #[cfg(target_os = "linux")]
        "install" => log_install(&data, systemd::install(&data)),
        #[cfg(target_os = "linux")]
        "uninstall" => {
            netdns::restore_on_uninstall(&data);
            systemd::uninstall()
        }
        #[cfg(target_os = "macos")]
        "install" => log_install(&data, launchd::install(&data)),
        #[cfg(target_os = "macos")]
        "uninstall" => {
            netdns::restore_on_uninstall(&data);
            launchd::uninstall()
        }
        #[cfg(target_os = "macos")]
        "service" => {
            // stdout/stderr go to the log file named in the launchd plist.
            init_tracing(None);
            if let Err(e) = acl::harden_data_dir(&data.root) {
                tracing::error!("could not secure {}: {e:#}", data.root.display());
            }
            run_until(data, shutdown_signal())
        }
        #[cfg(target_os = "linux")]
        "unit" => {
            let exe = exe.ok_or_else(|| anyhow::anyhow!("unit needs --exe <path>"))?;
            print!("{}", systemd::unit_file(&exe, &data.root));
            Ok(())
        }
        #[cfg(target_os = "linux")]
        "service" => {
            // stdout goes to the journal.
            init_tracing(None);
            // Re-applied on every start in case someone loosened the permissions.
            if let Err(e) = acl::harden_data_dir(&data.root) {
                tracing::error!("could not secure {}: {e:#}", data.root.display());
            }
            run_until(data, shutdown_signal())
        }
        other => anyhow::bail!("unknown command: {other}"),
    }
}

/// `install` usually runs hidden behind an elevation prompt, so its outcome also goes to
/// `<data>/logs/install.log`, where the GUI reads it to explain a failure.
fn log_install(data: &DataDir, result: anyhow::Result<()>) -> anyhow::Result<()> {
    let line = match &result {
        Ok(()) => "ok".to_owned(),
        Err(e) => format!("error: {e:#}"),
    };
    let dir = data.logs_dir();
    if std::fs::create_dir_all(&dir).is_ok() {
        let _ = std::fs::write(dir.join("install.log"), format!("{line}\n"));
    }
    result
}

/// Runs the service until `shutdown` resolves, then stops every engine.
pub fn run_until(
    data: DataDir,
    shutdown: impl std::future::Future<Output = ()>,
) -> anyhow::Result<()> {
    std::fs::create_dir_all(&data.root)?;
    crash::install(data.logs_dir());
    #[cfg(debug_assertions)]
    if std::env::var_os("DPIMECH_DEBUG_PANIC").is_some() {
        panic!("test crash (DPIMECH_DEBUG_PANIC)");
    }
    // A crashed service may have left nfqws' queue rules behind (harmless thanks to
    // `bypass`, but stale).
    #[cfg(target_os = "linux")]
    if is_root() {
        nfqueue::remove();
        perapp_linux::remove_leftovers();
    }
    let runtime = tokio::runtime::Runtime::new()?;
    runtime.block_on(async {
        let (events, _) = broadcast::channel(256);
        let dns_data = data.clone();
        let dns_stop = data.clone();
        let supervisor = Supervisor::new(data, events.clone())?;
        // Before anything else asks DNS: the system may point to DPIMech's own server.
        {
            let (data, logs) = (dns_data.clone(), supervisor.logs.clone());
            let _ = tokio::task::spawn_blocking(move || netdns::resume(&data, logs)).await;
        }
        supervisor.spawn_background().await;
        // A DNS service chosen in DPIMech also goes to connections that come up later. Every 15 s:
        // after a restart Wi-Fi connects just after the service starts, and its own (blocking) DNS
        // answered for up to a minute before (a user's report). The check is cheap and changes
        // nothing when all is set.
        tokio::spawn(async move {
            loop {
                let data = dns_data.clone();
                let _ = tokio::task::spawn_blocking(move || netdns::keep(&data)).await;
                tokio::time::sleep(std::time::Duration::from_secs(15)).await;
            }
        });

        let result = tokio::select! {
            r = server::serve(supervisor.clone(), events) => r,
            _ = shutdown => Ok(()),
        };
        supervisor.stop_all().await;
        let _ = tokio::task::spawn_blocking(move || netdns::suspend(&dns_stop)).await;
        // Give engines a moment to exit after the kill signal.
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        result
    })
}

#[cfg(target_os = "linux")]
fn is_root() -> bool {
    // SAFETY: geteuid has no preconditions.
    unsafe { libc::geteuid() == 0 }
}

/// Ctrl+C, or SIGTERM from the service manager / `kill`.
async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut term) => {
                tokio::select! {
                    _ = tokio::signal::ctrl_c() => {}
                    _ = term.recv() => {}
                }
            }
            Err(_) => {
                let _ = tokio::signal::ctrl_c().await;
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;

fn init_tracing(log_file: Option<PathBuf>) {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let builder = tracing_subscriber::fmt().with_env_filter(filter);
    match log_file.and_then(|p| {
        // One old file is kept; the service starts at every boot, which is often enough.
        if std::fs::metadata(&p).is_ok_and(|m| m.len() > MAX_LOG_BYTES) {
            let _ = std::fs::rename(&p, p.with_extension("log.1"));
        }
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(p)
            .ok()
    }) {
        Some(file) => builder
            .with_ansi(false)
            .with_writer(std::sync::Mutex::new(file))
            .init(),
        None => builder.init(),
    }
}
