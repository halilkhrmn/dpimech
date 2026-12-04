//! Built-in domain packs and strategy packs.
//!
//! Strategy arguments may use placeholders that the service resolves at launch:
//! - `{hostlist}` – a hosts file generated from the profile's (or the test's) domains
//! - `{fake}`     – zapret's bundled fake-payload folder
//! - `{lists}`    – DPIMech's lists folder
//! - `{sni}`      – a harmless SNI for ByeDPI fake packets

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::model::EngineKind;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomainPack {
    pub id: String,
    pub name: String,
    /// Everything the engine should act on (goes into the hostlist).
    pub domains: Vec<String>,
    /// Hosts the Strategy Lab and the connection check request. Each must answer HTTPS on `/`:
    /// apex domains without an A record (e.g. `discordapp.net`) would fail regardless of the
    /// strategy and make every result look worse.
    pub probes: Vec<String>,
    /// ISO codes of the countries where the site is widely reported blocked; `*` = offered first
    /// everywhere. The wizard preselects a country's packs and every list shows them first.
    #[serde(default)]
    pub countries: Vec<String>,
    /// `name` in other languages, by language code ("fa", "ar", …); brand names need none.
    #[serde(default)]
    pub names: std::collections::BTreeMap<String, String>,
}

impl DomainPack {
    pub fn display_name(&self, lang: &str) -> &str {
        self.names.get(lang).map_or(&self.name, String::as_str)
    }
}

/// The sites offered by the wizard, the Lab and the editor, from `strategies/domains.json`. Like
/// the strategies, the service fetches the file from `main` ([`DOMAINS_URL`]) so a new blocked
/// site reaches users without a release; this copy is the fallback.
pub const EMBEDDED_DOMAINS: &str = include_str!("../../../strategies/domains.json");
pub const DOMAINS_URL: &str =
    "https://raw.githubusercontent.com/halilkhrmn/dpimech/main/strategies/domains.json";
const DOMAINS_FORMAT: u32 = 1;

#[derive(Deserialize)]
struct DomainFile {
    format: u32,
    packs: Vec<DomainPack>,
}

/// Parses and checks a domain pack file. The domains end up in engine hostlists and in requests
/// the service makes, so each must be a plain host name.
pub fn parse_domain_packs(text: &str) -> anyhow::Result<Vec<DomainPack>> {
    let file: DomainFile = serde_json::from_str(text)?;
    if file.format != DOMAINS_FORMAT {
        anyhow::bail!("unsupported domain pack format {}", file.format);
    }
    if file.packs.is_empty() || file.packs.len() > 100 {
        anyhow::bail!("{} domain packs", file.packs.len());
    }
    let mut ids = std::collections::HashSet::new();
    for pack in &file.packs {
        let id_ok = !pack.id.is_empty()
            && pack.id.len() <= 40
            && pack
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !id_ok || !ids.insert(pack.id.as_str()) {
            anyhow::bail!("bad or repeated pack id \"{}\"", pack.id);
        }
        if std::iter::once(&pack.name)
            .chain(pack.names.values())
            .any(|n| n.trim().is_empty() || n.len() > 120)
        {
            anyhow::bail!("{}: bad name", pack.id);
        }
        if pack.domains.is_empty() || pack.probes.is_empty() {
            anyhow::bail!("{}: needs domains and probes", pack.id);
        }
        if pack.domains.len() > 200 || pack.probes.len() > 20 {
            anyhow::bail!("{}: too many domains", pack.id);
        }
        if let Some(bad) = pack.countries.iter().find(|c| {
            c.as_str() != "*" && !(c.len() == 2 && c.bytes().all(|b| b.is_ascii_uppercase()))
        }) {
            anyhow::bail!("{}: \"{bad}\" is not a country code", pack.id);
        }
        if let Some(bad) = pack
            .domains
            .iter()
            .chain(&pack.probes)
            .find(|d| !is_host_name(d))
        {
            anyhow::bail!("{}: \"{bad}\" is not a host name", pack.id);
        }
    }
    Ok(file.packs)
}

fn is_host_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 253
        && s.contains('.')
        && s.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

static CURRENT_PACKS: std::sync::RwLock<Option<std::sync::Arc<Vec<DomainPack>>>> =
    std::sync::RwLock::new(None);

/// The packs in use: the set handed to [`set_domain_packs`] (the GUI gets it from the service),
/// else the copy built into this binary.
pub fn domain_packs() -> std::sync::Arc<Vec<DomainPack>> {
    if let Some(packs) = CURRENT_PACKS.read().unwrap().as_ref() {
        return packs.clone();
    }
    static EMBEDDED: OnceLock<std::sync::Arc<Vec<DomainPack>>> = OnceLock::new();
    EMBEDDED
        .get_or_init(|| {
            std::sync::Arc::new(parse_domain_packs(EMBEDDED_DOMAINS).expect("valid domains.json"))
        })
        .clone()
}

/// Replaces the packs in use; returns whether they changed.
pub fn set_domain_packs(packs: Vec<DomainPack>) -> bool {
    if *domain_packs() == packs {
        return false;
    }
    *CURRENT_PACKS.write().unwrap() = Some(std::sync::Arc::new(packs));
    true
}

pub fn domain_pack(id: &str) -> Option<DomainPack> {
    domain_packs().iter().find(|p| p.id == id).cloned()
}

/// Indexes into `packs` in the order to show them to a user in `country` (ISO code, may be
/// empty): that country's sites, then the ones offered everywhere, then the rest.
pub fn pack_order(packs: &[DomainPack], country: &str) -> Vec<usize> {
    let rank = |p: &DomainPack| {
        if !country.is_empty() && p.countries.iter().any(|c| c == country) {
            0
        } else if p.countries.iter().any(|c| c == "*") {
            1
        } else {
            2
        }
    };
    let mut order: Vec<usize> = (0..packs.len()).collect();
    order.sort_by_key(|&i| rank(&packs[i])); // stable: file order within a rank
    order
}

/// The packs to preselect for a user in `country`: the country's own, else the first one
/// offered everywhere.
pub fn country_preset(packs: &[DomainPack], country: &str) -> Vec<String> {
    let own: Vec<String> = packs
        .iter()
        .filter(|p| !country.is_empty() && p.countries.iter().any(|c| c == country))
        .map(|p| p.id.clone())
        .collect();
    if !own.is_empty() {
        return own;
    }
    packs
        .iter()
        .find(|p| p.countries.iter().any(|c| c == "*"))
        .map(|p| vec![p.id.clone()])
        .unwrap_or_default()
}

/// Where DPIMech itself is released (update notifications).
pub const APP_REPO: &str = "halilkhrmn/dpimech";

/// Widely used public DNS services: name and their addresses (IPv4 first). Used to name the
/// servers a connection uses, and as the choices for setting DNS from DPIMech.
pub const PUBLIC_DNS: &[(&str, &[&str])] = &[
    (
        "Cloudflare",
        &[
            "1.1.1.1",
            "1.0.0.1",
            "2606:4700:4700::1111",
            "2606:4700:4700::1001",
        ],
    ),
    (
        "Google",
        &[
            "8.8.8.8",
            "8.8.4.4",
            "2001:4860:4860::8888",
            "2001:4860:4860::8844",
        ],
    ),
    (
        "Quad9",
        &["9.9.9.9", "149.112.112.112", "2620:fe::fe", "2620:fe::9"],
    ),
    (
        "AdGuard",
        &[
            "94.140.14.14",
            "94.140.15.15",
            "2a10:50c0::ad1:ff",
            "2a10:50c0::ad2:ff",
        ],
    ),
    (
        "OpenDNS",
        &[
            "208.67.222.222",
            "208.67.220.220",
            "2620:119:35::35",
            "2620:119:53::53",
        ],
    ),
    (
        "Yandex",
        &[
            "77.88.8.8",
            "77.88.8.1",
            "2a02:6b8::feed:0ff",
            "2a02:6b8:0:1::feed:0ff",
        ],
    ),
    ("Comodo", &["8.26.56.26", "8.20.247.20"]),
    (
        "CleanBrowsing",
        &[
            "185.228.168.9",
            "185.228.169.9",
            "2a0d:2a00:1::2",
            "2a0d:2a00:2::2",
        ],
    ),
];

/// Networks the big public DNS services answer from (their published ranges). The address a
/// resolver uses towards other servers is in these, not its well-known 1.1.1.1 / 8.8.8.8.
const DNS_OPERATORS: &[(&str, &[&str])] = &[
    (
        "Cloudflare",
        &[
            "173.245.48.0/20",
            "103.21.244.0/22",
            "103.22.200.0/22",
            "103.31.4.0/22",
            "141.101.64.0/18",
            "108.162.192.0/18",
            "190.93.240.0/20",
            "188.114.96.0/20",
            "197.234.240.0/22",
            "198.41.128.0/17",
            "162.158.0.0/15",
            "104.16.0.0/13",
            "104.24.0.0/14",
            "172.64.0.0/13",
            "131.0.72.0/22",
            "1.1.1.0/24",
            "1.0.0.0/24",
        ],
    ),
    (
        "Google",
        &[
            "172.217.0.0/16",
            "172.253.0.0/16",
            "173.194.0.0/16",
            "74.125.0.0/16",
            "108.177.0.0/17",
            "8.8.8.0/24",
            "8.8.4.0/24",
            "142.250.0.0/15",
        ],
    ),
    ("OpenDNS", &["146.112.0.0/16", "208.67.216.0/21"]),
    (
        "Yandex",
        &[
            "77.88.0.0/18",
            "87.250.224.0/19",
            "93.158.128.0/18",
            "213.180.192.0/19",
            "5.255.192.0/18",
        ],
    ),
];

/// The DNS service behind an address a resolver uses towards other servers (IPv4), if it is one
/// of the big public ones.
pub fn dns_operator(address: &str) -> Option<&'static str> {
    let ip: std::net::Ipv4Addr = address.parse().ok()?;
    let ip = u32::from(ip);
    DNS_OPERATORS.iter().find_map(|(name, nets)| {
        nets.iter()
            .any(|net| {
                let Some((base, bits)) = net.split_once('/') else {
                    return false;
                };
                let (Ok(base), Ok(bits)) =
                    (base.parse::<std::net::Ipv4Addr>(), bits.parse::<u32>())
                else {
                    return false;
                };
                let mask = u32::MAX.checked_shl(32 - bits).unwrap_or(0);
                ip & mask == u32::from(base) & mask
            })
            .then_some(*name)
    })
}

/// What a DNS server is, for people: a known public service, the router (a private address),
/// or this computer's own resolver. `None` for any other public address (often the provider).
/// A DNS-over-HTTPS service for DPIMech's optional encrypted DNS (DECISIONS #65). It is reached
/// by address, so no DNS is needed to find it; `host` is the name its certificate is checked
/// against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncryptedDns {
    pub name: &'static str,
    pub host: &'static str,
    pub path: &'static str,
    pub addresses: &'static [&'static str],
}

impl EncryptedDns {
    /// The provider name DPIMech stores and sends ("Cloudflare (encrypted)").
    pub fn id(&self) -> String {
        format!("{}{ENCRYPTED_SUFFIX}", self.name)
    }

    pub fn url(&self) -> String {
        format!("https://{}{}", self.host, self.path)
    }
}

/// Marks the encrypted choices among the DNS providers; the GUI translates it.
pub const ENCRYPTED_SUFFIX: &str = " (encrypted)";

pub const ENCRYPTED_DNS: &[EncryptedDns] = &[
    EncryptedDns {
        name: "Cloudflare",
        host: "cloudflare-dns.com",
        path: "/dns-query",
        addresses: &["1.1.1.1", "1.0.0.1", "2606:4700:4700::1111"],
    },
    EncryptedDns {
        name: "Quad9",
        host: "dns.quad9.net",
        path: "/dns-query",
        addresses: &["9.9.9.9", "149.112.112.112", "2620:fe::fe"],
    },
    EncryptedDns {
        name: "Google",
        host: "dns.google",
        path: "/dns-query",
        addresses: &["8.8.8.8", "8.8.4.4", "2001:4860:4860::8888"],
    },
    EncryptedDns {
        name: "AdGuard",
        host: "dns.adguard-dns.com",
        path: "/dns-query",
        addresses: &["94.140.14.14", "94.140.15.15", "2a10:50c0::ad1:ff"],
    },
];

/// The encrypted service a stored provider name stands for, if it is one.
pub fn encrypted_dns(provider: &str) -> Option<&'static EncryptedDns> {
    let name = provider.strip_suffix(ENCRYPTED_SUFFIX)?;
    ENCRYPTED_DNS.iter().find(|e| e.name == name)
}

/// What can be chosen as DNS, in the order Settings lists them after "the network's own":
/// the encrypted services first (they also get past a modem or provider that changes plain DNS
/// answers), then the plain ones.
pub fn dns_choices() -> Vec<String> {
    ENCRYPTED_DNS
        .iter()
        .map(EncryptedDns::id)
        .chain(PUBLIC_DNS.iter().map(|(name, _)| (*name).to_owned()))
        .collect()
}

pub fn dns_label(server: &str) -> Option<&'static str> {
    use std::net::IpAddr;
    if let Some((name, _)) = PUBLIC_DNS
        .iter()
        .find(|(_, addrs)| addrs.iter().any(|a| a.eq_ignore_ascii_case(server)))
    {
        return Some(name);
    }
    // An IPv6 server may carry a zone ("fe80::1%12").
    let ip: IpAddr = server.split('%').next()?.parse().ok()?;
    let local = match ip {
        IpAddr::V4(v4) => {
            if v4.is_loopback() {
                return Some("this computer");
            }
            v4.is_private() || v4.is_link_local()
        }
        IpAddr::V6(v6) => {
            if v6.is_loopback() {
                return Some("this computer");
            }
            let first = v6.segments()[0];
            (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80
        }
    };
    local.then_some("router")
}

/// Where problem reports go when the user has no GitHub account.
pub const SUPPORT_EMAIL: &str = "halilkahraman@yandex.com";

/// Label shown for strategies that ship inside DPIMech.
pub const STANDARD_SET: &str = "DPIMech standard set";

/// The standard strategies, from `strategies/default.json` in the repository. The service also
/// fetches that file from `main` ([`STRATEGIES_URL`]), so a change there reaches every user
/// without a release; this copy is the fallback when it cannot.
pub const EMBEDDED_STRATEGIES: &str = include_str!("../../../strategies/default.json");
pub const STRATEGIES_URL: &str =
    "https://raw.githubusercontent.com/halilkhrmn/dpimech/main/strategies/default.json";
/// The file format this build understands; a newer one is ignored until the app is updated.
const STRATEGY_FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct StrategyEntry {
    pub name: String,
    pub args: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StrategyFile {
    format: u32,
    /// Keyed by the engine's config name (`bye_dpi`, …). Unknown engines are ignored, so a newer
    /// file with an extra engine still works in older builds.
    engines: HashMap<String, Vec<StrategyEntry>>,
}

impl StrategyFile {
    /// Parses and sanity-checks a strategy file. Arguments are not trusted here: the argument
    /// policy checks them again at every launch.
    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let file: StrategyFile = serde_json::from_str(text)?;
        if file.format != STRATEGY_FORMAT {
            anyhow::bail!("unsupported strategy file format {}", file.format);
        }
        let mut count = 0;
        for (engine, list) in &file.engines {
            for s in list {
                if s.name.trim().is_empty() || s.args.trim().is_empty() {
                    anyhow::bail!("{engine}: a strategy without name or arguments");
                }
                if s.name.len() > 200 || s.args.len() > 4000 {
                    anyhow::bail!("{engine}: strategy \"{}\" is too long", s.name);
                }
            }
            count += list.len();
        }
        if count == 0 {
            anyhow::bail!("the strategy file has no strategies");
        }
        Ok(file)
    }

    /// The copy built into this binary.
    pub fn embedded() -> &'static StrategyFile {
        static FILE: OnceLock<StrategyFile> = OnceLock::new();
        FILE.get_or_init(|| StrategyFile::parse(EMBEDDED_STRATEGIES).expect("valid default.json"))
    }

    pub fn for_engine(&self, engine: EngineKind) -> &[StrategyEntry] {
        // nfqws gets the winws set; `adapt_args` drops the WinDivert filters.
        let key = match engine {
            EngineKind::ByeDpi => "bye_dpi",
            EngineKind::ZapretWinws | EngineKind::ZapretNfqws => "zapret_winws",
            EngineKind::ZapretTpws => "zapret_tpws",
            EngineKind::GoodbyeDpi => "goodbye_dpi",
            EngineKind::SpoofDpi => "spoof_dpi",
        };
        self.engines.get(key).map(Vec::as_slice).unwrap_or_default()
    }
}

pub fn builtin_strategies(engine: EngineKind) -> &'static [StrategyEntry] {
    StrategyFile::embedded().for_engine(engine)
}

/// Turns a strategy written for winws into one for `engine`. On Linux nftables decides what
/// reaches nfqws (see the service's `nfqueue`), so the `--wf-*` WinDivert filters go.
pub fn adapt_args(engine: EngineKind, args: &str) -> String {
    if engine != EngineKind::ZapretNfqws {
        return args.to_owned();
    }
    let tokens = crate::args::split_args(args);
    let mut out: Vec<String> = Vec::new();
    let mut iter = tokens.into_iter();
    while let Some(token) = iter.next() {
        if token.starts_with("--wf-") {
            if !token.contains('=') {
                iter.next();
            }
            continue;
        }
        out.push(if token.contains(' ') {
            format!("\"{token}\"")
        } else {
            token
        });
    }
    out.join(" ")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceFormat {
    /// One argument line per line; `#` starts a comment.
    ArgsPerLine,
    /// `Name:args` per line (SplitWire-Turkey presets).
    NameColonArgs,
}

/// Frequently updated community strategy lists, fetched at runtime (never bundled).
pub struct OnlineSource {
    /// What the user sees next to each strategy, e.g. "Community list".
    pub label: &'static str,
    /// Where the list comes from (credited in the UI).
    pub origin: &'static str,
    pub url: &'static str,
    pub format: SourceFormat,
    /// ISO country the presets were made for, if any.
    pub country: Option<&'static str>,
}

pub fn online_sources(engine: EngineKind) -> &'static [OnlineSource] {
    match engine {
        EngineKind::ByeDpi => &[OnlineSource {
            label: "Community list",
            origin: "github.com/romanvht/ByeDPIManager",
            url: "https://raw.githubusercontent.com/romanvht/ByeDPIManager/main/proxytest/strategies.txt",
            format: SourceFormat::ArgsPerLine,
            country: None,
        }],
        EngineKind::ZapretWinws => &[OnlineSource {
            label: "Turkey ISP presets",
            origin: "github.com/cagritaskn/SplitWire-Turkey",
            url: "https://raw.githubusercontent.com/cagritaskn/SplitWire-Turkey/main/src/SplitWireTurkey/Resources/zapret/zapret-winws/presets.txt",
            format: SourceFormat::NameColonArgs,
            country: Some("TR"),
        }],
        EngineKind::GoodbyeDpi => &[OnlineSource {
            label: "Turkey ISP presets",
            origin: "github.com/cagritaskn/SplitWire-Turkey",
            url: "https://raw.githubusercontent.com/cagritaskn/SplitWire-Turkey/main/src/SplitWireTurkey/Resources/goodbyedpi/presets.txt",
            format: SourceFormat::NameColonArgs,
            country: Some("TR"),
        }],
        _ => &[],
    }
}

/// Parses an online list into `(name, args)` pairs.
pub fn parse_source(format: SourceFormat, text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match format {
            SourceFormat::ArgsPerLine => out.push((format!("#{}", i + 1), line.to_owned())),
            SourceFormat::NameColonArgs => {
                // Names never start with '-'; args always do.
                if let Some((name, args)) = line.split_once(':')
                    && !name.trim().starts_with('-')
                {
                    out.push((name.trim().to_owned(), args.trim().to_owned()));
                }
            }
        }
    }
    out
}

/// Well-known ISPs, matched on the ASN or the provider name reported by the lookup service.
/// `keys` are matched (case-insensitively) against preset names such as "Türk Telekom".
pub struct Isp {
    pub name: &'static str,
    pub asns: &'static [u32],
    pub name_hints: &'static [&'static str],
    pub preset_keys: &'static [&'static str],
}

pub const ISPS: &[Isp] = &[
    Isp {
        name: "Türk Telekom",
        asns: &[9121],
        name_hints: &["turk telekom", "türk telekom", "ttnet"],
        preset_keys: &["türk telekom", "turk telekom"],
    },
    Isp {
        name: "Superonline (Turkcell)",
        asns: &[34984],
        name_hints: &["superonline"],
        preset_keys: &["superonline"],
    },
    Isp {
        name: "Turkcell (mobile)",
        asns: &[16135],
        name_hints: &["turkcell"],
        preset_keys: &["turkcell"],
    },
    Isp {
        name: "Vodafone Türkiye",
        asns: &[15897],
        name_hints: &["vodafone"],
        preset_keys: &["vodafone"],
    },
    Isp {
        name: "TurkNet",
        asns: &[12735],
        name_hints: &["turknet", "turk net"],
        preset_keys: &["turknet"],
    },
    Isp {
        name: "Kablonet (Türksat)",
        asns: &[47524],
        name_hints: &["turksat", "türksat", "kablonet"],
        preset_keys: &["kablonet"],
    },
];

pub fn match_isp(asn: Option<u32>, provider: &str) -> Option<&'static Isp> {
    let provider = provider.to_lowercase();
    ISPS.iter().find(|isp| {
        asn.is_some_and(|a| isp.asns.contains(&a))
            || isp.name_hints.iter().any(|h| provider.contains(h))
    })
}

/// Winws / GoodbyeDPI presets from other sources often act on all traffic. For tests and
/// for profiles created from them, scope them to the chosen sites.
pub fn scope_to_hostlist(engine: EngineKind, args: &str) -> String {
    match engine {
        EngineKind::ZapretWinws | EngineKind::ZapretNfqws
            if !args.contains("--hostlist")
                && !args.contains("--ipset")
                && !args.contains("--new") =>
        {
            format!("{args} --hostlist={{hostlist}}")
        }
        EngineKind::GoodbyeDpi if !args.contains("--blacklist") => {
            format!("{args} --blacklist {{hostlist}}")
        }
        _ => args.to_owned(),
    }
}

pub const DEFAULT_SNI: &str = "www.google.com";

/// Whether the strategy needs a `{hostlist}` of domains to be meaningful.
pub fn uses_hostlist(args: &str) -> bool {
    args.contains("{hostlist}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nfqws_strategies_lose_only_the_windivert_filters() {
        for s in builtin_strategies(EngineKind::ZapretNfqws) {
            let args = adapt_args(EngineKind::ZapretNfqws, &s.args);
            assert!(!args.contains("--wf-"), "{}", s.name);
            assert!(args.contains("--dpi-desync"), "{}", s.name);
        }
        assert_eq!(
            adapt_args(
                EngineKind::ZapretNfqws,
                "--wf-tcp 80 --wf-udp=443 --filter-tcp=80 --dpi-desync=fake"
            ),
            "--filter-tcp=80 --dpi-desync=fake"
        );
        assert_eq!(
            adapt_args(EngineKind::ZapretWinws, "--wf-tcp=80"),
            "--wf-tcp=80"
        );
    }

    #[test]
    fn proxy_strategies_pass_the_argument_policy() {
        let dir = std::env::temp_dir();
        for engine in [
            EngineKind::ByeDpi,
            EngineKind::ZapretTpws,
            EngineKind::SpoofDpi,
        ] {
            for s in builtin_strategies(engine) {
                let args = crate::args::split_args(&s.args);
                assert!(
                    crate::argpolicy::check_engine_args(engine, &args, &[&dir]).is_ok(),
                    "{}: {}",
                    engine.display_name(),
                    s.name
                );
            }
        }
    }

    #[test]
    fn strategy_file_covers_every_engine_and_rejects_bad_files() {
        for engine in [
            EngineKind::ByeDpi,
            EngineKind::ZapretWinws,
            EngineKind::ZapretNfqws,
            EngineKind::ZapretTpws,
            EngineKind::GoodbyeDpi,
            EngineKind::SpoofDpi,
        ] {
            assert!(
                !builtin_strategies(engine).is_empty(),
                "{}",
                engine.display_name()
            );
        }
        let newer = r#"{"format": 2, "engines": {"bye_dpi": [{"name": "a", "args": "-s1"}]}}"#;
        assert!(StrategyFile::parse(newer).is_err());
        assert!(StrategyFile::parse(r#"{"format": 1, "engines": {}}"#).is_err());
        let blank = r#"{"format": 1, "engines": {"bye_dpi": [{"name": "a", "args": " "}]}}"#;
        assert!(StrategyFile::parse(blank).is_err());
        // An engine this build does not know is skipped, not an error.
        let extra = r#"{"format": 1, "engines": {"future": [{"name": "a", "args": "-x"}],
            "bye_dpi": [{"name": "b", "args": "-s1"}]}}"#;
        let file = StrategyFile::parse(extra).unwrap();
        assert_eq!(file.for_engine(EngineKind::ByeDpi).len(), 1);
    }

    #[test]
    fn country_presets_come_first() {
        let packs = domain_packs();
        let ir = country_preset(&packs, "IR");
        assert!(ir.contains(&"telegram".to_owned()) && !ir.contains(&"roblox".to_owned()));
        let order = pack_order(&packs, "IR");
        assert!(order[..ir.len()].iter().all(|&i| ir.contains(&packs[i].id)));
        assert_eq!(order.len(), packs.len());
        // No country of its own: the first pack offered everywhere.
        assert_eq!(country_preset(&packs, "DE"), ["discord"]);
        assert_eq!(country_preset(&packs, ""), ["discord"]);
        for c in ["TR", "RU", "IR", "KZ", "BY", "EG"] {
            assert!(!country_preset(&packs, c).is_empty(), "{c}");
        }
    }

    #[test]
    fn domain_packs_parse_and_reject_bad_files() {
        let packs = domain_packs();
        assert!(packs.iter().any(|p| p.id == "discord"));
        assert!(domain_pack("youtube").is_some_and(|p| p.domains.contains(&"youtube.com".into())));

        let pack = |id: &str, domain: &str| {
            format!(
                r#"{{"format":1,"packs":[{{"id":"{id}","name":"X","domains":["{domain}"],"probes":["{domain}"]}}]}}"#
            )
        };
        assert!(parse_domain_packs(&pack("x", "x.com")).is_ok());
        // Domains end up in hostlist files and requests: nothing but host names.
        for bad in [
            "x.com/a",
            "-x.com",
            "x",
            "x..com",
            "X.com",
            "x.com\\n--debug=@f",
        ] {
            assert!(parse_domain_packs(&pack("x", bad)).is_err(), "{bad}");
        }
        assert!(parse_domain_packs(&pack("Bad Id", "x.com")).is_err());
        let country = |c: &str| {
            pack("x", "x.com").replace(r#""probes""#, &format!(r#""countries":["{c}"],"probes""#))
        };
        assert!(parse_domain_packs(&country("IR")).is_ok());
        assert!(parse_domain_packs(&country("*")).is_ok());
        assert!(parse_domain_packs(&country("ir")).is_err());
        assert!(parse_domain_packs(&country("IRN")).is_err());
        let twice = r#"{"format":1,"packs":[
            {"id":"a","name":"A","domains":["a.com"],"probes":["a.com"]},
            {"id":"a","name":"B","domains":["b.com"],"probes":["b.com"]}]}"#;
        assert!(parse_domain_packs(twice).is_err());
        assert!(
            parse_domain_packs(&pack("x", "x.com").replace(r#""format":1"#, r#""format":2"#))
                .is_err()
        );
    }
}

#[cfg(test)]
mod dns_tests {
    use super::{ENCRYPTED_DNS, dns_choices, dns_label, encrypted_dns};

    #[test]
    fn encrypted_choices_come_first_and_resolve() {
        let choices = dns_choices();
        assert_eq!(choices[0], "Cloudflare (encrypted)");
        assert_eq!(
            encrypted_dns("Quad9 (encrypted)").unwrap().host,
            "dns.quad9.net"
        );
        assert!(encrypted_dns("Quad9").is_none());
        assert!(choices.contains(&"Quad9".to_owned()));
        for e in ENCRYPTED_DNS {
            assert!(
                e.addresses[0].parse::<std::net::Ipv4Addr>().is_ok(),
                "{}",
                e.name
            );
            assert!(e.url().starts_with("https://"));
        }
    }

    #[test]
    fn dns_servers_are_named() {
        assert_eq!(dns_label("1.1.1.1"), Some("Cloudflare"));
        assert_eq!(dns_label("2001:4860:4860::8888"), Some("Google"));
        assert_eq!(dns_label("192.168.1.1"), Some("router"));
        assert_eq!(dns_label("fe80::1%12"), Some("router"));
        assert_eq!(dns_label("127.0.0.53"), Some("this computer"));
        // A provider's own resolver: nothing to say about it.
        assert_eq!(dns_label("195.175.39.39"), None);
        assert_eq!(dns_label("not an address"), None);
    }

    #[test]
    fn resolver_addresses_name_their_service() {
        use super::dns_operator;
        assert_eq!(dns_operator("162.158.88.7"), Some("Cloudflare"));
        assert_eq!(dns_operator("172.253.221.17"), Some("Google"));
        assert_eq!(dns_operator("146.112.1.10"), Some("OpenDNS"));
        assert_eq!(dns_operator("77.88.21.3"), Some("Yandex"));
        // A provider's own resolver.
        assert_eq!(dns_operator("195.175.39.39"), None);
        assert_eq!(dns_operator("2606:4700::1"), None);
    }
}
