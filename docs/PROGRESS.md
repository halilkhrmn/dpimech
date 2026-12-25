# Progress

Phases are defined in [PLAN.md](PLAN.md). Tick items as they land; add a dated log entry at the end of each session.

## Phase checklist

### Phase 1 — Foundation (Windows) · *mostly done*
- [x] Cargo workspace (`core`, `service`, `gui`)
- [x] Domain model: engines, routing modes, profiles, statuses (OS-aware engine/mode matrix)
- [x] Config persistence (TOML, atomic save)
- [x] IPC protocol + named-pipe transport with DACL + async client
- [x] Service: profile CRUD, engine process supervision, log bus, conflict detection (port / WinDivert / same app)
- [x] Service: Windows SCM `install` / `uninstall` / `service` (builds; **not yet tested elevated**)
- [x] GUI shell: sidebar, dashboard with profile cards, profile editor, logs, settings, placeholders
- [x] Tray icon (show / quit), close-to-tray
- [x] Software renderer; RAM measured (see DECISIONS #4)
- [x] Engines die with the service (Windows job object, DECISIONS #10)
- [x] Real Windows service: install/upgrade/uninstall tested elevated (Program Files copy, recovery actions)
- [x] Start with Windows / start minimized settings (GUI, HKCU Run)
- [x] Per-engine argument validation (`core::argpolicy`)
- [x] Data dir ACL hardening; firewall rule for ProxiFyre
- [ ] Verify SCM recovery by killing the service (needs an elevated shell)
- [x] App icon in the .exe resources (done in Phase 5)

### Phase 2 — ByeDPI + ProxiFyre MVP · *mostly done*
- [x] Package installer: ByeDPI, ProxiFyre, Windows Packet Filter driver from GitHub Releases, SHA-256 verified, versioned dirs
- [x] Engines page: install / update / remove, "what's new", update badge in the sidebar, daily update check
- [x] Per-app routing via one shared ProxiFyre (config generation, lifecycle, failure → profiles marked failed)
- [x] App picker: running processes + Start Menu apps with icons, search, manual name/path, browse
- [x] Tray menu: per-profile toggles, tooltip with running count
- [x] Global hotkey Ctrl+Alt+D (stop all / restore last set)
- [x] Guards: can't remove a package a running profile uses; reinstall of an in-use version keeps locked files
- [x] Stale "engine not installed" errors clear after install
- [x] **Engine health watchdog**: SOCKS probe + stall markers + crash restart with backoff + scheduled restart, `-c 4096` default for ByeDPI, "TCP only" per-app option, restart count on cards
- [ ] Install the driver from the Engines page as a real (elevated) service — only detection tested

### Phase 3 — zapret winws + GoodbyeDPI (system-wide) · *done*
- [x] Packages: official zapret (Windows binaries + fake payloads), GoodbyeDPI (pinned SHA-256)
- [x] winws / GoodbyeDPI argument allowlists
- [x] System-wide profiles with a domain list → `{hostlist}`; editor "Sites to unblock" with domain packs
- [x] Friendly "needs administrator rights" error in dev mode
- [x] Installed both through the SYSTEM service; winws and GoodbyeDPI profiles unblock discord.com directly
### Phase 4 — Strategy Lab · *done*
- [x] Baseline run, parallel ByeDPI runner (4 engines), sequential WinDivert runner, scoring
- [x] Standard set + online lists (Community list, Turkey ISP presets) with clear labels and origins
- [x] ISP detection (ipwho.is, opt-in) and ★ presets for the detected ISP
- [x] "Use" creates a prefilled profile
- [x] Lab runs for winws (15 strategies) and GoodbyeDPI (32) through the SYSTEM service
### Phase 4b — Setup wizard + Easy mode · *done for ByeDPI paths*
- [x] First-run question ("Just make it work" / "I know what I'm doing"), Easy mode switch + "Open wizard" in Settings (prefs in `%APPDATA%\dpimngr\gui.toml`)
- [x] Wizard: sites → where (apps / whole computer / proxy) → ISP (optional) → install engines in order → Lab → profile saved + started (autostart on, free port picked)
- [x] "Install the service" button (ShellExecute runas → one UAC prompt) in the wizard and Settings
- [x] Easy mode UI: sidebar only Profiles + Settings, "Set up something new" opens the wizard
- [x] Wizard "whole computer" path end to end on the installed build (winws Lab → system-wide profile, discord.com 200 directly)
### Phase 5 — Updates, installer, polish · *done (translations moved later)*
- [x] Connection monitor per profile (interval, restart/warn, loop protection, "Check now", latency on cards)
- [x] Windows notifications under dpimngr's own identity; tray icon colour by state
- [x] App icon embedded in both executables
- [x] Inno Setup installer (install/upgrade/uninstall), `tools/build-installer.ps1`
- [x] GitHub Actions: CI (fmt, clippy, tests) and tag-triggered releases with installer + zip + SHA256SUMS
- [x] dpimngr update check (GitHub releases) + notification; Windows Security exclusion button (opt-in)
- [x] Single GUI instance (second launch shows the running window)
- [x] Translations (tr, ru): 291 strings, bundled .po catalogs shared by Slint and Rust, language from the system or Settings
- [x] Tray right-click menu toggles — profiles switch on and off (owner's hand test, Windows 11, 0.2.x)
- [ ] Windows Packet Filter driver upgrade and Defender exclusion — skipped at the user's request
### Priority 1 (PLAN.md → Priorities) · *done*
- [x] DPIMech rename + migration · [x] UI polish (cursor, avg. ping, refresh icon, editor latency)
- [x] Wizard percent + live log, daily log files · [x] About + Thanks · [x] Anti-cheat and other-tool warnings
- [x] README per OS in en/tr/ru, "not a VPN", "AI-assisted, tested by hand"
- [x] Priority 2: profile shortcuts — card ⋯ / right-click menu and editor button, icon = logo + app icon,
  desktop / menu entries per OS, `dpimech --launch` progress window; replaced on recreate, removed with the
  profile, Settings → "Remove all shortcuts" (Linux tested in the container; Windows by the owner: the
  shortcut turns the profile on and opens the app)

### Diagnostics · *done, waiting for field logs*
- [x] Default log: strategy + port on start, Lab baseline / best strategy / failed sites, routed processes,
  "no process matches", DNS vs 1.1.1.1 warning
- [x] Detailed log (Settings, off by default): per-connection lines with the TLS site name (Linux), per-strategy
  Lab lines; daily log files opt-in; automatic error snapshot when a profile fails
- [x] Discord per-app on Linux resets connections (owner's report) — works with ByeDPI since 0.2.4's stricter checks

### SpoofDPI and in-app updates · *done (0.2.3)*
- [x] SpoofDPI 1.5 on Linux/macOS: package, argument policy, managed SOCKS5 launch, 8 built-in strategies,
  per-app routing by TLS name (DECISIONS #39)
- [x] In-app updates: background download + SHA-256 check by the service, "Restart and update"; Windows
  silent installer, AppImage swap, package managers left in charge (DECISIONS #40)
- [x] Windows silent update by hand (owner: 0.2.3 → 0.2.4 on Windows)

### Releases and distribution · *done*
- [x] GPL-3.0-or-later; repository `halilkhrmn/dpimech` (fresh history, commits under the owner's GitHub identity)
- [x] `main` protected by a ruleset (PRs only); merging a PR that raises the version publishes the release
  (Windows installer + zip, .deb, .rpm, AppImage, .dmg, SHA256SUMS) and creates the tag
- [x] Fedora: COPR `halilkahraman/DPIMech` built from source, started by the release through a webhook
- [x] Landing page on GitHub Pages; download box picks the newest release and the visitor's system

### Phase 6 — Linux · *in progress*
- [x] Service builds and runs on Linux; Unix socket open to local users (0666), second instance refused
- [x] Engines die with the service (`PR_SET_PDEATHSIG`; systemd `KillMode=control-group`), clean stop on SIGTERM
- [x] `install` / `uninstall` via systemd (binary in `/usr/local/lib/dpimngr`, unit in `/etc/systemd/system`)
- [x] Data dir hardening: root-owned, no group/other write, planted symlinks removed
- [x] `.tar.gz` packages (exec bits kept, setuid dropped, links skipped); `<stem>-<arch>` binary names
- [x] Real ByeDPI Linux release installed from GitHub (owner's desktop: "ByeDPI v0.17.3 installed")
- [x] systemd install on a real systemd machine (owner's desktop, 0.2.1 from the packages)
- [x] zapret on Linux: nfqws + tpws from the same package (per-CPU binaries, exec bits), argument allowlists
- [x] nfqws system-wide: `inet dpimngr` nftables table (queue 200, `bypass`, ports from `--filter-tcp/udp`) for as long as the engine runs; stale table removed at start
- [x] tpws as a local SOCKS proxy (127.0.0.1, managed port) with the SOCKS health probe
- [x] Strategy Lab for nfqws: standard winws set without the `--wf-*` filters, sequential runner with the queue rules
- [ ] nfqws with a real kernel queue (this container lacks `nft_queue`; rules only syntax-checked)
- [x] tpws system-wide and per-app (same relay; tpws standard set in the Strategy Lab)
- [x] Per-app routing (cgroup v2 + nftables + transparent→SOCKS relay in the service)
- [x] GUI on Linux: tray on its own GTK thread, single instance (socket in `$XDG_RUNTIME_DIR`), XDG autostart entry, `notify-send`, service install via `pkexec`, `xdg-open` for links; wizard hides per-app and uses nfqws for "whole computer"
- [x] Linux app discovery for per-app routing (`/proc` + `.desktop` files, Flatpak/Snap)
- [x] Packaging: .deb, .rpm, AppImage via `tools/build-linux-packages.sh`, built by the release workflow on Ubuntu 22.04 (Flatpak skipped, DECISIONS #29)
### Phase 7 — macOS · *foundation; the rest on hold (owner's decision, 2026-09-30)*
- [x] Service: launchd install/uninstall (`/Library/PrivilegedHelperTools`, LaunchDaemon, KeepAlive), socket in `/var/run/dpimech`, data dir hardening
- [x] Engines: zapret's universal `binaries/mac64/tpws` as a local SOCKS proxy (ByeDPI: if its release has a macOS build)
- [x] GUI: tray created inside the event loop, LaunchAgent autostart, osascript notifications and admin prompt, macOS folders for prefs/logs, AppleLanguages
- [x] `tools/build-macos-app.sh` (universal .app + .dmg, unsigned), macOS in CI and in the release workflow
- [ ] Hand test on a Mac; code signing / notarization (the .dmg is built by every release)
- [ ] Whole computer (pf + tpws) and per-app routing

## Work log

### 2026-12-25 — Windows Security blocking the first zapret install (issue #45)
- Why: a user on Windows 11 (0.5.1) got "zapret install failed: … (os error 225)" from the setup wizard; no
  engine was installed and the exclusion hint never appeared.
- Done: downloads moved into `<data>/engines/.downloads` (covered by the existing exclusion), error 225 / 226
  mapped to a translated message with what to do, the Engines page shows the exclusion hint after a blocked
  install, a failed download no longer leaves a partial file. DECISIONS #66; message in 5 languages.
- Verified: core and service tests (new test for the error mapping through `context` and `ZipError::Io`),
  clippy for Linux (core, service) and the whole workspace for the Windows target. Not run on Windows.
- Open: try on Windows with real-time protection on (first install blocked → hint → exclusion → install).

### 2026-12-04 — Donations (USDT TRC20)
- Done: `.github/FUNDING.yml` (Sponsor button → landing page `#support`), "Support" section with the USDT
  (TRC20) address and QR code on the landing page and in all five READMEs. DECISIONS #62. Same as the Android repo.
- Verified: the QR image (`site/donate-usdt-trc20.png`) decodes back to the address (OpenCV).
- Open: nothing in the app itself.

### 2026-11-24 (56) — DNS shown, optionally set (released in 0.4.6)
- Why: step 3 of the plan; owner: show the DNS in use always, setting it is an optional extra.
- Done: `netdns.rs` (read per OS; set / keep / restore), `Request::DnsInUse` / `SetDns`, Settings → Network
  (servers, source, dropdown + Apply), DNS line in problem reports, restore in `uninstall`. DECISIONS #58;
  strings and notes in 5 languages.
- Verified: fmt, clippy (Linux, Windows and macOS targets), tests (labels, resolv.conf / route / scutil parsing,
  only listed services). Dev service on Linux: `dns_in_use` returned the container's 8.8.8.8 / 8.8.4.4; the
  Settings page (Xvfb, Turkish) shows them as Google. With stand-in `resolvectl` / `ip` recording their calls:
  Cloudflare set dns/domain/dnsovertls on the default-route link and saved dns.json; "6.6.6.6" was refused; a
  link that came up later got the same within the minute check while the first was not touched again; "the
  network's own" reverted both and removed dns.json.
- Not verified: Windows (`netsh` on a real adapter, restore, uninstall), a real systemd-resolved.

### 2026-11-24 (55) — shortcut start as a system notification (released in 0.4.6)
- Why: owner's report: the start window of a profile shortcut (bottom right) looked off; wish: native
  notifications. Step 2 of the plan.
- Done: `launcher.rs` runs without a window; `notify::TaskNote` keeps one notification and updates it
  (Windows toast progress by tag, Linux `notify-send -p` / `-r` with the `value` hint, macOS start + result);
  `ui/launch.slint` removed; message box when no notification can be shown. DECISIONS #57; notes in 5 languages.
- Verified: fmt, clippy (Linux, Windows and macOS targets), tests. Linux under Xvfb with dunst and
  `dbus-monitor` on the notification interface, dev service, fake engine: a shortcut launch sent one
  notification "Discord" (Starting… / Turning the profile on…, 30 %) and replaced it (same id) with
  "Discord is on" (100 %); a shortcut to a deleted profile sent "DPIMech: Could not start / The profile of this
  shortcut no longer exists." without a bar.
- Not verified: the Windows toast (layout of the progress element, updating by tag), macOS.

### 2026-12-05 (64) — 0.5.1: encrypted DNS fixes from the first Windows test
- Why: a user's test of 0.5.0 on Windows 10 (Keenetic, Türk Telekom): encrypted DNS works (Discord resolves,
  DNS block gone, Lab 68/68), but switching services failed the first time with 10048; after a restart the
  first minute used the router's DNS; switching DNS back led to two useless engine restarts.
- Done: DECISIONS #65 addendum (switch without rebinding, bind retried, keep every 15 s); supervisor compares
  the DNS (all monitored sites, at most every 2 min) before restarting on a bad check; AdGuard note in Settings.
  Not ours: "Send by e-mail" opened an empty browser window because the browser (Helium) is the Windows mail
  handler there.
- Verified: fmt, clippy (3 targets), tests. Linux (stand-in resolvectl / ip): nine quick switches between
  encrypted, plain and own — no error, DNS answers after each; profile running with encrypted DNS, then own DNS
  (redirected to a fake server): next check names the DNS block ("already a public service"), no restart in 200 s.
- Not verified: Windows (the 10048 case itself).
- Also: new screenshots (the old ones had the old logo) for the READMEs and the site: light ones taken on Linux
  (Xvfb, a stand-in ByeDPI that reaches the sites through this machine's proxy, so the cards show real checks),
  dark ones with the new debug-only `DPIMECH_DEBUG_DARK`. The dark pair replaces the Windows screenshots and is
  named and captioned as the dark theme, not as Windows (no Windows here).

### 2026-12-05 (63) — 0.5.0: optional encrypted DNS (with the 0.4.11 changes)
- Why: the owner chose to finish encrypted DNS and release it together with the menu / tooltip fixes; option (a):
  when no encrypted service answers, the network's own DNS answers meanwhile.
- Done: DECISIONS #65. `catalog::ENCRYPTED_DNS` / `encrypted_dns` / `dns_choices` (encrypted first);
  `dohdns.rs` (resolver, cache, TC, fallback, status); `netdns` set / resume / suspend, `plain` in dns.json,
  upstream cache cleared on a change; `Reply::DnsInUse.encrypted`; Settings status line (green, or a note while
  falling back), help text, report line; DNS advice texts point to the encrypted choices; user guide in 5
  languages; PLAN priority 4 item 4 done.
- Verified: fmt, clippy (3 targets), tests (new: DNS message handling, catalog). Linux end to end with stand-in
  `resolvectl` / `ip` (no systemd-resolved here), a fake DNS that every plain query is redirected to (iptables),
  Xvfb + Turkish UI: choosing "Cloudflare (şifreli)" → 127.0.0.1, Discord resolves to its real address while
  plain 8.8.8.8 gives 195.175.254.2; DoH blocked → note + network's own DNS, back to encrypted 35 s later;
  SIGTERM → own DNS back, start → encrypted again; SIGKILL → restart repairs; port 53 taken → clear error and
  own DNS; "network's own" → reverted, port 53 free.
- Not verified: Windows (`netsh` to 127.0.0.1 / ::1, Windows' DNS client with a loopback server).
- Also: GitHub warned that the account's Actions storage (0.5 GB) was 90 % used: 98 release-build artifacts
  (≈1.8 GB, 90 days each) duplicated the release assets. `release.yml` keeps its artifacts for 5 days now.

### 2026-12-05 (62) — 0.4.11 (released in 0.5.0): context menus on Windows, tooltips; ProxiFyre 2.7–2.9 checked
- Why: a user's mail on 0.4.10: Cut / Copy / Paste and the card's ⋯ menu did nothing on Windows and were not
  translated; cut-off card texts with no way to read them.
- Done: DECISIONS #64 (`SLINT_NO_MUDA`, menu strings in EXTRA_TEXTS); `Tooltip` on the card name and status.
- ProxiFyre (we always fetch the newest release; 2.9.0 came out 2026-12-04): asset names unchanged (our matcher
  still picks `ProxiFyre-v<ver>-x64.zip`); the keys we write are unchanged and we already set `bypassLan`. New and
  optional: `dns` routing (global, fails closed: all DNS of the computer through one SOCKS proxy; not used —
  plain DNS through an engine is still plain DNS, so it would not help where the modem or provider intercepts it),
  `enabled` per rule, path patterns in `appNames`. In `Direct` DNS mode TCP 53 now bypasses the proxies, as UDP 53
  did. Prerequisites (.NET Framework 4.7.2, Visual C++ runtime, driver) are the same as in 2.6.
- Verified: fmt, clippy (3 targets), tests. Linux (Slint draws menus here anyway), Turkish UI: card tooltip with the
  whole name, ⋯ menu, text field menu translated (Geri al / Yinele / Kes / Kopyala / Yapıştır / Tümünü seç).
- Not verified: Windows with `SLINT_NO_MUDA` (menus drawn by Slint there for the first time).

### 2026-12-04 (61) — 0.4.10: Lab leaves out DNS-blocked sites, log and autostart fixes
- Why: a user's three problem reports on 0.4.9 (Windows 10, Keenetic): the UI fix works; DNS answers for
  Discord / Roblox are changed by the modem (Quad9 set on Windows, nothing resolves; Quad9 secure DNS in the modem
  fixes it, and the Lab then finds a zapret strategy 68/68). Seen on the way: the Lab tested 72 strategies on
  DNS-blocked sites; start-up log lines twice; an ERROR per autostart profile that conflicts with a running one.
- Done: DECISIONS #63 (Lab, wizard, `LabFinished.dns_blocked`); dnscheck checks up to 32 sites, one summary
  warning; `LogRepeats` in bridge.rs drops events already in the `RecentLogs` reply (events start at connect,
  the reply comes later); autostart conflicts: one info line per running profile; "Pick at least one site." and
  "No strategies loaded yet." translated.
- Verified: fmt, clippy (3 targets), tests (new: LogRepeats). Linux end to end with the fake blocking DNS, a
  stand-in ByeDPI and Xvfb, Turkish UI: autostart line; Lab with some sites blocked (left out, note on top,
  status says why); Lab with every site blocked (not run, "Not tested"); "Change DNS" on the Lab → Settings.
- Also: the user's next mail: the card showed "DNS blocks discord.com" and "Change DNS" led to the DNS row (first
  Windows confirmation); `Resolve-DnsName discord.com -Server 9.9.9.9` timed out with the modem on its default
  (Türk Telekom DNS 195.175.39.49/50), so plain DNS to public resolvers does not get through there. "Report a
  problem" → e-mail / GitHub opened the Documents folder: `explorer.exe <url>` does that for long links; now
  `ShellExecuteW`, a shorter GitHub link when the long one fails, and a message with the saved report's place
  when nothing opens.
- Not verified: the duplicate log lines on Windows (race; covered by the unit test); the report buttons on
  Windows (`ShellExecuteW` builds for the Windows target).

### 2026-12-03 (60) — 0.4.9: full redraw after restore, DNS blocking on the card
- Why: a user's mail (Windows 10 after a reinstall): sites did not open until Quad9 was forced in the modem
  (Quad9 chosen in DPIMech did not help); stale / see-through window after restore, switches "changing on hover".
- Done: `repaint_after_restore` in the GUI (DECISIONS #61). DNS: `ConnectionHealth.dns_blocked`, filled from the
  first failed check, re-checked while it lasts, cleared once the DNS answers right; no slow-restart meanwhile;
  `check_all_now` after a DNS change; card "DNS blocks …" + "Change DNS" → Settings scrolls to the DNS row and
  outlines it, note with the explanation; one notification. The DNS choice "Your network's own" was set before
  the language was applied (stayed English): now set after it and on a language change. Debug-only
  `DPIMECH_DEBUG_DOH`.
- Verified: fmt, clippy (3 targets), tests. Linux end to end (Xvfb, dev service, stand-in ByeDPI answering
  SOCKS and refusing connections, fake DNS answering discord names with 195.175.254.2): card, notification,
  button → Settings scrolled + outlined + note; no restart in 90 s while blocked; DNS fixed → "resolves
  correctly now", card back to the normal state; DNS 9.9.9.9 redirected by iptables to the fake server →
  "changed on the way" note and notification. Turkish UI checked (card text shortened to fit).
- Not verified: Windows restore from minimised (the bug does not show on X11); Windows DNS change → re-check.

### 2026-11-25 (59) — 0.4.8: VPN warning only while connected
- Why: owner's report: "Also running: Cloudflare WARP" while WARP was installed but not connected.
- Done: `foreign.rs` drops VPN clients unless the route to the internet uses a virtual interface (DECISIONS #60).
- Verified: fmt, clippy (Linux, Windows and macOS targets), tests (route parsing, every VPN has a process entry);
  Linux dev service with a stand-in `warp-svc` process and no VPN route: not reported.
- Also: the "also running" log line comes from `service`, not the profile (owner: "looks like Discord found WARP").
- Not verified: Windows with WARP connected / disconnected.

### 2026-11-25 (58) — 0.4.7: network memory, service start button, upstream DNS, interfering software
- Why: owner's feedback on 0.4.6 (shortcut notification stuck at 80 %; router DNS hides the Cloudflare set in the
  router; service-down window looks broken) and steps 4–5 of the plan.
- Done: plain start notification (no bar); upstream DNS line (`netdns::upstream`, `catalog::dns_operator`); service
  band with "Start the service" and blocked service pages; per-network strategies and new-network check / test
  (`netdns::network`, supervisor `watch_network` / `learn_network`, `Lab::find_best`); interfering software warning
  (`foreign.rs` INTERFERING). DECISIONS #59, #60; notes and strings in 5 languages.
- Verified: fmt, clippy (Linux, Windows and macOS targets), tests (DNS text and operators, route / arp parsing,
  network keys, interfering classification). Linux end to end with a dev service, a fake engine logging its
  arguments and a stand-in `ip` whose default route I switched: a profile with `-s1` remembered for network B
  restarted with `-s1` on B and with its default on A again; on an unknown network whose site did not open the
  service started the Lab by itself (12 strategies) and reported that none worked (fake engine); saving from the
  editor kept the memory. Bus capture with dunst: one "Starting Discord" notification, no bar; an error adds
  "Could not start". Screenshot of the service-down window (band + blocked page).
- Not verified: the "works here, remembered" branch with a real engine; Windows (router MAC lookup, start button
  with UAC, upstream line); the game filter is not done (DECISIONS #60).

### 2026-11-25 (57) — 0.4.6 released as one version
- Owner's choice: the three steps below (PRs #32, #33, #34) ship together as 0.4.6 instead of 0.4.6 / 0.4.7 / 0.4.8;
  release notes merged into one 0.4.6 section in all five languages.

### 2026-11-24 (54) — wait for the internet, crash reports, busy tray icon
- Why: owner's report: without internet the engine was restarted again and again; wishes: say to check the
  network and wait, blink the tray while connecting / testing, offer a report after a crash.
- Done: every automatic restart (stall, exit, slow) first checks the internet and waits while it is down
  (`wait_for_internet`, supervisor.rs), one "No internet connection" notification per outage (notify.rs), tray
  blink (tray.rs), crash records for app and service with the report dialog opening on the next start
  (crash.rs ×2, `core::crashtext`, `Hello.crash`). DECISIONS #56; notes and strings in 5 languages.
- Verified: fmt, clippy (Linux, Windows and macOS targets), tests (crash text, tray busy state). End to end
  on Linux with a dev service, a fake engine and `DPIMECH_DEBUG_INTERNET` pointing at a local listener:
  - an engine exiting every 2 s while "offline": one "waiting" line and no restart for 30 s (before: gave up
    after 5 restarts), card advice set; with the listener up again it carried on by itself;
  - an engine printing "pool is full" while offline: no restart in 80 s; with the internet up, it was
    restarted as before; stopping a profile while it waits stops it.
  - `DPIMECH_DEBUG_PANIC` on the service and the app: next app start opened "DPIMech closed unexpectedly"
    with both records (screenshot), the files were removed afterwards.
- Not verified: the tray blink on a real panel (unit-tested only), Windows and macOS runs.
- Next: step 2 of the plan (shortcut start as a system notification instead of the custom window).

### 2026-11-15 (53) — 18 more site packs (from dpimech-android#28)
- Done: `strategies/domains.json` gets Wikipedia, Twitch (blocked in BY), Kick, Rumble, Odysee, BitChute,
  Dailymotion, Niconico, Rutube, VK Video, TwitCasting, GoodGame, Joystick.tv, 3Speak, COS.TV, PeerTube
  search, Matrix and Pornhub (blocked in TR), each with its Android apps where there is one. A user asked
  for them on the Android repository; the file is shared, so both apps get them from `main`.
- Verified how: every probe host answered HTTPS (2026-11-15); `cargo test -p dpimech-core` (the embedded
  file parses).
- Open/next: names in other languages, if needed.

### 2026-11-14 (52) — 0.4.5: Windows: the update installs again after a per-app profile was stopped
- Why: owner's report on 0.4.3: "Restart and update" (to 0.4.4) failed with "Could not update: starting the
  installer: The handle is invalid. (os error 6)".
- Cause: the clean ProxiFyre stop added in 0.4.3 (`perapp.rs`, `ctrl_c::send`) attaches the service to the
  child's console. That fills the service's empty standard handles with console handles, and `FreeConsole`
  closes them without clearing them. Every later process started with inherited handles then fails; the
  installer is the one that does.
- Done: `ctrl_c::send` puts the standard handles back after `FreeConsole`; the installer starts with null
  standard handles.
- Verified: fmt, clippy, service tests. A stand-alone program (no standard handles, child with a hidden
  console, attach, free, spawn) gives os error 6 without the restore and starts the process with it.
  Not tested: the installed service itself (needs a release build installed elevated).
- Open: the network loss on Windows right after Discord starts through a per-app profile (02:49 on
  2026-11-14) is not explained. The logs hold nothing between the good check 4 s after the start and the stop;
  ProxiFyre runs with `logLevel: Error` and wrote nothing. Next: let the detailed log raise ProxiFyre's log
  level, and try the profile with "TCP only" to see whether UDP through the proxy is the trigger.
- Not a bug: engines stop 20 s after the app closes (`APP_GONE_GRACE`); the service itself stays, idle.

### 2026-11-14 (51) — 0.4.4: Wayland: "Show DPIMech" works when started in the tray (#27)
- Why: issue #27 (KDE Plasma Wayland, AppImage, started at sign-in): a blank DPIMech entry sat in the taskbar
  after sign-in, "Show DPIMech" in the tray did nothing, and closing the entry took several tries.
- Cause: on Wayland the first `show()` of a window started hidden never maps it (no first frame), while Slint
  counts it as shown, so every later `show()` is a no-op; only closing it (which destroys it) helped.
  At sign-in the 3 s no-tray fallback took this broken path when the tray came up late. DECISIONS #55.
- Done: `bring_up` (main.rs) for tray "Show" / "Report a problem", a second launch and the fallback: on
  Wayland hide (destroy) and show again; elsewhere un-minimise. `tray::ready()` tells pending from failed;
  the fallback waits up to 30 s for the tray. Slint feature `raw-window-handle-06` + `raw-window-handle`.
- Verified: fmt, clippy, tests (Linux container). Plasma 6 Wayland (Fedora 45) with the release build and a KWin
  script to minimise / close: 0.4.2 and 0.4.3 reproduce it (first Show after `--minimized` leaves no window;
  a minimised window stays minimised). New build: first Show opens a drawn window, Show while open or
  minimised gives a visible un-minimised window, taskbar Close hides it at once and the app stays in the tray,
  plain start unchanged. Not tested: Windows/macOS (only the un-minimise branch changes there), X11.

### 2026-11-13 (50) — 0.4.3: nothing runs while the app is closed; offline is not a broken strategy
- Why: on a daily-driver PC a wizard profile ("Start with service") ran ProxiFyre from boot with the app closed,
  the monitor restarted the engine three times while the whole network was down and then advised the Strategy
  Lab, and 81 % of service.log was ByeDPI's per-connection lines.
- Done: "Start with service" became "Start with DPIMech" (same `autostart` key): the service starts nothing by
  itself, the first app connection starts those profiles, every profile stops 20 s after the last app leaves;
  the sign-in switch is no longer locked on (`sign_in_for_profiles` removed). Monitor: when fewer than half of
  the sites answer it first probes three public resolvers by address and reports "offline" instead of
  restarting. Engine output after the first 20 lines per start goes to the detailed log only; service.log
  rotates to service.log.1 at 2 MB; the update check retries after 5 min (doubling) when it fails. DECISIONS #53,
  user guide and changelog in 5 languages.
- Verified: fmt, clippy (Windows), tests. End to end on Windows with a dev service (`DPIMECH_PIPE`) and real
  ByeDPI, local-proxy profiles: nothing started with the service; an app `Hello` started the profile with the
  switch on; both running profiles stopped 25 s after the app left (still running at 10 s); a profile switched
  off stayed off when the app came back inside the grace. The GUI opened on every page against that service.
- Also done: ProxiFyre is asked to exit with Ctrl+C before it is ended (DECISIONS #54); the "another DPI tool"
  warning is logged once per tool and its banner can be hidden; GUI: switches line up at the right edge
  (Settings, editor), wider editor fields, "New profile" starts with the app like the wizard, cards line up, a
  filter on the Logs page (`logview.rs`), the driver row says where to remove it, a shortcut for a profile
  without apps opens nothing by default, and a one-time notification that closing the window keeps DPIMech in
  the tray.
- Verified (2): a stand-in console program in place of ProxiFyre under a console-less dev service
  (`DETACHED_PROCESS`) left on the Ctrl+C within the grace ("stopped", not "ended it"), the service and the
  other profile's engine kept running; the second profile start did not repeat the warning; the changed pages
  were looked at in the running GUI.
- Open: the offline branch was not exercised live (needs the network down); per-app (ProxiFyre) not re-tested,
  it needs the installed service; Linux and macOS builds not run. The real ProxiFyre under the installed service and the tray notification were not
  run. Not done: ProxiFyre restarts on every route change and routes UDP by default.

### 2026-10-16 (49) — 0.4.2: profiles stop when the app quits
- Done: the service stops profiles without "Start with service" (and a running Lab test) 20 s after the last
  app connection closes (`Hello { app: true }`, supervisor `app_connected` / `app_disconnected`). The app keeps
  sign-in start on while a profile starts with the service (Settings switch locked on), and turns it off again
  if it had turned it on itself. Editor hint under "Start with service"; user guide paragraph in 5 languages;
  DECISIONS #52.
- Verified: fmt, clippy (Linux, Windows and macOS targets), tests (`without_app`). End to end on Linux with a dev
  service and a fake engine: a tool connection stops nothing; the app quitting stops only the profile without
  "Start with service" after 20 s (not at 10 s); an app back within 20 s stops nothing. The GUI under Xvfb wrote
  the autostart entry with a boot profile (switch locked, see text) and removed it when that profile was changed.
- Open: check on Windows (tray Quit, sign-in start after reboot).

### 2026-10-07 (48) — 0.4.1
- Done: 0.4.0 was published from the merge before the logo fix (#24), so it still left the old logo on
  the taskbar and shortcuts; 0.4.1 ships the fix. Also fixed the macOS CI: `arg_after_open` is unused there.
- Verified: fmt, clippy (Linux, Windows and macOS targets), tests.

### 2026-10-07 (47) — Old logo left on the taskbar and shortcuts after the update
- Done: on the first start with a new logo (`shortcut-logo` marker = hash of the bundled logo) the GUI
  redraws the icons of earlier profile shortcuts (reads `--open` back from the .lnk / .desktop, points
  the shortcut at the new icon file; macOS: icon.icns in the bundle) and, on Windows, has Explorer drop
  its icon cache (SHChangeNotify + `ie4uinit -show`); the installer sets `ChangesAssociations`. Linux:
  the user's copy in `~/.local/share/icons` (which wins over the packaged icon) was only written when
  missing, so it kept the old logo; now replaced when it differs.
- Verified: fmt, clippy (Linux + Windows target), tests (argument parsing for .lnk and .desktop).
- Open: check on Windows after updating from 0.3.1 (taskbar pin, Start menu, profile shortcut).

### 2026-10-07 (46) — 0.4.0
- **Done:** version 0.4.0 (Cargo.toml, installer, Fedora spec), changelog in all five languages: new logo, simpler
  profile editor and settings. "Open with proxy" is left out of the notes on purpose: they are shown in the app
  as "What's new", and the owner does not want the app to suggest that option (DECISIONS #50).
- **Verified:** check.sh (the changelog test needs the 0.4.0 section in every language).
- **Next:** merging publishes the release (release.yml with smoke tests); check the new icon on Windows and macOS.

### 2026-10-07 (45) — New hand-drawn logo, short READMEs
- **Done:** logo by Kim De Vries (three SVGs in `crates/gui/assets/`) replaces the pixel-art octopus everywhere:
  window/taskbar icon, sidebar and Easy-mode header (one-line logo), wizard, launcher, exe + installer icon, tray,
  notifications, Linux packages, macOS icon, shortcut icons, website logo + favicon. `tools/make_icon.py` now
  renders from the SVG (cairosvg). Logo credit in the READMEs, the website and Settings → Thanks. READMEs (5
  languages) rewritten short; their detailed sections moved to `docs/guide/<lang>.md`. DECISIONS #51.
- **Verified:** check.sh; icon sheet at 16–128 px on light and dark backgrounds; tray image; app under Xvfb shows the
  new header logo; website screenshot (header tile, credits, footer).
- **Not verified:** how the icon looks in the Windows taskbar/tray and the macOS Dock (needs those systems).

### 2026-10-05 (44) — "Open with proxy" routing (Discord without ProxiFyre)
- **Owner's idea:** a one-app profile such as Discord does not need ProxiFyre: Discord takes a proxy switch.
- **Done:** routing mode `app_proxy` for ByeDPI, SpoofDPI and tpws on every OS (the first per-app option on
  macOS). The service treats it as a local proxy; the GUI opens the app with `--proxy-server` when the user
  switches the profile on (`appproxy.rs`), the shortcut launcher does the same. Squirrel apps start through
  Update.exe. Apps are only opened from trusted places (DECISIONS #50). Editor: an "Application" section with one
  app and a warning when it does not look like Chromium/Electron. Strings translated (tr, ru, fa, ar).
- **Verified:** check.sh (fmt, clippy Linux + Windows target, tests incl. pending-open logic and the trust check);
  `cargo check` for macOS. On Linux under Xvfb: `dpimech --launch` started the profile and opened Chromium with
  `--proxy-server=socks5://127.0.0.1:1188`; Chromium's connections went to that port (the dev "ByeDPI" here is a
  stand-in relay). Editor screenshots with a Chromium and a non-Chromium app. The service rejects an empty app.
- **Not verified:** Windows (Discord via Update.exe, the trust check, voice) — needs a real Windows machine; the
  Squirrel path test runs in Windows CI. Switching the profile on from the window/tray (clicks do not reach the
  app under this Xvfb); the logic behind it is unit-tested.

### 2026-10-05 (43) — Simpler profile editor and settings
- **Done:** profile editor: name, (engine, routing), "Start with service", one "Keep it working" switch; the rest
  behind "Advanced settings", hidden in Easy mode. Settings: one sign-in switch (always starts in the tray; old
  entries rewritten once), detailed log moved to the Logs page, Shortcuts group only when there are shortcuts.
  Removed the unused placeholder page. New strings translated (tr, ru, fa, ar). DECISIONS #49.
- **Verified:** check.sh (fmt, clippy, tests); screenshots of the editor (closed and open advanced section),
  Settings and Logs under Xvfb (`DPIMECH_DEBUG_PAGE=settings` added for this).
- **Next:** "proxy flag" routing for Chromium/Electron apps such as Discord (no packet driver), DoH toggle.

### 2026-10-02 (42) — 0.3.1: Arch package on the release page, AUR on hold
- **Owner's note:** the AUR takes no new accounts, so `dpimech-bin` cannot be published there for now.
- **Done:** the release workflow attaches the Arch package it already builds and installs in a clean Arch
  (`dpimech-bin-<version>-1-x86_64.pkg.tar.zst`) to the release; READMEs (all five languages) and the site list
  it with `sudo pacman -U`. The AUR push stays in `tools/aur-publish.sh` for later (DECISIONS #48).
- **Verified:** dry run of the release workflow on the branch (the package is built, installed and uploaded as an
  artifact; attaching happens only on a real release).
- **0.3.1:** released so the Arch package the READMEs and the site point to exists; it also ships the
  libxkbcommon-x11 message (#18) and the release smoke tests.

### 2026-10-02 (41) — Arch smoke test: missing libxkbcommon-x11
- **Found by the smoke test:** the AppImage panics on a bare Arch without libxkbcommon-x11; bundling Ubuntu's copy
  segfaults there (DECISIONS #47). Reproduced and debugged in an Arch bootstrap chroot with gdb.
- **Done:** the GUI shows a translated "install libxkbcommon-x11" dialog instead; the smoke test checks it, then
  installs the library. The smoke script also starts the extracted AppImage when the AppImage fails.
- **Verified:** Arch chroot: without the library the dialog appears (screenshot) and the process waits for it;
  with the library the window runs 8 s without errors.

### 2026-10-02 (40) — Android package names in domains.json
- Done: `android_packages` for every app pack in `strategies/domains.json`, so the Android app can use this
  file instead of its own copy (DECISIONS #46).
- Verified how: `cargo test --workspace` (the embedded file still parses; the field is ignored here).
- Open/next: nothing on desktop.

### 2026-10-02 (39) — 0.3.0: Persian and Arabic, sites by country, "What's new"
- **Done:** site packs moved to `strategies/domains.json` and fetched from `main` (DECISIONS #43); new packs
  Telegram, WhatsApp, Facebook, Signal, Viber, LinkedIn, TikTok, SoundCloud, Imgur and independent media of Belarus
  and Egypt; country tags for TR, RU, IR, KZ, BY, EG (same ids as the Android app), the user's country first and
  preselected in the wizard and the Lab; chips wrap into rows. Persian and Arabic UI (all 306 strings),
  `README.fa.md` / `README.ar.md`, a "By country" section in every README. "What's new" dialog after an update
  from `changelog/<lang>.md` (DECISIONS #45); the release workflow uses the English notes as the release text.
- **Verified:** `cargo test` (country presets, locale → country, changelog parsing, catalogs complete), clippy,
  fmt. Screenshots under Xvfb: Lab in Persian with `fa_IR` (Iran's sites first and selected, rows wrap, Persian pack
  names), wizard in Arabic with `ar_EG` (Egyptian media first), the "What's new" dialog in Arabic after setting
  `last_version = "0.2.9"`. Arabic and Persian text shape and run right to left correctly; the layout itself is not
  mirrored (DECISIONS #44). Every new probe host answered HTTPS from here; hosts behind bot checks are not probes.
- **Open/next:** not tested on Windows yet (region from "Country or region", fonts for Arabic script in Segoe UI);
  the Android app's country work should use the same lists. At the smallest window (760 px) the chips wrap to the
  area, but the Lab's engine and strategy rows are wider than the page (already so before; a window manager keeps
  the window at the layout's minimum, Xvfb does not).

### 2026-10-01 (38b) — Priority 4 set; release smoke tests
- **Decided (owner):** Priority 4 in PLAN.md: smoke tests, AUR, remote domain packs, encrypted DNS, then
  self-repair or a troubleshooter; code signing once the owner applies to SignPath.
- **Done:** `tools/smoke-linux.sh` (install a package, `ldd` for missing libraries, start the service and ask it
  `hello`, run the GUI for 10 s under Xvfb; fail on exit, panic, missing library or "tray unavailable") and
  `tools/smoke-windows.ps1` (silent install, service running and answering, GUI alive, silent uninstall removes
  the service). release.yml runs them on Arch (AppImage, no appindicator/xdotool), Ubuntu 24.04 (.deb),
  Fedora (.rpm) and windows-latest; `publish` waits for them.
- **Done (AUR):** `packaging/aur` (PKGBUILD repackaging the release .deb, install hook = service-setup.sh like
  deb/rpm) and `tools/aur-publish.sh`; release.yml job `aur` builds and installs it in a clean Arch on every run
  and pushes it after a real release when `AUR_SSH_PRIVATE_KEY` is set (setup in RELEASING.md, owner's step).
- **Verified:** here: AppImage and .deb 0.2.8 pass; the published 0.2.7 AppImage with libxdo hidden fails with
  "libxdo.so.3 => not found" (the CachyOS report). The CI jobs themselves: see the dry run on the PR.

### 2026-10-01 (38) — 0.2.9: profile shortcuts bring up the tray
- **Owner's report:** opening a profile shortcut starts the profile and the app, but no main window or tray
  appears, so there is nothing to switch the profile off with.
- **Done:** the launcher starts `dpimech --minimized` (the main app, in the tray) when no main instance runs.
  `single::is_running()` checks without making a running instance show its window (Windows: OpenMutexW;
  Unix: connect without a byte). The main app is started from `$APPIMAGE`, not the launcher's AppImage mount,
  which goes away when the launcher exits ("Open DPIMech" on the error page had the same problem).
- **Verified (Linux, Xvfb):** shortcut with no main app: launcher window, then `dpimech --minimized` keeps
  running with no window; shortcut again: no second instance, window stays hidden. fmt, clippy (Linux +
  Windows), tests. Not run on Windows yet.
- **Owner's report:** right-click → "Create shortcut…" on a profile card did nothing (the editor button worked).
  Cause: every status event replaced the whole profile model, destroying the card whose menu was open; the
  menu's activation was lost and the click fell through to the new card (opens the editor). Reproduced under
  Xvfb by changing a profile's status while its menu was open.
- **Done:** `apply_profiles` updates rows in place when the same profiles are listed; `ProfileCard` resets its
  switch from `item.on` on every change (the reason for the old wholesale replacement).
- **Verified (Xvfb):** status change with the menu open, then "Create shortcut…" → dialog opens; switch on via
  click, off via the service → switch shows off; on/off clicks stay consistent.

### 2026-10-01 (37) — 0.2.8: AppImage starts without libxdo
- **Report (CachyOS, AppImage 0.2.7):** `error while loading shared libraries: libxdo.so.3`. The AppImage bundles
  no libraries, and tray-icon's default `libxdo` feature linked it (only for predefined Copy/Paste menu items,
  which the tray does not use).
- **Done:** tray-icon without default features (`gtk` only); libxdo dropped from rpm requires, Fedora spec, CI,
  release workflow and READMEs. The binary now needs only GTK3/glib/fontconfig. libayatana-appindicator is
  loaded at runtime and its binding panics when missing: the tray thread catches that, and without a tray
  closing the window quits and `--minimized` shows the window after 3 s instead of running invisibly.
  The AppImage bundles libayatana-appindicator3 + libayatana-indicator3, libayatana-ido3, libdbusmenu-glib/-gtk3
  (owner: the tray must always be there); the GUI loads them by path only when the system has none, so no
  LD_LIBRARY_PATH leaks into apps it starts. The tray-less fallback stays for systems where even that fails.
- **Verified (bundling):** with all five hidden from the system, the AppImage loads its own copies
  (/proc/<pid>/maps) and the tray comes up; with them installed it uses the system copies.
- **Verified:** built the AppImage, hid libxdo + appindicator from the system: window opens, close quits,
  `--minimized` shows the window; with the libraries back: close keeps it in the tray, `--minimized` stays hidden.
  `readelf -d`: no libxdo. fmt, clippy (Linux + Windows), tests.

### 2026-10-01 (36) — 0.2.7: Fedora build fixed, lockfile checked in CI
- **Problem:** COPR build 11060164 failed while making the source RPM: `cargo vendor --locked` refused the
  v0.2.6 tag, whose Cargo.lock still said 0.2.5 (the lockfile commit landed after PR #9 was merged and tagged).
- **Done:** version 0.2.7 (no app changes) so COPR builds a tag with a matching lockfile; CI runs clippy and
  tests with `--locked`, so a version bump without its Cargo.lock fails the pull request.
- **Verified:** `cargo vendor --locked` succeeds on this commit (the step that failed on COPR).
- **Next:** after the merge, check the COPR build for 0.2.7.

### 2026-10-01 (35) — Linux no longer "preview"
- **Done (owner's call: Linux works on their machines):** READMEs (en/tr/ru) and the site call Linux ready;
  the "only tested in a container" note and the "Upgrading from dpimngr 0.1.x" section are gone.
  macOS stays "early preview". The dpimngr migration code stays in the app.

### 2026-10-01 (34) — screenshots in the READMEs and on the site
- **Done:** four screenshots in `site/screenshots/` (Windows ones from the owner, Linux ones taken under Xvfb
  with a demo data dir), shown in README (en/tr/ru) under the status table and in a "Screenshots" section
  on the site. One copy: the READMEs link into `site/`, which is what Pages publishes.
- **Verified:** site rendered with Chromium at 1100 px and 375 px (no horizontal scroll).

### 2026-10-01 (33) — 0.2.6: shortcuts from older versions, driver update error
- **Owner's reports (Windows, 0.2.4/0.2.5):** Settings said "0" shortcuts while "Discord wDPI" was on the desktop
  (made with 0.2.1, before `shortcuts.toml` existed); the hint showed "(or  )" because the ⋯ glyph is not in
  the text font. Updating Windows Packet Filter from the Engines page failed with msiexec 1603, labelled
  "needs administrator rights?" (wrong: the service is SYSTEM), and the card then showed "Install" — the old
  driver was gone.
- **Done:** shortcuts are also found by scanning the desktop and menu folders (Windows known folders, so a
  OneDrive desktop counts; Linux desktop + applications; macOS Desktop + Applications) for ones whose command
  is `dpimech --launch <profile>`; they count, are replaced on recreate and removed with their profile.
  Hint text without the glyph. Driver install refused while per-app profiles run (ProxiFyre holds the
  driver); msiexec writes a verbose log to `<data>/logs/driver-install.log` and the error shows its first
  "Error NNNN." line; 1603 now says to restart Windows and press Install again.
- **Verified:** unit tests for reading the profile from .lnk/.desktop/.app commands and for the MSI log
  line; Windows cross clippy clean. Not verified on Windows yet: the scan, the driver reinstall.
- **Next (owner):** restart Windows, Engines → Windows Packet Filter → Install; per-app profiles need it.
### 2026-10-01 (33) — Landing page links to the Android version
- **Done:** `site/` gets a Desktop / Android switcher (same one on the Android page,
  <https://halilkhrmn.github.io/dpimech-android/>), an "On a phone?" note, an Android row in the platform
  table and a footer link. Android visitors get the main button pointed at the Android page.
- **Verified (container):** page rendered in Chromium at 1000 px and 390 px: no script errors, no sideways scroll.
- **Next:** the Android repository needs Pages set to "GitHub Actions" once, like this one.

### 2026-09-30 (32) — 0.2.5: standard strategies as a JSON file in the repository
- **Done:** the standard strategies moved from Rust tables to `strategies/default.json` (DECISIONS #42). The app
  embeds it and the service fetches the newest one from `main` with the daily update check and on "Update
  online lists" in the Lab; a file it cannot read (newer format, empty, blank entries) is ignored. The owner chose
  this over a separate strategy repository.
- **Verified (container):** service lists the 12 embedded ByeDPI strategies; a valid file in
  `<data>/strategies/default.json` replaces them (13, new one first); a file with an unknown format falls back
  to the embedded set; the daily check hits the raw URL (404 until this is merged). Unit tests: every engine
  has strategies, ByeDPI/tpws/SpoofDPI strategies pass the argument policy, bad files are rejected.
- **Next:** after the merge, the service log should say "standard strategies updated" only when the file on
  `main` differs from the stored copy.

### 2026-09-30 (31) — In-app update tested by the owner
- **Done:** PR #5 merged, v0.2.4 published (21:32 UTC).
- **Verified (owner):** in-app update from 0.2.3 to 0.2.4 on Windows worked ("Restart and update", silent
  installer run by the service).
- **Verified (owner):** Discord through ByeDPI works on the owner's Linux with 0.2.4.

### 2026-09-30 (30) — 0.2.4: stricter connection checks
- **Owner's report (Linux, 0.2.2):** Discord through ByeDPI stuck on start ("recv: Connection reset by peer")
  although the Lab had picked a strategy; zapret worked. Stricter checks, DECISIONS #41:
  a site counts as open only when its page starts loading (up to 64 KB read), not on response headers;
  the Lab gives its 5 best strategies 3 more rounds one at a time and only a strategy that never missed is
  "confirmed" (ranked first; the wizard warns when nothing was); a profile's sites are checked 4 s after
  start and a failure is logged at once with the sites that failed (card shows advice when most failed).
- **Verified (container):** real ByeDPI Lab, 8 strategies on discord.com + github.com: 5 candidates re-run,
  8/8 each, confirmed; profile with two unreachable check sites logged "only 1/3 site(s) open through ByeDPI
  — failed: …" 4 s after start. Unit tests for merging and candidate choice.
- **Note:** PR #4 was merged seconds before this was pushed, so 0.2.3 went out without it.

### 2026-09-30 (29) — 0.2.3: SpoofDPI, in-app updates, two fixes
- **Done:** SpoofDPI engine (DECISIONS #39) incl. relay option to connect by TLS name; in-app updates
  (DECISIONS #40); engine output stripped of terminal colour codes; Windows Security hint hidden off Windows
  (the owner saw it on Linux); fix: stopping and quickly starting a profile stopped the new run too (the old
  run's clean-up removed the new run's entry) — each run now has its own number.
- **Verified (container):** real SpoofDPI 1.5.4 as a local-proxy profile (traffic flows; its colour codes no
  longer reach the log), Strategy Lab ran its strategies (DoH is blocked in this sandbox, system DNS passed),
  quick stop+start keeps the profile running; update flow as 0.2.1 against the real v0.2.2 release: service
  downloaded `DPIMech-0.2.2-x86_64.AppImage`, SHA-256 equal to GitHub's digest, banner "DPIMech 0.2.2 is ready
  to install", "Restart and update" swapped the AppImage, the old window exited and exactly one new 0.2.2
  window started. Windows cross clippy clean; unit tests for SpoofDPI assets/policy/strategies, SOCKS
  requests by name, colour stripping.
- **Not verified:** the Windows silent install + relaunch (needs a real Windows and a newer release).
- **Owner's Discord log:** still from a pre-0.2.2 build (no "strategy:" / "best strategy" lines).

### 2026-09-30 (28) — Windows hand tests, plan brought up to date
- **Hand tests (owner, Windows 11):** profile shortcut works (profile on, then the app opens); tray right-click
  menu switches profiles on and off.
- **Decided:** macOS work beyond the foundation is on hold.
- **Docs:** PLAN.md — Priority 2 marked done with what it contains, Priority 3 turned into a list of
  candidates (Discord follow-up, SpoofDPI, strategy repo, self-update, macOS on hold), license settled.
- **Found:** SpoofDPI is in the engine model but has no package, so it cannot be installed or used.
- **Next:** Discord logs from 0.2.2; the owner picks Priority 3.

### 2026-09-30 (27) — Status after the switch to pull requests
- **Done:** PR #1 merged by the owner; the owner turned on the `main` ruleset and deleted the old `release`
  branch. Checklist brought up to date (shortcuts, diagnostics, releases and distribution, Linux items the
  owner's desktop has now covered).
- **Verified:** first push to `main` after the merge: Release ran only its `plan` job (0.2.2 already tagged, so
  builds and publish were skipped), Pages deployed the new landing page, CI green; ruleset `main` is active.
- **Hand tests so far:** Windows 11 — 0.2.1 installs and the service runs; Linux desktop — 0.2.1 installs
  and runs, ByeDPI downloads; Fedora COPR builds automatically on release.
- **Next:** Discord on Linux with 0.2.2's detailed log (DNS warning? which host resets?); profile shortcut
  on Windows; a first look on a Mac.

### 2026-09-30 (26) — PR-only main, releases on merge, landing page download box
- **Done:** Release workflow: a `plan` job publishes when `main` has an untagged version (or a tag is pushed),
  dry run via "Run workflow"; `release` / `release-check` branches removed. Landing page: marquee gone; a
  download box reads the newest release from the GitHub API and offers the file for the visitor's OS (plus
  "Other systems and versions"); the Windows/Linux/macOS cards link straight to the files; small flags
  (GB/TR/RU) next to the README languages. AGENTS.md: work on branches, PRs only.
- **Verified:** workflow YAML parses and jobs chain plan → builds → publish; page rendered in Chromium with
  Windows / macOS / Fedora / Linux / iPhone user agents against the live API (0.2.2): exe, dmg, COPR link,
  AppImage, generic button respectively.
- **Open → done:** the owner turned on the `main` ruleset and deleted the `release` branch (see (27)).

### 2026-09-30 (25) — 0.2.2: better logs, DNS check, shortcut housekeeping
- **Report (owner, Linux):** wizard set up Discord per-app with ByeDPI; engine logged "recv: Connection reset by
  peer" and Discord did not open. The routing worked (the reset comes from ByeDPI), but the log could not tell
  which host or why. Suspected cause in Turkey: DNS blocking (wrong address for Discord's names).
- **Done:** logs (DECISIONS #36): strategy/port on start, Lab baseline + best strategy + failed sites, routed
  processes and "no process matches", DNS vs 1.1.1.1 warning (`dnscheck.rs`), detailed log toggle with per-
  connection lines incl. SNI (`sni.rs`), engine handshake timeout (15 s) in the Linux relay; daily files
  opt-in, error snapshots automatic. Shortcuts (DECISIONS #37): dialog closes after Create, recreate
  replaces, profile delete removes, Settings → Remove all.
- **Verified (container):** detailed relay line `example.com (93.184.215.14:443): sent 597 B, received
  3222 B`; "now routed: curl (pid …)"; Lab lines (baseline 0/2, best 2/2 with strategy); DoH unreachable is
  reported in the detailed log; recreate removed an older differently named shortcut and left a foreign
  file alone; Remove all cleaned desktop file, icon and list; error snapshot contains the error line.
  Unit tests: SNI parser, DoH JSON, network comparison.
- **Next:** owner re-tests Discord with the detailed log on and sends the snapshot / DNS warning.

### 2026-09-30 (24) — 0.2.1: Windows service would not install
- **Bug (hand test on Windows 11):** after installing 0.2.0 over 0.1.x the service was never registered; "Install
  the service" asked for UAC and then nothing happened, so ISP detection and the engine list waited forever.
  Cause: the installer puts the files in `C:\Program Files\DPIMech`, `dpimech-service install` wants
  `C:\Program Files\dpimech` and compared the paths case-sensitively, so it tried to copy its own running exe
  onto itself and gave up after 20 tries (hidden window, no message).
- **Fixed:** same-file check via canonical paths (case-insensitive fallback); `install` writes
  `<data>/logs/install.log`; the GUI waits for the elevated installer (ShellExecuteEx / pkexec / osascript) and
  shows "installed" or the error from that log; update check and provider lookup no longer hang on
  "Checking…" / "Looking up…" without the service. Version 0.2.1.
- **Verified:** Windows cross clippy, Linux tests; hand test by the owner on Windows 11: 0.2.1 installs and
  the service runs.
- **Release chain verified:** pushing to `release` published v0.2.1 (all 7 files) and the COPR webhook started the
  Fedora build of 0.2.1 by itself (confirmed on COPR by the owner).
- **Hand test (owner, real Linux desktop):** 0.2.1 installed and ran without problems — the first test outside
  the development container.

### 2026-09-30 (23) — Releases without pushing tags
- **Done:** pushing to the `release` branch runs the release workflow, which creates the tag `v<version>`
  with the GitHub release (tag pushes are refused from cloud sessions); a version that already has a tag is
  refused. Tags pushed by hand still work. Published 0.2.0 this way.
- **Verified:** the run on `release` built all three systems and published v0.2.0 with every file; only the
  COPR webhook step failed (curl exit 3: malformed URL in the secret). Now `tools/copr-webhook.sh` trims
  whitespace, rejects placeholders / non-COPR URLs with a clear message and reports COPR's HTTP answer; the
  release step no longer fails the run; `copr.yml` runs it by hand to test the secret.
- **COPR:** the project was created as `halilkahraman/DPIMech` (COPR names are case-sensitive): all install
  commands and links use that name; the webhook is the *custom* one (`/webhooks/custom/…/<package>/`), not
  the GitHub one.
- **Also:** four Python wheels (47 MB) had been committed by mistake (a `pip download` in the repo root);
  removed from the whole history before the release, `*.whl` ignored.

### 2026-09-30 (22) — Fedora COPR
- **Done:** `packaging/fedora/dpimech.spec` (from source, vendored crates, service in /usr/libexec),
  `packaging/fedora/make-srpm.sh` + `.copr/Makefile` (COPR make_srpm, newest v* tag), release workflow
  triggers COPR via the `COPR_WEBHOOK_URL` secret, `docs/RELEASING.md` (release steps + one-time COPR setup),
  Fedora install instructions in the READMEs and on the landing page; GUI recognises /usr/libexec service.
  Commit author on the new repo fixed to the GitHub identity (noreply address) so commits link to the account.
- **Verified:** `make-srpm.sh` built `dpimech-0.2.0-1.src.rpm` (124 MB) in the container; `rpmbuild --rebuild`
  of it compiled everything offline from the vendored crates and produced `dpimech-0.2.0-1.x86_64.rpm` with the
  expected files (service in /usr/libexec, unit ExecStart pointing there, %post runs service-setup.sh). The
  container is Ubuntu, so Fedora's systemd macros were stubbed and BuildRequires not checked.
- **Open:** create the COPR project/package and the webhook secret (docs/RELEASING.md); first COPR build on
  real Fedora chroots; install test on Fedora (SELinux enforcing).

### 2026-09-30 (21) — Repo moved to halilkhrmn/dpimech
- **Done:** every link, `APP_REPO` (update check, issue links), installer, landing page and Cargo metadata point at
  `github.com/halilkhrmn/dpimech`. The new repo starts fresh: one commit with the 0.2.0 tree on top of its
  initial LICENSE commit (same GPL-3 text); the old history stays in the old repo.
- **Note:** 0.1.x installs look for updates in the old repo; once it is deleted they will not see new versions
  (a GitHub rename would have kept a redirect).
- **Open:** enable Pages (Settings → Pages → Source: GitHub Actions) and push tag `v0.2.0` from a local clone.

### 2026-09-30 (20) — Profile shortcuts
- **Done:** profile card ⋯ button + right-click menu (Edit, Create shortcut…), "Create shortcut…" in the editor;
  dialog with name, "then open" app, desktop / menu choice and a live icon preview (logo + app icon top-right);
  `dpimech --launch` progress window (DECISIONS #34); tr/ru translations.
- **Verified (Linux, Xvfb + dev service):** dialog found the apps and composed the icon from a hicolor theme icon;
  Create wrote both .desktop files with correct Exec quoting; running the shortcut started a stopped tpws
  profile, opened the app and closed with "tpws test is on"; unknown profile shows the error with
  "Open DPIMech"; right click and ⋯ open the menu, left click still opens the editor. Unit tests for icon
  composition, ICO/ICNS headers, Exec quoting, user-dirs parsing and argument parsing.
- **Not verified:** Windows .lnk creation and icon (PowerShell, PrivateExtractIconsW) and the macOS bundle —
  need hand tests on those systems.

### 2026-09-30 (19) — Licence and landing page
- **Done:** GPL-3.0-or-later (`LICENSE`, manifests, rpm/deb, installer ships LICENSE.txt, About line; DECISIONS #33);
  `site/index.html` landing page (deliberately 2000s look) deployed by `.github/workflows/pages.yml`.
- **Verified:** page rendered in Chromium at 1100 px and as a 375 px phone (no horizontal scroll); release dry run
  on `release-check` green on Windows, Linux and macOS after adding job timeouts.
- **Open:** enable Pages once (Settings → Pages → Source: GitHub Actions); push tag `v0.2.0` from a local clone
  (tag pushes are refused from the cloud session).

### 2026-09-30 (18) — v0.2.0
- **Done:** pinned `tray-icon` 0.24 (0.25 pulled a second `muda` next to Slint's and the macOS LTO link failed); version 0.2.0 in `Cargo.toml` and the installer; tag `v0.2.0`.
- **Verified:** release dry run on `release-check` built the Windows installer, the Linux deb/rpm/AppImage and the macOS .dmg.
- **Open:** hand tests on real Windows / Linux / macOS machines; licence choice (rpm has a placeholder); update `APP_REPO` after the repo rename.

### 2026-09-30 (17) — macOS foundation
- **Done:** `launchd.rs`, macOS socket path, zapret tpws package for macOS, wizard offers only what the OS supports (macOS: proxy via tpws), GUI macOS pieces (tray timing, LaunchAgent, notifications, admin prompt, folders, language), app/dmg build script, CI + release jobs.
- **Verified:** `cargo clippy --workspace --all-targets --target aarch64-apple-darwin -D warnings` clean in the Linux container (type-check only, no linking); Linux build and tests unchanged. The macOS CI job is the first real build.
- **Not verified:** anything at runtime on a Mac.

### 2026-09-30 (16) — Turkish and Russian
- **Done:** Slint bundled translations (`lang/<lang>/LC_MESSAGES/dpimech-gui.po`, no default context) plus `i18n.rs` for text built in Rust (status lines, wizard, Lab, notifications, tray, dialogs) reading the same catalogs; `trf!` with `{}` / `{n}` placeholders; `tools/i18n.py` extracts and merges; Settings → Language (Automatic / English / Türkçe / Русский) applies immediately and is saved; system language from `LANG`/`LC_*` or the Windows locale. Fixed while testing: the .po parser dropped a trailing escaped quote. Wizard "done" text no longer says "with Windows" on Linux.
- **Verified:** tests (placeholders equal in every entry, EXTRA_TEXTS translated, parser); GUI under `LANG=tr_TR.UTF-8` fully Turkish incl. Rust-built status ("Çalışıyor · az önce", "Uygulama bazlı"); switching to Русский in Settings changed the running window and saved `language = "ru"`; Russian sidebar label shortened and nav labels elide.
- **Not verified:** Windows locale detection (registry `LocaleName`), right-to-left or other languages.

### 2026-09-30 (15) — Linux per-app routing and tpws for the whole computer
- **Done:** `perapp_linux.rs`: apps (matched by executable name / comm) are moved into `dpimech/app-<port>` cgroups; an nftables `nat output` table sends their TCP to a relay in the service, which reads `SO_ORIGINAL_DST` and connects through the engine's SOCKS port. tpws "whole computer" = the same relay for all TCP to the strategy's ports, excluding the service's own cgroup (outside systemd the service moves itself and its engines into `dpimech/service`). Private/loopback addresses never redirected; TCP only. Supervisor: `engine_port` (fixed 10880 for a whole-computer proxy), `is_routed`, `takes_all_traffic`. Strategy Lab runs any proxy engine in parallel; tpws standard set (8). GUI: Linux app discovery (.desktop incl. Flatpak/Snap + running processes), wizard offers "only some apps" on Linux (needs only ByeDPI).
- **Verified (container, cgroup v2 hybrid, real nft NAT, SOCKS5 stand-in that really connects):** a process named `curl` moved into `dpimech/app-18090` and its connection reached the engine (`CONNECT 93.184.215.14:80`) with the reply coming back; a `wget` next to it stayed direct; tpws whole computer: `wget` went through the engine and back without looping; nfqws refused while tpws whole computer runs; tables and cgroups removed on stop. Lab with tpws: 4 strategies in parallel, 1/1 each. Picker lists .desktop apps and running processes; wizard shows "Only in some apps" with Discord suggested.
- **Not verified:** a real desktop with systemd (cgroup of a user session app, Flatpak apps), IPv6 path (no ::1 in the container), real tpws/ByeDPI binaries.

### 2026-09-30 (14) — Problem reports, Linux packages, Defender check mark
- **Done:** "Report a problem" (`report.rs`, `ui/report.slint`; Settings, wizard failure, tray) → prefilled GitHub issue or e-mail to the support address with the saved full report (DECISIONS #30). Linux packages: `.deb`/`.rpm` metadata in `crates/gui/Cargo.toml`, `packaging/linux/`, `dpimech-service unit`, AppImage-aware service install and autostart, `tools/build-linux-packages.sh`; release workflow builds Windows + Linux and publishes one SHA256SUMS; CI now also runs on Ubuntu 22.04. Windows Security exclusion: green check, then after 5 s the whole yellow hint fades away; the hint is not shown at all when the service reports the exclusion already exists (`DefenderStatus`, asked from Get-MpPreference, so a removed exclusion brings it back); errors stay, button disabled while working.
- **Verified:** report dialog with a typed note → GitHub URL (2 233 chars, note as title) and mailto (1 633 chars) decoded, full report file carries the note; `.deb` installed with apt in the container (old `/etc` unit + `/usr/local/lib/dpimech` removed), removed (data kept) and purged (data gone); `.rpm` contents, requires and scriptlets inspected; AppImage built and started (APPIMAGE/APPDIR set); Defender hint: check mark at 1 s, whole hint gone at 6 s and the engine list moved up (success path forced on Linux for the screenshots, then reverted). `DefenderStatus` on Windows not run yet. All checks pass (fmt, clippy for Linux and the Windows target, tests).
- **Not verified:** rpm install on Fedora, packages on a real desktop with systemd, pkexec from the AppImage, a real release run.
- **Open:** project licence (rpm carries `LicenseRef-not-yet-chosen`); Priority 2 details.

### 2026-09-30 (13) — Priority 1: polish, logs, About, warnings, README
- **Done:** embedded Fluent SVG icons (the Windows 11 icon font was missing on Windows 10/Linux); pointer cursor, refresh icon on cards, "avg." latency, last check in the editor; wizard one-bar progress in % with a live log panel, clearer failures (✕ on the failed step, advice per mode, real cause when every setting failed the same way); daily log files written by the GUI (`logfile.rs`, 14 days, folder in Settings); About ("not a VPN", source/issue links) and Thanks (+ Made with Slint); service-side scan for other DPI tools (`foreign.rs`, `ForeignTools` request) with a GUI banner and a profile-log warning; anti-cheat note (Windows) in the wizard and editor; READMEs rewritten per OS in three languages; priority list in PLAN.md.
- **Verified (Linux, Xvfb, stand-in engines):** screenshots of sidebar icons, card refresh button, editor "Last check: 0/1 sites answered", wizard 90 % with log panel and "The engine could not run on this computer: this kernel cannot queue packets…", Settings log folder and About/Thanks; log file `dpimech-2026-09-30.log` written; foreign scan: a compiled `tpws` in /tmp reported, the same binary under `<data>/engines` ignored, and a leftover `dpimngr-service` from an earlier test was found for real; anti-cheat note rendered (forced on for the screenshot). fmt/clippy/tests clean on Linux and for the Windows target.
- **Not verified:** everything Windows-only at runtime (Toolhelp scan as SYSTEM, notifications, installer migration).
- **Release note:** bump `version` in Cargo.toml before tagging (the `v0.1.2` run failed on the tag/version check).
- **Next:** Priority 2 (shortcuts and quick launch) once its details are written down; a Windows test pass of the rename migration; Linux per-app routing.

### 2026-09-30 (12) — New logo, rename to DPIMech with migration
- **Done:** octopus logo in the UI (window, sidebar, top bar, wizard) and in the tray with a status dot; installer icon; `ikon.jpg` removed. Renamed everything user- or OS-visible to DPIMech/`dpimech` (crates `dpimech-*`, env `DPIMECH_*`); migration in `install` (service `migrate.rs`, `winsvc.rs`, `systemd.rs`), GUI prefs/autostart migration, installer `[InstallDelete]` + `UsePreviousAppDir=no` (DECISIONS #28). Fixed: GUI prefs were not saved on Linux without `$XDG_CONFIG_HOME`; Linux notifications/autostart now have an icon (`~/.local/share/icons/hicolor/256x256/apps/dpimech.png`).
- **Verified:** Linux `install` over a fake 0.1.x install (old unit, binary, `/var/lib/dpimngr` with a profile and a user-owned file) → old service disabled and removed, data moved and re-owned by root, new unit enabled; a second `install` only upgrades. GUI with old prefs (`onboarded = true`) and an old `dpimngr.desktop --minimized` → no first-run question, `dpimech.desktop` with `--minimized`, "DPIMech" and the logo shown. Workspace fmt/clippy/tests clean on Linux; service and GUI clippy clean for the Windows target.
- **Not verified:** the Windows upgrade path (old service removal, ProgramData move, Inno `[InstallDelete]`) — needs a Windows machine with 0.1.0 installed.
- **Release note:** the `v0.1.2` release run failed because the tag did not match `Cargo.toml` (0.1.0); bump the version before tagging.
- **Noticed:** sidebar icons render as garbage on Linux (Windows icon font).

### 2026-09-30 (11) — GUI on Linux
- **Done:** `tray.rs` GTK thread (gtk::init + main loop there, profile lists sent over a channel; a missing tray no longer blocks the window), `single.rs` Unix socket, `autostart.rs` XDG entry with spec-compliant `Exec` quoting, `notify.rs` via `notify-send`, `prefs.rs` `pkexec dpimngr-service install`, `open_url` (explorer / open / xdg-open), wizard offers only what the OS supports.
- **Verified (Xvfb, fake engines):** before the fix the GUI panicked in GTK menu creation on Linux; now it opens, the wizard shows "The whole computer" (default) and "proxy" only; a second launch exits in 0.05 s and the first stays alone; clippy `-D warnings` clean for the GUI on Linux.
- **Not verified:** tray icon and notifications in a real desktop session (no D-Bus session in the container).

### 2026-09-30 (10) — zapret on Linux: nfqws + nftables, tpws proxy
- **Done:** `EngineKind::intercepts_packets` (WinDivert or NFQUEUE, one at a time), zapret package on Linux (`extract_rules(os, arch)`, `nfqws` main binary, `Packages::engine_path`, exec bits for the package's engines), argpolicy split into `ZAPRET_COMMON` + `WINWS_FILTERS` / `NFQWS_ONLY`, new `TPWS` table, `nfqueue.rs` (ruleset from the strategy's ports, guard removes the table), `launch::engine_rules` used by profiles and the Lab, `catalog::adapt_args` for nfqws. Linux routing modes trimmed to what works today (ByeDPI/tpws: local proxy; nfqws: system-wide).
- **Verified:** tests (argpolicy nfqws/tpws, port parsing refuses anything but ports, nfqws strategy adaptation, exec bits); clippy clean for Linux and for the Windows target (`cargo check`/`clippy --target x86_64-pc-windows-gnu` with a stub `windres`). Live with stand-in binaries: tpws profile launched as `--bind-addr=127.0.0.1 --port=18081 --socks <strategy>` and passed the SOCKS probe for 50 s without restarts; nfqws profile wrote the hostlist, failed cleanly with "this kernel cannot queue packets…" (no `nft_queue` here) and left no table; `--qnum` and per-app tpws refused on save.
- **Open:** a real Linux box with GitHub access: install zapret, check `nfqws --help`/`tpws --help` against the tables, run the nfqws Lab.
- **Next:** GUI on Linux (tray needs GTK; Win32-only modules), then per-app routing.

### 2026-09-30 (9) — Phase 6 start: Linux service foundation
- **Done:** `job::contain` (PR_SET_PDEATHSIG, applied in `launch::build`), Unix socket mode 0666 + refuse to steal a live socket, `systemd.rs` (install/uninstall/service, hardened unit), `acl.rs` Unix hardening, SIGTERM shutdown, tar.gz extraction with safe modes, `find_binary` accepts `ciadpi-x86_64`. Fixed the `defender.rs` unused-import warning on non-Windows.
- **Verified (Linux container, root, no systemd, no GitHub):**
  - Tests: tar keeps 0755 / drops setuid, skips symlinks, rejects `../`, applies extract rules; unit file quoting. clippy clean.
  - Live with a Python stand-in for ciadpi: profile started over the socket (`-i 127.0.0.1 -p 18080 -c 4096 -s 1`); `kill -9` of the service → engine gone; SIGTERM → engine stopped and logged; second service instance → "another service is already listening".
  - `install` with a stand-in `systemctl`: binary 755 root, unit 644, stop → daemon-reload → enable → restart; data dir with a uid-1000 file, a 4777 file and a symlink to `/etc/shadow` → all root:root, 755/644, link removed. `uninstall` removes unit and binary.
- **Not done:** real downloads (GitHub blocked by the container's network policy), real systemd.
- **Next:** check ByeDPI's Linux asset/binary names on a machine with GitHub; zapret nfqws/tpws + nftables; then the GUI on Linux.

### 2026-09-30 (8) — Connection monitor, installer, releases, full test pass
- **Done:** connection monitor (`health.rs` monitor, `MonitorHistory`, `Restart::Slow`), notifications (`notify.rs`, own AppUserModelID `dpimngr.app`), tray colours, app icon (`tools/make_icon.py` → `crates/gui/assets`), installer (`installer/dpimngr.iss`), CI + release workflows, app update check, Defender exclusion endpoint, single-instance GUI (`single.rs`). READMEs now point to the installer and the wizard.
- **Verified:**
  - Monitor: healthy profile reported ~235–323 ms, learned "usual" after 2 checks; broken profile (no strategy) → 0/2 sites → confirmed after 30 s → restart ×2 → paused with "run the Strategy Lab" advice. Cards show latency / warning, "Check now" works, toasts "is slow" / "was restarted" shown, and they appear under "dpimngr" (Action Center history for `dpimngr.app`).
  - Installer (silent, elevated): service installed from Program Files, autostart profile started; killing the service ended the engine (job object) and SCM restarted the service within 12 s, which restarted the autostart profile.
  - Wizard "whole computer" on the installed build: ~70 s, winws profile 8/8 (166 ms), discord.com 200 directly.
  - Ctrl+Alt+D stops both running profiles and restores them.
  - Lab cancel: cancelled after 9/73, the four lab engines were killed immediately.
  - App update check: "You have the latest version (0.1.0)" (no public release yet).
  - Found and fixed: two GUI instances could run at once (two tray icons) → single-instance guard; second launch exits with 0.
- **Not done:** tray right-click menu (user was using the app), driver upgrade and Defender exclusion (skipped on request).
- **Next:** v0.1.0 release via tag; then Phase 6 (Linux) or more UX items from the suggestions list.

### 2026-09-30 (7) — Elevated verification, Easy mode layout, history cleanup
- **Done:** Easy mode has no sidebar (slim top bar + settings button); "Quick setup" (wizard) always next to "New profile". Lab names made unique when a source repeats a name. Remote history replaced with the rewritten local one (`--force-with-lease`, same content, no attribution trailers); `main` is in sync with `origin/main`.
- **Verified with the upgraded SYSTEM service:**
  - zapret v72.13 (Windows binaries + 31 fake payloads only) and GoodbyeDPI 0.2.2 (pinned hash) installed.
  - winws profile: hostlist loaded, WinDivert started, unrelated sites untouched. The first standard strategy was reset by Superonline's DPI (curl 35) — exactly what the Lab is for.
  - winws Lab (Superonline, Discord): baseline 3/8; **★ SuperOnline preset 8/8** (173 ms) and standard "fake + multisplit (md5sig)" 8/8; Türk Telekom/Vodafone presets 3/8 — the ISP match mattered.
  - GoodbyeDPI Lab: 8 of 32 strategies 8/8 (best "Alternatif 15", 168 ms; standard "-5" 172 ms).
  - Real profiles with the winners: discord.com 200 directly through winws (0.28 s) and GoodbyeDPI (0.25 s). Test profiles removed, no engines left running.
- **Next:** Phase 5 — single installer (GUI + service, Start menu shortcut, uninstall), update notifications/self-update, Defender guidance; translations (tr, ru).

### 2026-09-30 (6) — Setup wizard + Easy mode
- **Done:** `wizard.slint` + `wizard.rs` (event-driven state machine fed by package updates, strategy lists, Lab events and a new `SaveAndStart` command), `prefs.rs` (GUI prefs, elevated service install), Easy mode sidebar/dashboard/settings.
- **Verified (dev service, temp APPDATA so the real prefs were untouched):** welcome → "Just make it work" → Discord → only apps (Discord suggested automatically) → provider detected → Start: engines already present, Lab ran, best strategy picked, profile "Discord" saved and started on port 1081 (1080 was taken) in ~35 s; "All set!" reported 8/8, 169 ms. The test profile was deleted afterwards.
- **Next:** the elevated batch (upgrade the installed service; zapret/GoodbyeDPI profiles, Lab and the wizard's "whole computer" path); then Phase 5 (installer bundling GUI + service, update notifications).

### 2026-09-30 (5) — Phase 3 + Strategy Lab, repo docs
- **Done:** zapret/GoodbyeDPI packages and policies, system-wide domain lists, `launch.rs` shared by profiles and the Lab, Strategy Lab (service `lab.rs`, GUI `lab.slint`/`labui.rs`), ISP detection, online lists with honest labels, pack probes, `DPIMNGR_PIPE` for dev next to the installed service. README in English/Turkish/Russian, CONTRIBUTING.md; `CLAUDE.md` untracked (kept locally, ignored).
- **Verified (dev service, unelevated):** ISP detected as Superonline AS34984 TR; 72 ByeDPI strategies (12 standard + 60 community); baseline 3/8 Discord probes, 25 strategies 8/8 (fastest ~171 ms), run takes ~40 s; "Use" opens a prefilled per-app profile. Argument policy tests for all three engines pass.
- **Not verified yet:** anything that needs admin (winws/GoodbyeDPI profiles and Lab runs) — the UAC prompt for upgrading the installed service was cancelled; the installed service is still the previous build.
- **Next:** one elevated session: upgrade service, install zapret + GoodbyeDPI, run a winws and a GoodbyeDPI profile and a Lab run for each; then Phase 4b (wizard + Easy mode).

### 2026-09-30 (4) — Daily-driver readiness: real service, security, autostart
- **Done:**
  - `core::argpolicy`: ByeDPI option table parsed like getopt (unique long prefixes, `--opt=value`, clustered short flags). Blocks `--cache-dump <path>` (file write as SYSTEM), file forms of `-H/-j/-l` outside `<data>/lists` (arbitrary file read, fake-data would even send the file to the network), `-i/-p` (would expose the proxy on the LAN), unknown options and stray arguments. Checked on save and again at launch.
  - `acl.rs`: `takeown /A /R` + `icacls` with SIDs → SYSTEM/Admins full, Users RX, OWNER RIGHTS limited to read-control, inheritance from ProgramData removed, children reset. Applied at install and on every service start.
  - `install` copies the service to `C:\Program Files\dpimngr`, stops/upgrades an existing service, sets recovery (restart after 5 s ×3).
  - `firewall.rs`: inbound allow rule for the installed `ProxiFyre.exe`, rewritten when the path changes, removed with the package.
  - GUI Settings → Startup: "Start dpimngr when I sign in" / "Start minimized to the tray" (HKCU Run, `--minimized` keeps the window hidden).
- **Verified:**
  - Elevated `install` (UAC) → service Running/Automatic from Program Files; `icacls` shows the intended ACL; as the normal user, creating a file or folder in `C:\ProgramData\dpimngr` → access denied; unelevated IPC `hello` to the SYSTEM service works.
  - Engines installed into ProgramData by the service; per-app profile for `curl` under SYSTEM: first attempt timed out. Root cause: no firewall rule for the new ProxiFyre path and session 0 cannot show the allow prompt (rules existed only for paths the user had approved interactively). After adding `firewall.rs` and upgrading: `example.com` 200, `discord.com` 200 through the SYSTEM ProxiFyre.
  - Autostart toggles via UI Automation wrote/removed the Run value correctly (restored afterwards); `--minimized` launch keeps the main window hidden.
  - argpolicy unit tests (allowed strategies, dangerous forms incl. prefixes/clusters/`..` escape).
- **State left behind:** the real service is installed and running (ByeDPI + ProxiFyre installed in ProgramData, no profiles). The dev service is stopped (same pipe name).
- **Next:** Phase 3 (zapret winws / GoodbyeDPI system-wide) or Phase 4 (Strategy Lab). Packaging (single installer for GUI + service) is part of Phase 5.

### 2026-09-30 (3) — Engine watchdog (fix for Discord ping spikes)
- **Done:**
  - `Profile.reliability { auto_restart (default on), restart_every_hours }`, `Routing::PerApp.tcp_only`, `ProfileStatus::Running.restarts` (all `serde(default)`, old configs load unchanged).
  - `run_process` is now a restart loop: crash → restart with 1 s, 2 s, … backoff, give up after 5 crashes in 5 min; stall → kill + respawn; scheduled restart. ProxiFyre is not touched on restart (same port).
  - `health.rs`: every 20 s a SOCKS5 greeting to the engine port; 2 failures in a row → restart. 30 s grace after each start.
  - Engine output: identical lines are collapsed ("previous line repeated N×"); `pool is full` is also treated as a stall signal.
  - ByeDPI gets `-c 4096` unless the user sets `-c`/`--max-conn`.
  - Editor "Reliability" section; card shows "· N auto-restarts".
- **Verified:**
  - ciadpi command lines: user profile without `-c` → `... -p 1080 -c 4096`; test profile with `-c 8` kept as is.
  - Stall reproduced with `-c 8` + 20 slow concurrent downloads: health probe failed twice (`os error 10053`, ciadpi closes accepted sockets when full) → engine restarted after 28 s, new PID, `restarts=1`; afterwards `example.com` through the proxy → 200.
  - Found why log-based detection alone is unreliable: ciadpi's stderr is block-buffered (4 KB) when piped. Running it directly with a tiny pool and killing it produced 0 bytes of stderr; the user's ByeDPI Manager log shows the same 4 KB bursts ending in a truncated `pool is f`.
  - `cargo clippy --all-targets` clean; tests pass (arg splitter, versions, assets, `-c` detection).
- **Noticed:** the user's "test1" profile has empty strategy arguments, so it proxies without bypassing (Discord fails); needs e.g. `-r 1+s`.
- **Next:** elevated Windows service install test, Start with Windows, argument allowlist; then Phase 3 (zapret winws / GoodbyeDPI) or Phase 4 (Strategy Lab) depending on the user's priority.

### 2026-09-30 (2) — Phase 2: packages, per-app routing, picker, tray
- **Done:** `core::packages` catalog; service `packages.rs` (GitHub API, streamed download, digest check, zip-slip-safe extract, `installed.json`, keep previous version), `perapp.rs` (ProxiFyre router), `job.rs` (job object); GUI Engines page, app picker (`apps.rs`, `picker.rs`), tray profile toggles, hotkey, local-time logs, accessibility labels.
- **Verified:**
  - Installed ByeDPI v0.17.3 and ProxiFyre v2.6.1 over IPC; SHA-256 matched GitHub digests; driver 3.6.1.1 detected, v3.6.2 flagged as update.
  - Per-app profile routing `curl`: curl's TLS connection seen on ciadpi (`Get-NetTCPConnection`), `curl https://discord.com` → 200, while unrouted PowerShell timed out (Discord is DPI-blocked here) → routing is selective.
  - Toggled the profile from the GUI via UI Automation (`tools/uia.ps1`): ciadpi + ProxiFyre start, card shows Running; toggling off stops both.
  - Hard-killing the service now kills ciadpi and ProxiFyre (job object). Before the fix they were orphaned.
  - Remove guard: "ByeDPI is in use by: test1 — stop those profiles first".
  - Release: GUI 34 MB working set with the icon cache warm, service 20 MB; exes 12.6 MB / 2.9 MB.
- **Diagnosed user issue** (`bdmanager_27-09-2026.log`, ByeDPI Manager): every few hours Discord ping jumps to ~5000 ms until ByeDPI is restarted. The log shows a burst of `recv: 10054` (connection resets) followed by hundreds of `add_event: pool is full`. That message comes from ciadpi's `conev.c` when its event pool reaches `--max-conn` (default 512 events ≈ 256 proxied connections). New connections then stall until restart. Cause is ciadpi's connection limit plus dead connections piling up, not ByeDPI Manager.
- **Next (planned fix for the above):**
  1. Default `-c/--max-conn` to a higher value (e.g. 4096) for ByeDPI profiles, overridable.
  2. Watchdog in the supervisor: detect `pool is full` in engine output (and optionally a periodic SOCKS probe with latency threshold) → auto-restart only the engine (ProxiFyre keeps pointing at the same port, so the gap is sub-second). Rate-limit restarts and log them.
  3. Optional per-profile scheduled restart (every N hours) and a "TCP only" option for per-app routing to keep UDP flows out of ciadpi.
  4. Then: elevated service install test, Start-with-Windows, argument allowlist.
- **Dev notes:** `DPIMNGR_DEBUG_PAGE=engines|logs|editor|picker` (+ `DPIMNGR_DEBUG_PROFILE=<id>`) opens the debug GUI on a page for screenshots. `tools/ipc.ps1` sends raw IPC requests; `tools/uia.ps1` clicks/toggles via UI Automation.

### 2026-09-30 — Phase 1 scaffolding
- Installed Rust 1.98.1 (rustup) and VS 2022 C++ Build Tools via winget.
- Built the workspace: `core` (model, config, paths, IPC), `service` (supervisor, pipe server, Windows service glue), `gui` (Slint Fluent UI, tray).
- **Verified:**
  - Started the service with `.dev-data`, drove it over the named pipe from PowerShell: `hello` → `start_profile` → ByeDPI (`ciadpi.exe -i 127.0.0.1 -p 1090 -r 1+s`) listening; `curl --socks5-hostname 127.0.0.1:1090 https://discord.com` → HTTP 200 in 0.36 s; `stop_profile` → engine exits, status/log events are pushed.
  - GUI connects to the service and shows the profile card; screenshots checked.
  - Memory: GUI 26 MB working set (release, software renderer); service ~13 MB.
  - `cargo test -p dpimngr-core` passes (arg splitter).
- **Not yet verified:** toggling from the GUI and the profile editor save flow by clicking (only via IPC); Windows service install; tray behaviour.
- **Next:** test the service install elevated, then Phase 2 (engine downloader + ProxiFyre per-app routing).
