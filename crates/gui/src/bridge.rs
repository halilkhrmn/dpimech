//! Background thread that owns the IPC connection and pushes updates into the UI.

use crate::i18n::tr;
use std::time::Duration;

use dpimech_core::ipc::{Client, Event, Reply, Request};
use dpimech_core::lab::LabRequest;
use dpimech_core::model::{EngineKind, LogLevel, LogLine, Profile};
use dpimech_core::packages::{BLOCKED_BY_ANTIVIRUS, PackageId, PackageInfo, PackageTask};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel, Weak};
use tokio::sync::mpsc;

use crate::{AppWindow, LogItem, PackageItem, Page, convert, labui, wizard};

/// How often to look for other DPI tools running next to DPIMech.
const FOREIGN_CHECK: Duration = Duration::from_secs(30);

pub enum Command {
    /// A public DNS service by name (`catalog::PUBLIC_DNS`), or `None` for the network's own.
    SetDns(Option<String>),
    Save(Profile),
    Delete(String),
    Start(String),
    Stop(String),
    /// Hotkey: stop everything that runs, or bring back what ran last time.
    ToggleAll,
    CheckUpdates,
    InstallPackage(PackageId),
    RemovePackage(PackageId),
    LabStrategies(EngineKind),
    LabRefresh(EngineKind),
    DetectIsp,
    StartLab(LabRequest),
    CancelLab,
    /// Setup wizard: save a finished profile and switch it on.
    SaveAndStart(Profile),
    /// Run a profile's connection check now.
    CheckProfile(String),
    CheckAppUpdate,
    AddDefenderExclusion,
    SetDetailedLog(bool),
    /// Windows: run the downloaded update's installer (through the service).
    InstallUpdate,
}

/// One check per app start, so an update found while the window was closed still shows up.
static CHECKED_THIS_SESSION: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
/// A download is in progress; a second one would only race it.
static PREPARING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The user's "detailed log" choice, sent again whenever the service (re)connects.
static DETAILED_LOG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_detailed_log(on: bool) {
    DETAILED_LOG.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn spawn(ui: Weak<AppWindow>, commands: mpsc::UnboundedReceiver<Command>) {
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("tokio runtime");
        runtime.block_on(run(ui, commands));
    });
}

async fn run(ui: Weak<AppWindow>, mut commands: mpsc::UnboundedReceiver<Command>) {
    let mut last_active: Vec<String> = Vec::new();
    loop {
        // A test cannot outlive the connection to the service that ran it.
        crate::tray::set_testing(false);
        // Events flow from the moment of connecting; lines logged before `RecentLogs` is answered
        // come both in its reply and as events (a user's report: the start-up lines twice).
        let connected_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64)
            .saturating_sub(2000);
        let Ok((client, mut events)) = Client::connect().await else {
            set_connected(&ui, false, tr("Start it with: dpimech-service run"));
            // Drop commands issued while offline instead of replaying them later.
            while commands.try_recv().is_ok() {}
            tokio::time::sleep(Duration::from_secs(2)).await;
            continue;
        };

        let info = match client
            .request(Request::Hello {
                client_version: dpimech_core::VERSION.into(),
                app: true,
            })
            .await
        {
            Ok(Reply::Hello {
                service_version,
                data_dir,
                crash,
            }) => {
                if let Some(text) = crash {
                    let _ =
                        ui.upgrade_in_event_loop(move |ui| crate::offer_crash_report(&ui, text));
                }
                trf!("Version {} · data in {}", service_version, data_dir)
            }
            _ => String::new(),
        };
        set_connected(&ui, true, info);
        let _ = client
            .request(Request::SetDetailedLog {
                on: DETAILED_LOG.load(std::sync::atomic::Ordering::Relaxed),
            })
            .await;
        refresh_profiles(&ui, &client).await;
        refresh_packages(&ui, &client).await;
        if let Ok(Reply::DomainPacks { packs }) = client.request(Request::DomainPacks).await {
            let _ = ui.upgrade_in_event_loop(move |ui| crate::apply_domain_packs(&ui, packs));
        }
        if !CHECKED_THIS_SESSION.swap(true, std::sync::atomic::Ordering::Relaxed)
            && let Ok(Reply::AppUpdate {
                latest: Some(latest),
                url,
                ..
            }) = client.request(Request::CheckAppUpdate).await
        {
            update_found(&ui, &client, latest, url);
        }
        if let Ok(Reply::DefenderStatus { excluded }) =
            client.request(Request::DefenderStatus).await
        {
            let _ = ui.upgrade_in_event_loop(move |ui| ui.set_defender_excluded(excluded));
        }
        let mut repeats = LogRepeats::default();
        if let Ok(Reply::Logs { lines }) = client.request(Request::RecentLogs).await {
            repeats = LogRepeats::new(&lines, connected_ms);
            replace_logs(&ui, lines);
        }

        let mut foreign_check = tokio::time::interval(FOREIGN_CHECK);
        loop {
            tokio::select! {
                _ = foreign_check.tick() => {
                    refresh_foreign_tools(&ui, &client).await;
                    refresh_dns(&ui, &client).await;
                }
                Some(cmd) = commands.recv() => handle_command(&ui, &client, cmd, &mut last_active).await,
                event = events.recv() => match event {
                    Some(Event::Log { line }) => {
                        if !repeats.seen(&line) {
                            append_log(&ui, line);
                        }
                    }
                    Some(Event::ProfilesChanged | Event::ProfileStatus { .. }) => refresh_profiles(&ui, &client).await,
                    Some(Event::PackagesChanged) => refresh_packages(&ui, &client).await,
                    Some(Event::AppUpdateAvailable { version, url }) => update_found(&ui, &client, version, url),
                    Some(Event::LabProgress { done, total, result }) => {
                        crate::tray::set_testing(true);
                        if let Some(result) = result {
                            let _ = ui.upgrade_in_event_loop(move |ui| {
                                wizard::on_lab_progress(&ui, done, total, &result);
                                labui::progress(&ui, done, total, result);
                            });
                        }
                    }
                    Some(Event::LabFinished {
                        cancelled,
                        error,
                        dns_blocked,
                        dns_redirected,
                    }) => {
                        crate::tray::set_testing(false);
                        let _ = ui.upgrade_in_event_loop(move |ui| {
                            wizard::on_lab_finished(
                                &ui,
                                cancelled,
                                error.clone(),
                                &labui::dns_note(&dns_blocked, dns_redirected),
                            );
                            labui::finished(&ui, cancelled, error, &dns_blocked, dns_redirected);
                        });
                    }
                    None => break,
                },
            }
        }
    }
}

async fn handle_command(
    ui: &Weak<AppWindow>,
    client: &Client,
    cmd: Command,
    last_active: &mut Vec<String>,
) {
    let (request, is_editor) = match cmd {
        Command::Save(profile) => (Request::SaveProfile { profile }, true),
        Command::Delete(id) => (Request::DeleteProfile { id }, true),
        Command::Start(id) => {
            // Switched on by the user (window or tray): an app-proxy profile opens its app.
            crate::appproxy::open_when_running(&id);
            (Request::StartProfile { id }, false)
        }
        Command::CheckProfile(id) => (Request::CheckProfile { id }, false),
        Command::SetDetailedLog(on) => (Request::SetDetailedLog { on }, false),
        Command::InstallUpdate => {
            let result = client.request(Request::InstallAppUpdate).await;
            let _ = ui.upgrade_in_event_loop(move |ui| match result {
                Ok(_) => {
                    // The installer closes this window anyway; leave first and come back
                    // once the new version is in place.
                    #[cfg(windows)]
                    if let Err(e) = crate::selfupdate::relaunch_after_install() {
                        eprintln!("relaunch helper: {e}");
                    }
                    let _ = slint::quit_event_loop();
                }
                Err(e) => ui.set_app_update_text(trf!("Could not update: {}", e).into()),
            });
            return;
        }
        Command::CheckAppUpdate => {
            let text = match client.request(Request::CheckAppUpdate).await {
                Ok(Reply::AppUpdate {
                    latest: Some(latest),
                    url,
                    ..
                }) => {
                    update_found(ui, client, latest, url);
                    return;
                }
                Ok(Reply::AppUpdate { current, .. }) => {
                    Ok((trf!("You have the latest version ({}).", current), None))
                }
                Ok(_) => Ok((String::new(), None)),
                Err(e) => Err(trf!("Could not check for updates: {}", e)),
            };
            let _ = ui.upgrade_in_event_loop(move |ui| match text {
                Ok((text, url)) => crate::set_app_update(&ui, text, url),
                Err(e) => crate::set_app_update(&ui, e, None),
            });
            return;
        }
        Command::SetDns(provider) => {
            let result = client.request(Request::SetDns { provider }).await;
            let message = match result {
                Ok(_) => String::new(),
                Err(e) => e.to_string(),
            };
            let _ = ui.upgrade_in_event_loop(move |ui| {
                ui.set_dns_busy(false);
                ui.set_dns_error(message.into());
            });
            refresh_dns(ui, client).await;
            return;
        }
        Command::AddDefenderExclusion => {
            let result = client.request(Request::AddDefenderExclusion).await;
            let _ = ui.upgrade_in_event_loop(move |ui| match result {
                Ok(_) => {
                    ui.set_defender_state("done".into());
                    // The check mark stays long enough to be seen, then the whole hint fades
                    // away: its job is done. Errors stay until the next try.
                    let weak = ui.as_weak();
                    slint::Timer::single_shot(Duration::from_secs(5), move || {
                        if let Some(ui) = weak.upgrade() {
                            ui.set_defender_state("hiding".into());
                            let weak = ui.as_weak();
                            slint::Timer::single_shot(Duration::from_millis(450), move || {
                                if let Some(ui) = weak.upgrade() {
                                    ui.set_defender_excluded(true);
                                    ui.set_defender_state(SharedString::new());
                                }
                            });
                        }
                    });
                }
                Err(e) => {
                    ui.set_defender_status(e.to_string().into());
                    ui.set_defender_state("error".into());
                }
            });
            return;
        }
        Command::Stop(id) => (Request::StopProfile { id }, false),
        Command::ToggleAll => return toggle_all(ui, client, last_active).await,
        Command::CheckUpdates => {
            let result = client.request(Request::CheckUpdates).await;
            let _ = ui.upgrade_in_event_loop(move |ui| ui.set_checking_updates(false));
            if let Err(e) = result {
                append_log(ui, gui_error(format!("update check failed: {e}")));
            }
            return;
        }
        Command::InstallPackage(id) => (Request::InstallPackage { id }, false),
        Command::RemovePackage(id) => (Request::RemovePackage { id }, false),
        Command::LabStrategies(engine) | Command::LabRefresh(engine) => {
            let refresh = matches!(cmd, Command::LabRefresh(_));
            let request = if refresh {
                Request::RefreshLabStrategies { engine }
            } else {
                Request::LabStrategies { engine }
            };
            match client.request(request).await {
                Ok(Reply::LabStrategies { strategies }) => {
                    let _ = ui.upgrade_in_event_loop(move |ui| {
                        wizard::on_strategies(&ui, &strategies);
                        labui::set_strategies(&ui, strategies);
                    });
                }
                Err(e) => lab_status(ui, trf!("Could not load strategies: {}", e)),
                _ => {}
            }
            return;
        }
        Command::DetectIsp => {
            match client.request(Request::DetectIsp).await {
                Ok(Reply::Isp { info }) => {
                    let _ = ui.upgrade_in_event_loop(move |ui| {
                        labui::set_isp(&ui, &info);
                    });
                }
                Err(e) => lab_status(ui, trf!("ISP lookup failed: {}", e)),
                _ => {}
            }
            return;
        }
        Command::StartLab(request) => {
            let shown = request.clone();
            match client.request(Request::StartLab { request }).await {
                Ok(_) => {
                    crate::tray::set_testing(true);
                    let _ = ui.upgrade_in_event_loop(move |ui| labui::started(&ui, &shown));
                }
                Err(e) => {
                    let message = e.to_string();
                    let shown = message.clone();
                    let _ = ui.upgrade_in_event_loop(move |ui| wizard::on_lab_error(&ui, &shown));
                    lab_status(ui, message);
                }
            }
            return;
        }
        Command::SaveAndStart(profile) => {
            let id = profile.id.clone();
            let mut result = client
                .request(Request::SaveProfile { profile })
                .await
                .map(|_| ());
            if result.is_ok() {
                result = client
                    .request(Request::StartProfile { id })
                    .await
                    .map(|_| ());
            }
            let result = result.map_err(|e| e.to_string());
            let _ = ui.upgrade_in_event_loop(move |ui| wizard::on_profile_saved(&ui, result));
            refresh_profiles(ui, client).await;
            return;
        }
        Command::CancelLab => {
            let _ = client.request(Request::CancelLab).await;
            return;
        }
    };
    let result = client.request(request).await;
    if let Err(e) = &result
        && !is_editor
    {
        append_log(ui, gui_error(e.to_string()));
    }
    let _ = ui.upgrade_in_event_loop(move |ui| match result {
        Ok(_) if is_editor => ui.set_page(Page::Dashboard),
        Err(e) if is_editor => ui.set_editor_error(e.to_string().into()),
        _ => {}
    });
    if !is_editor {
        // Resync so a rejected toggle snaps back.
        refresh_profiles(ui, client).await;
    }
}

fn lab_status(ui: &Weak<AppWindow>, text: String) {
    let _ = ui.upgrade_in_event_loop(move |ui| ui.set_lab_status(text.into()));
}

async fn toggle_all(ui: &Weak<AppWindow>, client: &Client, last_active: &mut Vec<String>) {
    let Ok(Reply::Profiles { profiles }) = client.request(Request::ListProfiles).await else {
        return;
    };
    let active: Vec<String> = profiles
        .iter()
        .filter(|p| p.status.is_active())
        .map(|p| p.profile.id.clone())
        .collect();
    if !active.is_empty() {
        for id in &active {
            let _ = client
                .request(Request::StopProfile { id: id.clone() })
                .await;
        }
        *last_active = active;
    } else {
        let targets: Vec<String> = if last_active.is_empty() {
            profiles
                .iter()
                .filter(|p| p.profile.autostart)
                .map(|p| p.profile.id.clone())
                .collect()
        } else {
            last_active.clone()
        };
        for id in targets {
            let _ = client.request(Request::StartProfile { id }).await;
        }
    }
    refresh_profiles(ui, client).await;
}

/// A newer release exists: download it in the background where DPIMech can update itself,
/// otherwise say how to get it.
fn update_found(ui: &Weak<AppWindow>, client: &Client, version: String, url: String) {
    use std::sync::atomic::Ordering;

    let version = version.trim_start_matches('v').to_owned();
    if crate::selfupdate::ready_version_matches(&version) {
        let _ = ui.upgrade_in_event_loop(move |ui| {
            ui.set_app_update_text(
                trf!(
                    "DPIMech {} is downloaded. Restart DPIMech to update.",
                    version
                )
                .into(),
            );
        });
        return;
    }
    let Some(format) = crate::selfupdate::format() else {
        crate::notify::app_update(&version);
        let _ = ui.upgrade_in_event_loop(move |ui| {
            let text = format!(
                "{} {}",
                trf!("Version {} is available.", version),
                crate::selfupdate::manual_hint()
            );
            crate::set_app_update(&ui, text, Some(url));
        });
        return;
    };
    if PREPARING.swap(true, Ordering::SeqCst) {
        return;
    }
    let (ui, client) = (ui.clone(), client.clone());
    tokio::spawn(async move {
        let _ = ui.upgrade_in_event_loop({
            let version = version.clone();
            move |ui| {
                ui.set_app_update_text(trf!("Downloading DPIMech {}…", version).into());
            }
        });
        let result = client.request(Request::PrepareAppUpdate { format }).await;
        PREPARING.store(false, Ordering::SeqCst);
        let _ = ui.upgrade_in_event_loop(move |ui| match result {
            Ok(Reply::AppUpdateReady { version, path }) => {
                crate::selfupdate::ready(&ui, version, path);
            }
            // Could not download (offline, rate limit): the releases page still works.
            other => {
                if let Err(e) = other {
                    eprintln!("update download: {e}");
                }
                crate::notify::app_update(&version);
                crate::set_app_update(&ui, trf!("Version {} is available.", version), Some(url));
            }
        });
    });
}

async fn refresh_profiles(ui: &Weak<AppWindow>, client: &Client) {
    if let Ok(Reply::Profiles { profiles }) = client.request(Request::ListProfiles).await {
        // Even with daily files off, a failure keeps the log that explains it. The error line
        // itself arrives just after the status change, so wait for it a moment.
        for name in crate::notify::on_profiles(&profiles) {
            let ui = ui.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(1500)).await;
                if let Some(path) = crate::logfile::save_error_snapshot(&name) {
                    append_log(
                        &ui,
                        gui_line(LogLevel::Info, trf!("Saved the log to {}", path.display())),
                    );
                }
            });
        }
        let _ = ui.upgrade_in_event_loop(move |ui| crate::apply_profiles(&ui, profiles));
    }
}

async fn refresh_packages(ui: &Weak<AppWindow>, client: &Client) {
    if let Ok(Reply::Packages { packages }) = client.request(Request::ListPackages).await {
        let _ = ui.upgrade_in_event_loop(move |ui| apply_packages(&ui, &packages));
    }
}

fn apply_packages(ui: &AppWindow, packages: &[PackageInfo]) {
    wizard::on_packages(ui, packages);
    // WinDivert (in zapret's Windows build and GoodbyeDPI) is what antivirus programs flag;
    // on Linux and macOS there is no Windows Security to warn about. Also shown when the very
    // first install was blocked: that user needs the exclusion before anything is installed.
    ui.set_show_defender_note(
        cfg!(windows)
            && packages.iter().any(|p| {
                matches!(p.id, PackageId::Zapret | PackageId::GoodbyeDpi)
                    && (p.installed_version.is_some()
                        || matches!(&p.task, PackageTask::Failed { message } if message == BLOCKED_BY_ANTIVIRUS))
            }),
    );
    let items: Vec<PackageItem> = packages.iter().map(convert::package_item).collect();
    ui.set_updates_available(packages.iter().any(PackageInfo::update_available));
    ui.set_packages(ModelRc::new(VecModel::from(items)));
}

fn set_connected(ui: &Weak<AppWindow>, connected: bool, info: String) {
    let _ = ui.upgrade_in_event_loop(move |ui| {
        ui.set_service_connected(connected);
        ui.set_service_info(info.into());
        if connected {
            ui.set_service_starting(false);
            ui.set_service_error(SharedString::new());
        }
        if !connected {
            crate::apply_profiles(&ui, Vec::new());
            apply_packages(&ui, &[]);
            // Requests in flight when the connection dropped will never be answered.
            ui.set_checking_updates(false);
            let waiting = tr("Looking up…");
            if ui.get_wizard_isp_text() == waiting.as_str() {
                ui.set_wizard_isp_text(tr("This needs the background service.").into());
            }
            if ui.get_lab_isp_text() == waiting.as_str() {
                ui.set_lab_isp_text(tr("This needs the background service.").into());
            }
        }
    });
}

/// A line from the app itself (not the service) on the Logs page.
pub fn app_log(ui: &Weak<AppWindow>, text: String) {
    append_log(ui, gui_line(LogLevel::Info, text));
}

fn gui_error(text: String) -> LogLine {
    gui_line(LogLevel::Error, text)
}

fn gui_line(level: LogLevel, text: String) -> LogLine {
    LogLine {
        unix_ms: chrono::Utc::now().timestamp_millis() as u64,
        level,
        source: "app".into(),
        text,
    }
}

fn replace_logs(ui: &Weak<AppWindow>, lines: Vec<LogLine>) {
    crate::logfile::remember(&lines);
    let _ = ui.upgrade_in_event_loop(move |ui| {
        let items: Vec<LogItem> = lines
            .iter()
            .rev()
            .take(crate::logview::MAX_ROWS)
            .map(convert::log_item)
            .collect();
        crate::logview::replace(&ui, items);
    });
}

/// The DNS servers in use, for Settings and problem reports. Asked with the other periodic
/// checks: a network change (Wi-Fi to cable, a VPN) changes them.
async fn refresh_dns(ui: &Weak<AppWindow>, client: &Client) {
    let (text, chosen, network, encrypted) = match client.request(Request::DnsInUse).await {
        Ok(Reply::DnsInUse {
            connections,
            chosen,
            upstream,
            network,
            encrypted,
        }) => (
            convert::dns_text(&connections, upstream.as_deref()),
            chosen,
            network.unwrap_or_default(),
            encrypted,
        ),
        _ => (String::new(), None, String::new(), None),
    };
    let (encrypted_text, encrypted_warn) = encrypted
        .as_ref()
        .map_or((String::new(), false), convert::encrypted_text);
    // 0 is "the network's own"; the services follow in `catalog::dns_choices` order.
    let index = chosen
        .and_then(|name| {
            dpimech_core::catalog::dns_choices()
                .iter()
                .position(|n| *n == name)
        })
        .map_or(0, |i| i as i32 + 1);
    let _ = ui.upgrade_in_event_loop(move |ui| {
        if ui.get_dns_in_use() != text.as_str() {
            ui.set_dns_in_use(text.into());
        }
        if ui.get_network_label() != network.as_str() {
            ui.set_network_label(network.into());
        }
        if ui.get_dns_encrypted() != encrypted_text.as_str() {
            ui.set_dns_encrypted(encrypted_text.into());
        }
        ui.set_dns_encrypted_warn(encrypted_warn);
        // The dropdown follows the service, except while the user is about to apply a choice.
        if !ui.get_dns_busy() {
            ui.set_dns_chosen(index);
        }
    });
}

async fn refresh_foreign_tools(ui: &Weak<AppWindow>, client: &Client) {
    let tools = match client.request(Request::ForeignTools).await {
        Ok(Reply::ForeignTools { tools }) => tools,
        _ => Vec::new(),
    };
    // DPI tools clash with DPIMech's engines; the others only may get in the way.
    let names = |interferes: bool| {
        let mut names: Vec<&str> = Vec::new();
        for t in tools.iter().filter(|t| t.interferes == interferes) {
            if !names.contains(&t.name.as_str()) {
                names.push(&t.name);
            }
        }
        names.join(", ")
    };
    let (dpi, others) = (names(false), names(true));
    let _ = ui.upgrade_in_event_loop(move |ui| {
        ui.set_foreign_tools(dpi.into());
        ui.set_interfering_tools(others.into());
    });
}

/// The lines of the `RecentLogs` reply that may also come as events: logged after connecting.
#[derive(Default)]
struct LogRepeats {
    lines: Vec<LogLine>,
    newest_ms: u64,
}

impl LogRepeats {
    fn new(snapshot: &[LogLine], since_ms: u64) -> LogRepeats {
        LogRepeats {
            lines: snapshot
                .iter()
                .filter(|l| l.unix_ms >= since_ms)
                .cloned()
                .collect(),
            newest_ms: snapshot.iter().map(|l| l.unix_ms).max().unwrap_or(0),
        }
    }

    /// Whether this event repeats a line already shown. Once an event is newer than the reply,
    /// nothing later can be a repeat.
    fn seen(&mut self, line: &LogLine) -> bool {
        if line.unix_ms > self.newest_ms {
            self.lines.clear();
            return false;
        }
        match self.lines.iter().position(|l| l == line) {
            Some(i) => {
                self.lines.remove(i);
                true
            }
            None => false,
        }
    }
}

fn append_log(ui: &Weak<AppWindow>, line: LogLine) {
    crate::logfile::write(&line);
    let _ = ui.upgrade_in_event_loop(move |ui| {
        crate::logview::append(&ui, convert::log_item(&line));
    });
}

#[cfg(test)]
mod tests {
    use super::LogRepeats;
    use dpimech_core::model::{LogLevel, LogLine};

    fn line(ms: u64, text: &str) -> LogLine {
        LogLine {
            unix_ms: ms,
            level: LogLevel::Info,
            source: "p".into(),
            text: text.into(),
        }
    }

    #[test]
    fn lines_in_the_reply_are_not_shown_twice() {
        let snapshot = [line(100, "old"), line(2000, "a"), line(2000, "b")];
        let mut r = LogRepeats::new(&snapshot, 1500);
        assert!(r.seen(&line(2000, "a")));
        // The same text logged again at the same moment is a new line, shown once more.
        assert!(r.seen(&line(2000, "b")));
        assert!(!r.seen(&line(2000, "b")));
        assert!(!r.seen(&line(2001, "a")));
        // After a newer line nothing is held back.
        assert!(!r.seen(&line(2000, "a")));
        assert!(!LogRepeats::default().seen(&line(5, "x")));
    }
}
