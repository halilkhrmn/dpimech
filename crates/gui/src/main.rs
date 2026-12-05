#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[macro_use]
mod i18n;
mod appproxy;
mod apps;
mod autostart;
mod bridge;
#[cfg(target_os = "linux")]
mod bundled;
mod convert;
mod crash;
mod hotkey;
mod labui;
mod launcher;
mod logfile;
mod logview;
mod notify;
mod picker;
mod prefs;
mod report;
mod selfupdate;
mod shortcut;
mod shortcutui;
mod single;
mod state;
mod tray;
mod whatsnew;
mod wizard;

use crate::i18n::tr;
use dpimech_core::model::{EngineKind, Os, ProfileState, Routing, RoutingMode};
use dpimech_core::packages::PackageId;
use slint::{CloseRequestResponse, ComponentHandle, Model, ModelRc, SharedString, VecModel};
use tokio::sync::mpsc;

use crate::bridge::Command;
use crate::state::{DRAFT_APPS, PROFILES};

slint::include_modules!();

fn main() -> anyhow::Result<()> {
    crash::install();
    // Slint shows context menus (text fields' Cut / Copy / Paste, a card's ⋯ menu) as native
    // menus through `muda` on Windows and macOS. `muda` delivers every menu click to one handler,
    // the first one set, and the tray sets its own at start: Slint's clicks went to the tray and
    // were dropped (a user's report: no menu item worked, and they were not translated). Slint
    // drawing its menus itself, as on Linux, keeps them working and translated. Set before Slint
    // starts and before any other thread exists.
    #[cfg(any(windows, target_os = "macos"))]
    // SAFETY: the only thread so far; nothing reads the environment concurrently.
    unsafe {
        std::env::set_var("SLINT_NO_MUDA", "1");
    }
    // A profile shortcut: a small progress window, no tray, no single-instance lock.
    let args: Vec<String> = std::env::args().collect();
    #[cfg(target_os = "linux")]
    if bundled::x11_keyboard_missing() {
        i18n::set_language(&match prefs::load().language {
            lang if lang.is_empty() => i18n::system_language(),
            lang => lang,
        });
        bundled::report_x11_keyboard_missing();
        std::process::exit(1);
    }
    if let Some((profile, open)) = launcher::from_args(&args) {
        return launcher::run(profile, open);
    }
    let ui = AppWindow::new()?;
    let weak = ui.as_weak();
    if !single::acquire(move || {
        let _ = weak.upgrade_in_event_loop(|ui| bring_up(&ui));
    }) {
        return Ok(()); // the running instance shows its window instead
    }
    // 0.1.x ran as "dpimngr": keep the user's choices across the rename.
    prefs::migrate_legacy();
    autostart::migrate_legacy();
    notify::register_identity();
    // An update may bring a new logo that shortcut icons and Explorer's cache still lack.
    std::thread::spawn(shortcut::refresh_icons);
    #[cfg(debug_assertions)]
    if std::env::var_os("DPIMECH_DEBUG_PANIC").is_some() {
        panic!("test crash (DPIMECH_DEBUG_PANIC)");
    }
    #[cfg(debug_assertions)]
    if std::env::var_os("DPIMECH_DEBUG_TOAST").is_some() {
        notify::show_test();
    }
    let os = Os::current();
    let engines: Vec<EngineKind> = EngineKind::available_on(os).collect();

    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel::<Command>();
    ui.set_os_name(os.display_name().into());
    ui.set_app_version(dpimech_core::VERSION.into());
    ui.on_check_app_update({
        let weak = ui.as_weak();
        let tx = cmd_tx.clone();
        move || {
            weak.unwrap().set_app_update_text(tr("Checking…").into());
            let _ = tx.send(Command::CheckAppUpdate);
        }
    });
    ui.on_restart_and_update({
        let weak = ui.as_weak();
        let tx = cmd_tx.clone();
        move || selfupdate::restart_and_update(&weak.unwrap(), &tx)
    });
    ui.on_download_app_update(|| {
        let url = APP_UPDATE_URL.with_borrow(|u| u.clone());
        if let Some(url) = url {
            open_url(&url);
        }
    });
    ui.on_add_defender_exclusion({
        let weak = ui.as_weak();
        let tx = cmd_tx.clone();
        move || {
            weak.unwrap().set_defender_state("working".into());
            let _ = tx.send(Command::AddDefenderExclusion);
        }
    });
    let startup = autostart::get();
    if startup.enabled && !startup.minimized {
        // From before "start minimized" stopped being a choice: the settings page now says it starts in the tray.
        let _ = autostart::set(autostart::Autostart {
            enabled: true,
            minimized: true,
        });
    }
    ui.set_start_with_windows(startup.enabled);
    ui.on_set_autostart({
        let weak = ui.as_weak();
        move |enabled| {
            let ui = weak.unwrap();
            // Starting at sign-in always means starting in the tray: a window popping up at every
            // sign-in is what nobody wants, so it is no longer a separate switch.
            let wanted = autostart::Autostart {
                enabled,
                minimized: true,
            };
            if let Err(e) = autostart::set(wanted) {
                eprintln!("autostart: {e}");
            }
            // Re-read so the switch always shows what is really in the registry.
            ui.set_start_with_windows(autostart::get().enabled);
        }
    });
    ui.set_engine_names(string_model(engines.iter().map(|e| e.display_name())));
    ui.on_set_dns({
        let tx = cmd_tx.clone();
        let weak = ui.as_weak();
        move |index| {
            // Offline commands are dropped: the button must not wait for an answer that never comes.
            let ui = weak.unwrap();
            if !ui.get_service_connected() {
                ui.set_dns_busy(false);
                ui.set_dns_error(tr("The background service is not running.").into());
                return;
            }
            let provider = usize::try_from(index - 1)
                .ok()
                .and_then(|i| dpimech_core::catalog::dns_choices().get(i).cloned());
            let _ = tx.send(Command::SetDns(provider));
        }
    });
    ui.set_logs(ModelRc::new(VecModel::<LogItem>::default()));
    ui.set_draft_apps(DRAFT_APPS.with(|m| ModelRc::from(m.clone())));
    set_domain_packs(&ui);
    ui.on_editor_packs_width({
        let weak = ui.as_weak();
        move |w| {
            if convert::Chips::Editor.set_width(w) {
                set_domain_packs(&weak.unwrap());
            }
        }
    });
    ui.on_add_domain_pack({
        let weak = ui.as_weak();
        move |index| {
            let ui = weak.unwrap();
            let Some(pack) = usize::try_from(index)
                .ok()
                .and_then(|i| dpimech_core::catalog::domain_packs().get(i).cloned())
            else {
                return;
            };
            let mut draft = ui.get_draft();
            draft.domains = convert::add_domains(&draft.domains, &pack.domains).into();
            ui.set_draft(draft);
        }
    });

    bridge::spawn(ui.as_weak(), cmd_rx);

    let set_routing_names = {
        let engines = engines.clone();
        move |ui: &AppWindow, engine_index: i32| {
            let modes = convert::modes_for(&engines, engine_index);
            let index_of =
                |m: RoutingMode| modes.iter().position(|x| *x == m).map_or(-1, |i| i as i32);
            ui.set_per_app_index(index_of(RoutingMode::PerApp));
            ui.set_app_proxy_index(index_of(RoutingMode::AppProxy));
            ui.set_system_wide_index(index_of(RoutingMode::SystemWide));
            let names: Vec<String> = modes.iter().map(|m| tr(m.display_name())).collect();
            ui.set_routing_names(string_model(names.iter().map(String::as_str)));
        }
    };

    ui.on_new_profile({
        let weak = ui.as_weak();
        let set_routing_names = set_routing_names.clone();
        move || {
            let ui = weak.unwrap();
            ui.set_draft(convert::empty_draft());
            picker::load_draft(&[]);
            set_routing_names(&ui, 0);
            ui.set_editor_error(SharedString::new());
            ui.set_page(Page::Editor);
        }
    });

    ui.on_open_profile({
        let weak = ui.as_weak();
        let engines = engines.clone();
        let set_routing_names = set_routing_names.clone();
        move |id| {
            let ui = weak.unwrap();
            let Some(profile) =
                PROFILES.with_borrow(|p| p.iter().find(|s| s.profile.id == id.as_str()).cloned())
            else {
                return;
            };
            let (mut draft, apps) = convert::draft_from_profile(&profile.profile, &engines);
            draft.health = convert::health_text(&profile.status).into();
            set_routing_names(&ui, draft.engine_index);
            match &profile.profile.routing {
                Routing::AppProxy { app, .. } => picker::load_draft_app(app),
                _ => picker::load_draft(&apps),
            }
            ui.set_draft(draft);
            refresh_app_proxy_note(&ui);
            ui.set_editor_error(SharedString::new());
            ui.set_page(Page::Editor);
        }
    });

    ui.on_engine_changed({
        let weak = ui.as_weak();
        let set_routing_names = set_routing_names.clone();
        move |index| set_routing_names(&weak.unwrap(), index)
    });

    ui.on_save_profile({
        let weak = ui.as_weak();
        let engines = engines.clone();
        let tx = cmd_tx.clone();
        move |draft| match convert::profile_from_draft(
            &draft,
            &engines,
            picker::draft_keys(),
            picker::draft_app(),
        ) {
            Ok(profile) => {
                let _ = tx.send(Command::Save(profile));
            }
            Err(message) => weak.unwrap().set_editor_error(message.into()),
        }
    });

    ui.on_delete_profile({
        let tx = cmd_tx.clone();
        let weak = ui.as_weak();
        move |id| {
            let id = id.to_string();
            let _ = tx.send(Command::Delete(id.clone()));
            // A shortcut to a deleted profile would only show an error.
            shortcutui::remove_for_profile(weak.clone(), id);
        }
    });

    ui.on_toggle_profile({
        let tx = cmd_tx.clone();
        move |id, on| {
            let id = id.to_string();
            let _ = tx.send(if on {
                Command::Start(id)
            } else {
                Command::Stop(id)
            });
        }
    });

    ui.on_check_profile({
        let tx = cmd_tx.clone();
        move |id| {
            let _ = tx.send(Command::CheckProfile(id.into()));
        }
    });

    ui.on_open_picker({
        let weak = ui.as_weak();
        move || {
            let ui = weak.unwrap();
            picker::set_single(ui.get_draft().routing_index == ui.get_app_proxy_index());
            picker::open(&ui)
        }
    });
    ui.on_picker_search({
        let weak = ui.as_weak();
        move |q| picker::search(&weak.unwrap(), &q)
    });
    ui.on_picker_pick({
        let weak = ui.as_weak();
        move |app| {
            let ui = weak.unwrap();
            picker::pick(&ui, app);
            refresh_app_proxy_note(&ui);
        }
    });
    ui.on_picker_add_manual({
        let weak = ui.as_weak();
        move |text| {
            let ui = weak.unwrap();
            picker::add_manual(&ui, &text);
            refresh_app_proxy_note(&ui);
        }
    });
    ui.on_picker_browse({
        let weak = ui.as_weak();
        move || {
            let ui = weak.unwrap();
            picker::browse(&ui);
            refresh_app_proxy_note(&ui);
        }
    });
    ui.on_remove_app(picker::remove);

    ui.on_clear_logs({
        let weak = ui.as_weak();
        move || logview::clear(&weak.unwrap())
    });
    ui.on_filter_logs({
        let weak = ui.as_weak();
        move |text| logview::set_filter(&weak.unwrap(), &text)
    });

    ui.on_check_updates({
        let weak = ui.as_weak();
        let tx = cmd_tx.clone();
        move || {
            let ui = weak.unwrap();
            // Offline the request would be dropped and the button would stay on "Checking…".
            if ui.get_service_connected() {
                ui.set_checking_updates(true);
                let _ = tx.send(Command::CheckUpdates);
            }
        }
    });
    ui.on_install_package({
        let tx = cmd_tx.clone();
        move |slug| {
            if let Some(id) = PackageId::from_slug(&slug) {
                let _ = tx.send(Command::InstallPackage(id));
            }
        }
    });
    ui.on_remove_package({
        let tx = cmd_tx.clone();
        move |slug| {
            if let Some(id) = PackageId::from_slug(&slug) {
                let _ = tx.send(Command::RemovePackage(id));
            }
        }
    });

    // Easy mode + first-run wizard
    let prefs = std::rc::Rc::new(std::cell::RefCell::new(prefs::load()));
    ui.set_easy_mode(prefs.borrow().easy_mode);

    // Language: the system's unless chosen in Settings; switching applies at once.
    i18n::apply(&prefs.borrow().language);
    refresh_pack_lists(&ui); // pack names can be translated
    refresh_dns_choices(&ui);
    let language_names = || -> Vec<String> {
        i18n::choices()
            .iter()
            .map(|(code, name)| {
                if code.is_empty() {
                    tr(name)
                } else {
                    (*name).to_owned()
                }
            })
            .collect()
    };
    ui.set_language_names(string_model(language_names().iter().map(String::as_str)));
    ui.set_language_index(
        i18n::choices()
            .iter()
            .position(|(code, _)| *code == prefs.borrow().language)
            .unwrap_or(0) as i32,
    );
    ui.on_set_language({
        let weak = ui.as_weak();
        let prefs = prefs.clone();
        move |index| {
            let ui = weak.unwrap();
            let Some((code, _)) = i18n::choices().get(index as usize).copied() else {
                return;
            };
            {
                let mut p = prefs.borrow_mut();
                p.language = code.to_owned();
                prefs::save(&p);
            }
            i18n::apply(code);
            ui.set_language_index(index);
            ui.set_language_names(string_model(language_names().iter().map(String::as_str)));
            // Text built in Rust is refreshed from the current state.
            let profiles = PROFILES.with_borrow(|p| p.clone());
            apply_profiles(&ui, profiles);
            refresh_pack_lists(&ui);
            refresh_dns_choices(&ui);
        }
    });
    let show_log_settings = {
        let weak = ui.as_weak();
        move |p: &prefs::Prefs| {
            let ui = weak.unwrap();
            let dir = p.log_dir.clone().or_else(logfile::default_dir);
            ui.set_log_to_file(p.log_to_file);
            ui.set_log_dir(
                dir.map(|d| d.display().to_string())
                    .unwrap_or_default()
                    .into(),
            );
            ui.set_detailed_log(p.detailed_log);
            logfile::configure(p.log_dir(), p.log_folder());
            bridge::set_detailed_log(p.detailed_log);
        }
    };
    show_log_settings(&prefs.borrow());
    ui.on_set_detailed_log({
        let prefs = prefs.clone();
        let show = show_log_settings.clone();
        let tx = cmd_tx.clone();
        move |on| {
            let mut p = prefs.borrow_mut();
            p.detailed_log = on;
            prefs::save(&p);
            show(&p);
            let _ = tx.send(Command::SetDetailedLog(on));
        }
    });
    ui.on_set_log_to_file({
        let prefs = prefs.clone();
        let show = show_log_settings.clone();
        move |on| {
            let mut p = prefs.borrow_mut();
            p.log_to_file = on;
            prefs::save(&p);
            show(&p);
        }
    });
    ui.on_choose_log_dir({
        let prefs = prefs.clone();
        let show = show_log_settings.clone();
        move || {
            let start = prefs.borrow().log_dir().or_else(logfile::default_dir);
            let mut dialog = rfd::FileDialog::new().set_title(tr("Folder for DPIMech log files"));
            if let Some(start) = start {
                dialog = dialog.set_directory(start);
            }
            if let Some(dir) = dialog.pick_folder() {
                let mut p = prefs.borrow_mut();
                p.log_dir = Some(dir);
                p.log_to_file = true;
                prefs::save(&p);
                show(&p);
            }
        }
    });
    ui.on_open_link(|url| {
        open_url(&url);
    });

    // Problem report: collected when the dialog opens, re-saved with the user's note when sent.
    let report_state: std::rc::Rc<std::cell::RefCell<report::Open>> = Default::default();
    ui.set_report_email(dpimech_core::catalog::SUPPORT_EMAIL.into());
    ui.on_open_report({
        let weak = ui.as_weak();
        let state = report_state.clone();
        move || {
            let ui = weak.unwrap();
            let r = report::Report::collect(&ui);
            ui.set_report_crash(r.crash);
            let saved = r.save("");
            ui.set_report_text(r.text("").into());
            ui.set_report_saved(
                saved
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default()
                    .into(),
            );
            ui.set_report_note(SharedString::new());
            ui.set_report_open(true);
            let _ = ui.show();
            *state.borrow_mut() = Some((r, saved));
        }
    });
    let send_report = {
        let weak = ui.as_weak();
        let state = report_state.clone();
        move |mailto: bool| {
            let ui = weak.unwrap();
            let note = ui.get_report_note().to_string();
            let state = state.borrow();
            let Some((r, saved)) = state.as_ref() else {
                return;
            };
            // The saved file should carry the note too.
            if let Some(path) = saved {
                let _ = std::fs::write(path, r.text(&note));
            }
            let opened = if mailto {
                open_url(&r.mailto_url(&note, saved.as_ref()))
            } else {
                // A browser or Windows may refuse a very long link: then one with fewer log lines.
                open_url(&r.github_url(&note, saved.as_ref(), report::MAX_ISSUE_URL))
                    || open_url(&r.github_url(&note, saved.as_ref(), report::SHORT_ISSUE_URL))
            };
            if !opened {
                let text = match saved {
                    Some(path) => trf!(
                        "The link could not be opened. The report is saved as {}: send it by e-mail to {} or attach it to an issue on GitHub ({}).",
                        path.display(),
                        dpimech_core::catalog::SUPPORT_EMAIL,
                        report::issues_url()
                    ),
                    None => trf!(
                        "The link could not be opened. Please send the report by e-mail to {} or open an issue on GitHub ({}).",
                        dpimech_core::catalog::SUPPORT_EMAIL,
                        report::issues_url()
                    ),
                };
                rfd::MessageDialog::new()
                    .set_title("DPIMech")
                    .set_description(text)
                    .set_level(rfd::MessageLevel::Warning)
                    .show();
            }
        }
    };
    ui.on_report_github({
        let send = send_report.clone();
        move || send(false)
    });
    ui.on_report_email_send(move || send_report(true));
    ui.on_report_closed(report::clear_crash);
    ui.on_report_folder({
        let state = report_state.clone();
        move || {
            if let Some((_, Some(path))) = state.borrow().as_ref()
                && let Some(dir) = path.parent()
            {
                open_url(&dir.display().to_string());
            }
        }
    });
    ui.on_open_log_dir({
        let prefs = prefs.clone();
        move || {
            if let Some(dir) = prefs.borrow().log_dir().or_else(logfile::default_dir) {
                let _ = std::fs::create_dir_all(&dir);
                open_url(&dir.display().to_string());
            }
        }
    });
    shortcutui::init(&ui);
    ui.on_open_shortcut({
        let weak = ui.as_weak();
        move |id| shortcutui::open(&weak.unwrap(), &id)
    });
    ui.on_shortcut_app_changed({
        let weak = ui.as_weak();
        move |index| shortcutui::app_changed(&weak.unwrap(), index)
    });
    ui.on_shortcut_create({
        let weak = ui.as_weak();
        move || shortcutui::create(&weak.unwrap())
    });
    ui.on_remove_all_shortcuts({
        let weak = ui.as_weak();
        move || shortcutui::remove_all(&weak.unwrap())
    });
    wizard::init(&ui, cmd_tx.clone());
    ui.on_open_wizard({
        let weak = ui.as_weak();
        move || wizard::open(&weak.unwrap(), false)
    });
    ui.on_wizard_choose_easy({
        let weak = ui.as_weak();
        let prefs = prefs.clone();
        move || {
            let ui = weak.unwrap();
            {
                let mut p = prefs.borrow_mut();
                p.easy_mode = true;
                p.onboarded = true;
                prefs::save(&p);
            }
            ui.set_easy_mode(true);
            ui.set_wizard_step(1);
        }
    });
    ui.on_wizard_choose_advanced({
        let weak = ui.as_weak();
        let prefs = prefs.clone();
        move || {
            let ui = weak.unwrap();
            {
                let mut p = prefs.borrow_mut();
                p.easy_mode = false;
                p.onboarded = true;
                prefs::save(&p);
            }
            ui.set_easy_mode(false);
            wizard::close(&ui);
        }
    });
    ui.on_set_easy_mode({
        let weak = ui.as_weak();
        let prefs = prefs.clone();
        move |on| {
            let ui = weak.unwrap();
            {
                let mut p = prefs.borrow_mut();
                p.easy_mode = on;
                p.onboarded = true;
                prefs::save(&p);
            }
            ui.set_easy_mode(on);
            if on && matches!(ui.get_page(), Page::Lab | Page::Engines | Page::Logs) {
                ui.set_page(Page::Dashboard);
            }
        }
    });
    ui.on_wizard_toggle_pack({
        let weak = ui.as_weak();
        move |i| wizard::toggle_pack(&weak.unwrap(), i)
    });
    ui.on_wizard_packs_width({
        let weak = ui.as_weak();
        move |w| {
            if convert::Chips::Wizard.set_width(w) {
                wizard::refresh_packs(&weak.unwrap());
            }
        }
    });
    ui.on_wizard_set_where({
        let weak = ui.as_weak();
        move |i| wizard::set_where(&weak.unwrap(), i)
    });
    ui.on_wizard_detect_isp({
        let weak = ui.as_weak();
        let tx = cmd_tx.clone();
        move || {
            let ui = weak.unwrap();
            if !ui.get_service_connected() {
                ui.set_wizard_isp_text(tr("This needs the background service.").into());
                return;
            }
            ui.set_wizard_isp_text(tr("Looking up…").into());
            let _ = tx.send(Command::DetectIsp);
        }
    });
    ui.on_install_service({
        let weak = ui.as_weak();
        move || {
            let ui = weak.unwrap();
            let show = |ui: &AppWindow, text: String| {
                ui.set_wizard_message(text.clone().into());
                ui.set_service_info(text.into());
            };
            let finished = {
                let weak = ui.as_weak();
                move |result: Result<(), String>| {
                    let _ = weak.upgrade_in_event_loop(move |ui| {
                        let failed = result.is_err();
                        let text = match result {
                            Ok(()) => tr("The service is installed. Connecting…"),
                            Err(e) => trf!("Installing the service failed: {}", e),
                        };
                        // The banner's button: a successful start is cleared once connected,
                        // a failure says why.
                        if failed && !ui.get_service_connected() {
                            ui.set_service_starting(false);
                            ui.set_service_error(text.clone().into());
                        }
                        ui.set_wizard_message(text.clone().into());
                        ui.set_service_info(text.into());
                    });
                }
            };
            match prefs::install_service_elevated(finished) {
                Ok(()) => show(&ui, tr("Installing… confirm the prompt. DPIMech connects by itself when the service is ready.")),
                Err(e) => {
                    let text = trf!("Could not start the installer: {}", e);
                    ui.set_service_starting(false);
                    ui.set_service_error(text.clone().into());
                    show(&ui, text)
                }
            }
        }
    });
    ui.on_wizard_next({
        let weak = ui.as_weak();
        move || wizard::next(&weak.unwrap())
    });
    ui.on_wizard_back({
        let weak = ui.as_weak();
        move || wizard::back(&weak.unwrap())
    });
    ui.on_wizard_retry({
        let weak = ui.as_weak();
        move || wizard::retry(&weak.unwrap())
    });
    ui.on_wizard_finish({
        let weak = ui.as_weak();
        move || {
            let ui = weak.unwrap();
            wizard::close(&ui);
            ui.set_page(Page::Dashboard);
        }
    });
    ui.on_wizard_close({
        let weak = ui.as_weak();
        move || wizard::close(&weak.unwrap())
    });
    if !prefs.borrow().onboarded {
        wizard::open(&ui, true);
    } else if let Some(notes) = whatsnew::pending(&prefs.borrow().last_version) {
        ui.set_whats_new_version(dpimech_core::VERSION.into());
        ui.set_whats_new_notes(notes.into());
        ui.set_whats_new_open(true);
    }
    if prefs.borrow().last_version != dpimech_core::VERSION {
        let mut p = prefs.borrow_mut();
        p.last_version = dpimech_core::VERSION.to_owned();
        prefs::save(&p);
    }

    labui::init(&ui);
    if let Some(engine) = labui::engine_at(0) {
        let _ = cmd_tx.send(Command::LabStrategies(engine));
    }
    ui.on_lab_engine_changed({
        let tx = cmd_tx.clone();
        move |index| {
            if let Some(engine) = labui::engine_at(index) {
                let _ = tx.send(Command::LabStrategies(engine));
            }
        }
    });
    ui.on_lab_toggle_pack({
        let weak = ui.as_weak();
        move |i| labui::toggle_pack(&weak.unwrap(), i)
    });
    ui.on_lab_packs_width({
        let weak = ui.as_weak();
        move |w| {
            if convert::Chips::Lab.set_width(w) {
                labui::refresh_packs(&weak.unwrap());
            }
        }
    });
    ui.on_lab_refresh({
        let weak = ui.as_weak();
        let tx = cmd_tx.clone();
        move || {
            let ui = weak.unwrap();
            if let Some(engine) = labui::engine_at(ui.get_lab_engine_index()) {
                ui.set_lab_status(tr("Downloading online lists…").into());
                let _ = tx.send(Command::LabRefresh(engine));
            }
        }
    });
    ui.on_lab_detect_isp({
        let weak = ui.as_weak();
        let tx = cmd_tx.clone();
        move || {
            let ui = weak.unwrap();
            if !ui.get_service_connected() {
                ui.set_lab_isp_text(tr("This needs the background service.").into());
                return;
            }
            ui.set_lab_isp_text(tr("Looking up…").into());
            let _ = tx.send(Command::DetectIsp);
            // Reload so presets for the detected ISP get their star.
            if let Some(engine) = labui::engine_at(ui.get_lab_engine_index()) {
                let _ = tx.send(Command::LabStrategies(engine));
            }
        }
    });
    ui.on_lab_start({
        let weak = ui.as_weak();
        let tx = cmd_tx.clone();
        move || {
            let ui = weak.unwrap();
            match labui::request(&ui) {
                Ok(request) => {
                    let _ = tx.send(Command::StartLab(request));
                }
                Err(message) => ui.set_lab_status(message.into()),
            }
        }
    });
    ui.on_lab_cancel({
        let tx = cmd_tx.clone();
        move || {
            let _ = tx.send(Command::CancelLab);
        }
    });
    ui.on_lab_use({
        let weak = ui.as_weak();
        let engines = engines.clone();
        let set_routing_names = set_routing_names.clone();
        move |index| {
            let ui = weak.unwrap();
            let Some((engine, name, args, domains)) = labui::result_at(index) else {
                return;
            };
            let Some(engine_index) = engines.iter().position(|e| *e == engine) else {
                return;
            };
            let engine_index = engine_index as i32;
            set_routing_names(&ui, engine_index);
            // Proxy engines default to per-app routing; WinDivert engines are system-wide.
            let routing_index = if engine == EngineKind::ByeDpi {
                ui.get_per_app_index()
            } else {
                ui.get_system_wide_index()
            }
            .max(0);
            let mut draft = convert::empty_draft();
            draft.name = format!("{} ({name})", engine.display_name()).into();
            draft.engine_index = engine_index;
            draft.routing_index = routing_index;
            draft.args = args.into();
            draft.check_sites = convert::check_sites_for(&domains).join(", ").into();
            if engine != EngineKind::ByeDpi {
                draft.domains = domains.join("\n").into();
            }
            picker::load_draft(&[]);
            ui.set_draft(draft);
            ui.set_editor_error(SharedString::new());
            ui.set_page(Page::Editor);
        }
    });

    // Closing the window keeps the app in the tray; quitting happens from the tray menu.
    // Without a tray the window could not be brought back, so closing quits.
    ui.window().on_close_requested(|| {
        if tray::available() {
            let mut p = prefs::load();
            if !p.tray_hint_shown {
                p.tray_hint_shown = true;
                prefs::save(&p);
                notify::still_in_tray();
            }
            CloseRequestResponse::HideWindow
        } else {
            let _ = slint::quit_event_loop();
            CloseRequestResponse::HideWindow
        }
    });
    // macOS only accepts a status-bar item once the application's event loop runs.
    #[cfg(target_os = "macos")]
    {
        let (weak, tx) = (ui.as_weak(), cmd_tx.clone());
        slint::Timer::single_shot(std::time::Duration::ZERO, move || {
            if let Err(e) = tray::create(weak, tx) {
                eprintln!("tray unavailable: {e:#}");
            }
        });
    }
    #[cfg(not(target_os = "macos"))]
    tray::create(ui.as_weak(), cmd_tx.clone())?;
    let _hotkey = hotkey::register(cmd_tx.clone());
    let _repaint = repaint_after_restore(ui.as_weak());

    // Warm the app list so icons are ready when the editor opens.
    picker::refresh(ui.as_weak());

    // Development aid for screenshots: dark colours on a system without a dark setting.
    #[cfg(debug_assertions)]
    if std::env::var_os("DPIMECH_DEBUG_DARK").is_some() {
        ui.set_debug_dark(true);
    }
    // Development aid for screenshots: DPIMECH_DEBUG_PAGE=engines|logs|settings|editor|picker|shortcut.
    #[cfg(debug_assertions)]
    match std::env::var("DPIMECH_DEBUG_PAGE").as_deref() {
        Ok("engines") => ui.set_page(Page::Engines),
        Ok("logs") => ui.set_page(Page::Logs),
        Ok("settings") => ui.set_page(Page::Settings),
        Ok("shortcut") => {
            let weak = ui.as_weak();
            slint::Timer::single_shot(std::time::Duration::from_millis(1500), move || {
                let id = std::env::var("DPIMECH_DEBUG_PROFILE").unwrap_or_default();
                shortcutui::open(&weak.unwrap(), &id);
            });
        }
        Ok(p @ ("editor" | "picker")) => {
            let open_picker = p == "picker";
            let weak = ui.as_weak();
            slint::Timer::single_shot(std::time::Duration::from_millis(1500), move || {
                let ui = weak.unwrap();
                let wanted = std::env::var("DPIMECH_DEBUG_PROFILE").ok();
                let first = PROFILES.with_borrow(|p| {
                    p.iter()
                        .find(|s| wanted.as_deref().is_none_or(|w| s.profile.id == w))
                        .map(|s| s.profile.id.clone())
                });
                match first {
                    Some(id) => ui.invoke_open_profile(id.into()),
                    None => ui.invoke_new_profile(),
                }
                if open_picker {
                    picker::open(&ui);
                }
            });
        }
        _ => {}
    }

    // Launched at sign-in with --minimized: stay in the tray until the user opens the window.
    if !std::env::args().any(|a| a == autostart::MINIMIZED_FLAG) {
        ui.show()?;
    } else {
        show_without_tray(ui.as_weak(), 0);
    }
    // The previous run ended in a crash: offer to report it, with what was recorded.
    if let Some(text) = crash::take_last() {
        offer_crash_report(&ui, text);
    }
    slint::run_event_loop_until_quit()?;
    Ok(())
}

/// Draws the whole window again when it comes back from minimised or hidden.
///
/// A user's report (Windows 10): after restoring, parts of the window kept old content until it was
/// resized, the window was sometimes see-through, and switches "changed on hover" (the old picture
/// of a switch was only replaced where the mouse made Slint draw). Slint's software renderer draws
/// only what changed; while minimised it still draws into a window Windows does not show, and
/// after the restore it has nothing left to draw, so Windows shows a stale or empty window. A
/// window shown again is drawn in full once more, also a little later, after the restore
/// animation.
fn repaint_after_restore(weak: slint::Weak<AppWindow>) -> slint::Timer {
    let away = std::cell::Cell::new(false);
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(250),
        move || {
            let Some(ui) = weak.upgrade() else { return };
            let window = ui.window();
            let now_away = window.is_minimized() || !window.is_visible();
            if away.replace(now_away) && !now_away {
                ui.set_repaint(!ui.get_repaint());
                let weak = ui.as_weak();
                slint::Timer::single_shot(std::time::Duration::from_millis(400), move || {
                    if let Some(ui) = weak.upgrade() {
                        ui.set_repaint(!ui.get_repaint());
                    }
                });
            }
        },
    );
    timer
}

/// The DNS choices: "your network's own" (translated, so set once the language is known and again
/// when it changes), then `catalog::dns_choices` (encrypted ones first, "(encrypted)" translated).
fn refresh_dns_choices(ui: &AppWindow) {
    let names: Vec<String> = std::iter::once(tr("Your network's own (no change)"))
        .chain(dpimech_core::catalog::dns_choices().into_iter().map(|id| {
            match dpimech_core::catalog::encrypted_dns(&id) {
                Some(e) => trf!("{} (encrypted)", e.name),
                None => id,
            }
        }))
        .collect();
    ui.set_dns_choices(string_model(names.iter().map(String::as_str)));
}

/// Started in the tray: the window opens only when there turns out to be no tray to open it from.
/// The Linux tray comes up on its own thread, and right after sign-in, while the desktop is still
/// starting, that can take longer than the 3 s this used to wait (#27: the window then opened at
/// every sign-in). A tray that is neither up nor failed after 30 s is taken as never coming.
fn show_without_tray(weak: slint::Weak<AppWindow>, waited: u32) {
    const STEP: std::time::Duration = std::time::Duration::from_millis(500);
    slint::Timer::single_shot(STEP, move || match tray::ready() {
        Some(true) => {}
        None if waited < 60 => show_without_tray(weak, waited + 1),
        _ => {
            if let Some(ui) = weak.upgrade() {
                bring_up(&ui);
            }
        }
    });
}

/// Brings the window up from the tray or a second launch, also when it is open but minimised or
/// behind other windows: `show()` does nothing for a window Slint already counts as shown.
///
/// On Wayland the window is always opened anew (#27). Slint creates the system window when its
/// event loop starts, also for a window started in the tray; on Wayland that window never draws
/// its first frame once shown (the compositor only asks a mapped window for frames), so it never
/// appears while Slint counts it as shown, and every later "Show DPIMech" did nothing. Hiding
/// destroys the window on Wayland and the next `show()` creates a working one. Wayland also lets an
/// app neither restore nor raise its window, which a new window does.
pub fn bring_up(ui: &AppWindow) {
    let window = ui.window();
    if is_wayland(window) {
        if !window.is_visible() {
            let _ = ui.show(); // so hide() below has a shown window to destroy
        }
        let _ = window.hide();
    } else if window.is_minimized() {
        window.set_minimized(false);
    }
    let _ = ui.show();
}

#[cfg(target_os = "linux")]
fn is_wayland(window: &slint::Window) -> bool {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    window
        .window_handle()
        .window_handle()
        .is_ok_and(|handle| matches!(handle.as_raw(), RawWindowHandle::Wayland(_)))
}

#[cfg(not(target_os = "linux"))]
fn is_wayland(_: &slint::Window) -> bool {
    false
}

thread_local! {
    static APP_UPDATE_URL: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

pub fn set_app_update(ui: &AppWindow, text: String, url: Option<String>) {
    ui.set_app_update_available(url.is_some());
    ui.set_app_update_text(text.into());
    APP_UPDATE_URL.set(url);
}

/// Updates the profile cards. Rows change in place while the same profiles are listed, so a card
/// keeps its open menu when a status update arrives; a new model only when profiles come or go.
pub fn apply_profiles(ui: &AppWindow, profiles: Vec<ProfileState>) {
    let items: Vec<ProfileItem> = profiles.iter().map(convert::profile_item).collect();
    let current = ui.get_profiles();
    let same_list = current.row_count() == items.len()
        && items
            .iter()
            .enumerate()
            .all(|(i, item)| current.row_data(i).is_some_and(|row| row.id == item.id));
    match current.as_any().downcast_ref::<VecModel<ProfileItem>>() {
        Some(model) if same_list => {
            for (i, item) in items.into_iter().enumerate() {
                if model.row_data(i).as_ref() != Some(&item) {
                    model.set_row_data(i, item);
                }
            }
        }
        _ => ui.set_profiles(ModelRc::new(VecModel::from(items))),
    }
    ui.set_dns_problem(convert::dns_problem(&profiles).into());
    tray::update_profiles(&profiles);
    appproxy::on_profiles(&profiles);
    PROFILES.set(profiles);
}

/// Warns in the editor when the app-proxy app does not look like Chromium or Electron, which
/// are the apps that understand the proxy switch.
fn refresh_app_proxy_note(ui: &AppWindow) {
    let doubtful = picker::draft_app()
        .and_then(|app| appproxy::looks_chromium(&app))
        .is_some_and(|chromium| !chromium);
    ui.set_app_proxy_doubtful(doubtful);
}

fn set_domain_packs(ui: &AppWindow) {
    ui.set_domain_packs(convert::pack_rows(convert::Chips::Editor, &[]));
}

/// The service sent its domain packs (possibly newer than the built-in ones).
pub fn apply_domain_packs(ui: &AppWindow, packs: Vec<dpimech_core::catalog::DomainPack>) {
    if dpimech_core::catalog::set_domain_packs(packs) {
        refresh_pack_lists(ui);
    }
}

fn refresh_pack_lists(ui: &AppWindow) {
    set_domain_packs(ui);
    labui::refresh_packs(ui);
    wizard::refresh_packs(ui);
}

fn string_model<'a>(items: impl Iterator<Item = &'a str>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(
        items.map(SharedString::from).collect::<Vec<_>>(),
    ))
}

/// Opens "Report a problem" for a crash of the app or the service, with its record in the report.
pub fn offer_crash_report(ui: &AppWindow, text: String) {
    report::add_crash(text);
    ui.invoke_open_report();
    bring_up(ui);
}

/// Opens a link in the user's browser (or mail program), or a folder; false when that failed.
///
/// Windows: the shell's "open", not `explorer.exe <url>`: Explorer does not take a long link
/// (a problem report's GitHub or mail link) and opens the Documents folder instead (a user's
/// report: both report buttons opened Documents).
fn open_url(url: &str) -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        let (verb, target) = (wide("open"), wide(url));
        // SAFETY: both strings are NUL-terminated and outlive the call.
        let code = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        } as isize;
        // ShellExecute reports success as a value above 32.
        if code <= 32 {
            eprintln!("could not open {url}: shell error {code}");
        }
        code > 32
    }
    #[cfg(not(windows))]
    {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        // Not waited for: xdg-open can stay until the browser it started closes.
        match std::process::Command::new(opener).arg(url).spawn() {
            Ok(_) => true,
            Err(e) => {
                eprintln!("could not open {url}: {e}");
                false
            }
        }
    }
}
