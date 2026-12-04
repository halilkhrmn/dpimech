//! Strategy Lab page state (UI thread only).

use crate::i18n::tr;
use std::cell::RefCell;

use dpimech_core::catalog::{STANDARD_SET, country_preset, domain_packs};
use dpimech_core::lab::{IspInfo, LabRequest, LabResult, LabStrategy};
use dpimech_core::model::{EngineKind, Os};
use slint::{ModelRc, SharedString, VecModel};

use crate::convert::{Chips, country, pack_rows, parse_domains};
use crate::{AppWindow, LabRow};

#[derive(Default)]
struct State {
    engines: Vec<EngineKind>,
    /// Ids of the chosen domain packs: the list itself can change when the service sends a
    /// newer one.
    selected_packs: Vec<String>,
    strategies: Vec<LabStrategy>,
    results: Vec<LabResult>,
    /// Domains of the running/last test, reused when a result becomes a profile.
    domains: Vec<String>,
    engine: Option<EngineKind>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// Engines that have strategies to test on this OS.
pub fn lab_engines() -> Vec<EngineKind> {
    EngineKind::available_on(Os::current())
        .filter(|e| !dpimech_core::catalog::builtin_strategies(*e).is_empty())
        .collect()
}

pub fn init(ui: &AppWindow) {
    let engines = lab_engines();
    ui.set_lab_engines(ModelRc::new(VecModel::from(
        engines
            .iter()
            .map(|e| SharedString::from(e.display_name()))
            .collect::<Vec<_>>(),
    )));
    STATE.with_borrow_mut(|s| {
        s.engines = engines;
        // What is blocked in the user's country (else Discord, what most people come for).
        s.selected_packs = country_preset(&domain_packs(), country());
    });
    refresh_packs(ui);
    ui.set_lab_isp_text(tr("ISP not detected").into());
    ui.set_lab_status(tr("Pick sites and press Start.").into());
}

pub fn engine_at(index: i32) -> Option<EngineKind> {
    STATE.with_borrow(|s| {
        usize::try_from(index)
            .ok()
            .and_then(|i| s.engines.get(i).copied())
    })
}

pub fn toggle_pack(ui: &AppWindow, index: i32) {
    let Some(id) = usize::try_from(index)
        .ok()
        .and_then(|i| domain_packs().get(i).map(|p| p.id.clone()))
    else {
        return;
    };
    STATE.with_borrow_mut(|s| {
        if let Some(at) = s.selected_packs.iter().position(|x| *x == id) {
            s.selected_packs.remove(at);
        } else {
            s.selected_packs.push(id);
        }
    });
    refresh_packs(ui);
}

pub fn refresh_packs(ui: &AppWindow) {
    let rows = STATE.with_borrow(|s| pack_rows(Chips::Lab, &s.selected_packs));
    ui.set_lab_packs(rows);
}

pub fn set_strategies(ui: &AppWindow, strategies: Vec<LabStrategy>) {
    let standard = strategies
        .iter()
        .filter(|s| s.source == STANDARD_SET)
        .count();
    let recommended = strategies.iter().filter(|s| s.recommended).count();
    let mut summary = trf!(
        "{} to try: {} from the DPIMech standard set",
        strategies.len(),
        standard
    );
    // One entry per online list, e.g. "60 from Community list".
    let mut online: Vec<(String, String, usize)> = Vec::new();
    for s in strategies.iter().filter(|s| s.source != STANDARD_SET) {
        match online.iter_mut().find(|(label, _, _)| *label == s.source) {
            Some(entry) => entry.2 += 1,
            None => online.push((s.source.clone(), s.origin.clone(), 1)),
        }
    }
    for (label, _, count) in &online {
        summary.push_str(", ");
        summary.push_str(&trf!("{} from {}", count, label));
    }
    if online.is_empty() {
        summary.push_str(" — ");
        summary.push_str(&tr("“Update online lists” adds more"));
    }
    if recommended > 0 {
        summary.push_str(" · ");
        summary.push_str(&trf!("★ {} made for your ISP", recommended));
    }
    ui.set_lab_strategy_summary(summary.into());

    let mut about = tr("Standard set: well-known settings that ship with DPIMech.");
    for (label, origin, _) in &online {
        about.push(' ');
        about.push_str(&trf!("{}: downloaded from {}.", label, origin));
    }
    ui.set_lab_sources_note(about.into());
    STATE.with_borrow_mut(|s| s.strategies = strategies);
}

pub fn set_isp(ui: &AppWindow, info: &IspInfo) {
    let name = info.known.clone().unwrap_or_else(|| info.provider.clone());
    let asn = info.asn.map(|a| format!(" · AS{a}")).unwrap_or_default();
    let text: SharedString = format!("{name}{asn} · {}", info.country).into();
    ui.set_lab_isp_text(text.clone());
    ui.set_wizard_isp_text(text);
}

/// Builds the test request, or explains what is missing.
pub fn request(ui: &AppWindow) -> Result<LabRequest, String> {
    let engine = engine_at(ui.get_lab_engine_index()).ok_or("Choose an engine.")?;
    let mut domains: Vec<String> = STATE.with_borrow(|s| {
        domain_packs()
            .iter()
            .filter(|p| s.selected_packs.contains(&p.id))
            .flat_map(|p| p.domains.clone())
            .collect()
    });
    for d in parse_domains(&ui.get_lab_custom_domains()) {
        if !domains.contains(&d) {
            domains.push(d);
        }
    }
    if domains.is_empty() {
        return Err(tr("Pick at least one site."));
    }
    let custom = parse_domains(&ui.get_lab_custom_domains());
    let probes: Vec<String> = STATE.with_borrow(|s| {
        domain_packs()
            .iter()
            .filter(|p| s.selected_packs.contains(&p.id))
            .flat_map(|p| p.probes.clone())
            .chain(custom)
            .collect()
    });
    let strategies = STATE.with_borrow(|s| s.strategies.clone());
    if strategies.is_empty() {
        return Err(tr("No strategies loaded yet."));
    }
    Ok(LabRequest {
        engine,
        strategies,
        domains,
        probes,
        repeats: ui.get_lab_repeats().clamp(1, 5) as u8,
    })
}

pub fn started(ui: &AppWindow, request: &LabRequest) {
    STATE.with_borrow_mut(|s| {
        s.results.clear();
        s.domains = request.domains.clone();
        s.engine = Some(request.engine);
    });
    ui.set_lab_results(ModelRc::new(VecModel::<LabRow>::default()));
    ui.set_lab_baseline(SharedString::new());
    ui.set_lab_dns_note(SharedString::new());
    ui.set_lab_progress(0.0);
    ui.set_lab_running(true);
    ui.set_lab_status(
        trf!(
            "Testing {} strategies… engines run briefly in the background.",
            request.strategies.len()
        )
        .into(),
    );
}

pub fn progress(ui: &AppWindow, done: u32, total: u32, result: LabResult) {
    ui.set_lab_progress(done as f32 / total.max(1) as f32);
    ui.set_lab_status(format!("{done} / {total}").into());
    if result.strategy.is_none() {
        let text = if result.ok == result.total {
            tr(
                "Without any bypass every test site already works — nothing to fix on this network for these sites.",
            )
        } else {
            trf!(
                "Without any bypass only {}/{} requests succeed. Blocked: {}.",
                result.ok,
                result.total,
                result.failed_domains.join(", ")
            )
        };
        ui.set_lab_baseline(text.into());
        return;
    }
    let rows: Vec<LabRow> = STATE.with_borrow_mut(|s| {
        // The extra rounds for the best candidates report the same strategy again.
        match s.results.iter_mut().find(|r| r.same_strategy(&result)) {
            Some(existing) => *existing = result,
            None => s.results.push(result),
        }
        s.results.sort_by(|a, b| {
            b.error
                .is_none()
                .cmp(&a.error.is_none())
                .then(b.score().cmp(&a.score()))
        });
        s.results.iter().map(row).collect()
    });
    ui.set_lab_results(ModelRc::new(VecModel::from(rows)));
}

pub fn finished(
    ui: &AppWindow,
    cancelled: bool,
    error: Option<String>,
    dns_blocked: &[String],
    dns_redirected: bool,
) {
    ui.set_lab_running(false);
    ui.set_lab_dns_note(dns_note(dns_blocked, dns_redirected).into());
    let working = STATE.with_borrow(|s| s.results.iter().filter(|r| r.confirmed).count());
    let tested = STATE.with_borrow(|s| !s.results.is_empty());
    let status = match (cancelled, error) {
        (true, _) => tr("Cancelled."),
        (_, Some(e)) => trf!("Stopped: {}", e),
        _ if !dns_blocked.is_empty() && !tested => {
            tr("Not tested: the DNS gets every site wrong. See above.")
        }
        // The other sites were tested; the result line says first why some are missing.
        _ if !dns_blocked.is_empty() => trf!(
            "Sites blocked by DNS were left out (see above). {}",
            if working > 0 {
                trf!(
                    "{} strategies opened the other sites in every round.",
                    working
                )
            } else {
                tr("None opened the other sites in every round.")
            }
        ),
        _ if working > 0 => trf!(
            "Done — {} strategies opened every site in every round. Press “Use” on the top one.",
            working
        ),
        _ => tr(
            "Done — none opened every site in every round. Try another engine, more tries per site, or updated online lists.",
        ),
    };
    ui.set_lab_progress(1.0);
    ui.set_lab_status(status.into());
}

/// Why some sites were left out of the test, and what to do; empty when none were.
pub fn dns_note(blocked: &[String], redirected: bool) -> String {
    if blocked.is_empty() {
        return String::new();
    }
    let sites = blocked.join(", ");
    if redirected {
        trf!(
            "Left out of the test: {} get a wrong address or none although your DNS is a public service, so your modem or internet provider changes DNS answers. No strategy can fix that: turn on encrypted DNS (DNS over HTTPS or DNS over TLS) in your modem, then test again.",
            sites
        )
    } else {
        trf!(
            "Left out of the test: your DNS sends {} to a wrong address, and no strategy can open a site that way. Change the DNS, then test again.",
            sites
        )
    }
}

/// The chosen result as (engine, args, domains) for a new profile.
pub fn result_at(index: i32) -> Option<(EngineKind, String, String, Vec<String>)> {
    STATE.with_borrow(|s| {
        let r = s.results.get(usize::try_from(index).ok()?)?;
        let strategy = r.strategy.as_ref()?;
        Some((
            s.engine?,
            strategy.name.clone(),
            strategy.args.clone(),
            s.domains.clone(),
        ))
    })
}

fn row(r: &LabResult) -> LabRow {
    let (name, source, args, recommended) = match &r.strategy {
        Some(s) => (
            s.name.clone(),
            s.source.clone(),
            s.args.clone(),
            s.recommended,
        ),
        None => (tr("No bypass"), String::new(), String::new(), false),
    };
    LabRow {
        name: name.into(),
        source: source.into(),
        args: args.into(),
        ok: r.ok as i32,
        total: r.total as i32,
        ms: r.avg_ms as i32,
        error: r.error.clone().unwrap_or_default().into(),
        recommended,
    }
}
