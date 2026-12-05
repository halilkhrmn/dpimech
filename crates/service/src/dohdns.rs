//! Optional encrypted DNS (DECISIONS #65): a DNS server on 127.0.0.1 / ::1 port 53 that the
//! system's DNS settings point to while an encrypted service is chosen. It asks the chosen
//! DNS-over-HTTPS service (then the other ones), so a modem or provider that answers or changes
//! plain DNS on the way never sees the questions.
//!
//! When no encrypted service answers, the questions go to the network's own DNS servers as before
//! (the owner's choice: the internet keeps working, the settings page says why), and the
//! encrypted services are tried again every 30 seconds.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dpimech_core::catalog::{ENCRYPTED_DNS, EncryptedDns};
use dpimech_core::model::EncryptedDnsStatus;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::task::JoinHandle;

use crate::logs::LogBus;

const SOURCE: &str = "DNS";
const ENCRYPTED_TIMEOUT: Duration = Duration::from_secs(4);
const PLAIN_TIMEOUT: Duration = Duration::from_secs(3);
/// While no encrypted service answers, how long the network's DNS answers alone.
const RETRY_ENCRYPTED: Duration = Duration::from_secs(30);
const MAX_CACHED: usize = 4096;
/// Answers are kept at most this long; the system's DNS cache keeps them too.
const MAX_TTL: u32 = 600;
/// Kept for an answer without records (a name that does not exist).
const EMPTY_TTL: u32 = 60;
const TCP_IDLE: Duration = Duration::from_secs(10);

/// The running server, if any.
static RUNNING: Mutex<Option<Running>> = Mutex::new(None);

struct Running {
    provider: String,
    shared: Arc<Shared>,
    tasks: Vec<JoinHandle<()>>,
    /// Whether ::1 could be used (no IPv6 on the computer: the system gets 127.0.0.1 only).
    ipv6: bool,
}

/// Question → (valid until, answer).
type Cache = HashMap<Vec<u8>, (Instant, Vec<u8>)>;

struct Shared {
    /// The chosen service first, then the others.
    order: Mutex<Vec<&'static EncryptedDns>>,
    client: reqwest::Client,
    /// The network's own DNS servers, for when no encrypted service answers.
    plain: Vec<SocketAddr>,
    cache: Mutex<Cache>,
    health: Mutex<Health>,
    answered: AtomicU64,
    logs: Arc<LogBus>,
}

#[derive(Default)]
struct Health {
    /// Since when no encrypted service answers.
    fallback_since: Option<Instant>,
    /// Last time the encrypted services were tried while in fallback.
    last_try: Option<Instant>,
    error: Option<String>,
    answered_by: String,
    latency_ms: u32,
}

/// Starts the server for `provider` (a name from `ENCRYPTED_DNS`), or switches the running one
/// to it. `plain` are the network's own servers. Returns whether ::1 is served as well.
/// Fails when port 53 on 127.0.0.1 is taken by another program.
pub fn start(provider: &str, plain: &[String], logs: Arc<LogBus>) -> anyhow::Result<bool> {
    let chosen = ENCRYPTED_DNS
        .iter()
        .find(|e| e.name == provider)
        .ok_or_else(|| anyhow::anyhow!("unknown encrypted DNS service \"{provider}\""))?;
    let order: Vec<&'static EncryptedDns> = std::iter::once(chosen)
        .chain(ENCRYPTED_DNS.iter().filter(|e| e.name != provider))
        .collect();
    let mut running = RUNNING.lock().unwrap();
    // Another service while running: only the order of the services changes. The sockets stay:
    // binding port 53 again right after closing it fails on Windows (10048, a user's report),
    // and the old server was gone by then, leaving the computer without DNS.
    if let Some(r) = running.as_mut() {
        if r.provider != provider {
            *r.shared.order.lock().unwrap() = order;
            *r.shared.health.lock().unwrap() = Health::default();
            r.provider = provider.to_owned();
        }
        return Ok(r.ipv6);
    }
    let shared = Arc::new(Shared {
        order: Mutex::new(order),
        client: client()?,
        plain: plain
            .iter()
            .filter_map(|s| s.split('%').next()?.parse::<IpAddr>().ok())
            .filter(|ip| !ip.is_loopback())
            .map(|ip| SocketAddr::new(ip, 53))
            .collect(),
        cache: Mutex::new(HashMap::new()),
        health: Mutex::new(Health::default()),
        answered: AtomicU64::new(0),
        logs,
    });
    let v4 = bind_soon("127.0.0.1:53".parse()?).map_err(|e| {
        anyhow::anyhow!(
            "port 53 on this computer is used by another program, so DPIMech cannot answer DNS there ({e}); stop that program (another DNS tool, Internet Connection Sharing, Docker) and try again"
        )
    })?;
    let v6 = bind_soon("[::1]:53".parse()?).ok();
    let ipv6 = v6.is_some();
    let handle = tokio::runtime::Handle::current();
    let mut tasks = Vec::new();
    for (udp, tcp) in std::iter::once(v4).chain(v6) {
        let s = shared.clone();
        tasks.push(handle.spawn(async move {
            if let Ok(udp) = UdpSocket::from_std(udp) {
                serve_udp(Arc::new(udp), s).await;
            }
        }));
        let s = shared.clone();
        tasks.push(handle.spawn(async move {
            if let Ok(tcp) = TcpListener::from_std(tcp) {
                serve_tcp(tcp, s).await;
            }
        }));
    }
    *running = Some(Running {
        provider: provider.to_owned(),
        shared,
        tasks,
        ipv6,
    });
    Ok(ipv6)
}

/// Stops the server (the system's DNS settings must not point to it any more).
pub fn stop() {
    if let Some(r) = RUNNING.lock().unwrap().take() {
        for task in r.tasks {
            task.abort();
        }
    }
}

/// Whether the running server answers on ::1 too.
pub fn serves_ipv6() -> bool {
    RUNNING.lock().unwrap().as_ref().is_some_and(|r| r.ipv6)
}

pub fn status() -> Option<EncryptedDnsStatus> {
    let running = RUNNING.lock().unwrap();
    let r = running.as_ref()?;
    let health = r.shared.health.lock().unwrap();
    Some(EncryptedDnsStatus {
        provider: r.provider.clone(),
        answered: r.shared.answered.load(Ordering::Relaxed),
        fallback: health.fallback_since.is_some(),
        answered_by: health.answered_by.clone(),
        latency_ms: health.latency_ms,
        error: health.error.clone(),
    })
}

/// One client for every service, each reached by its addresses (no DNS needed to find them).
fn client() -> anyhow::Result<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
        .timeout(ENCRYPTED_TIMEOUT)
        .pool_idle_timeout(Duration::from_secs(90))
        .user_agent(concat!("dpimech/", env!("CARGO_PKG_VERSION")));
    for e in ENCRYPTED_DNS {
        let addrs: Vec<SocketAddr> = e
            .addresses
            .iter()
            .filter_map(|a| a.parse::<IpAddr>().ok())
            .map(|ip| SocketAddr::new(ip, 443))
            .collect();
        builder = builder.resolve_to_addrs(e.host, &addrs);
    }
    Ok(builder.build()?)
}

/// `bind`, tried for up to two seconds: sockets of a server stopped a moment ago (encrypted DNS
/// turned off and on again) are closed by their tasks shortly after, not at once.
fn bind_soon(addr: SocketAddr) -> std::io::Result<(std::net::UdpSocket, std::net::TcpListener)> {
    let mut tries = 0;
    loop {
        match bind(addr) {
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse && tries < 10 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(200));
            }
            result => return result,
        }
    }
}

fn bind(addr: SocketAddr) -> std::io::Result<(std::net::UdpSocket, std::net::TcpListener)> {
    let udp = std::net::UdpSocket::bind(addr)?;
    udp.set_nonblocking(true)?;
    let tcp = std::net::TcpListener::bind(addr)?;
    tcp.set_nonblocking(true)?;
    Ok((udp, tcp))
}

async fn serve_udp(socket: Arc<UdpSocket>, shared: Arc<Shared>) {
    let mut buf = vec![0u8; 4096];
    loop {
        let Ok((len, from)) = socket.recv_from(&mut buf).await else {
            continue;
        };
        let query = buf[..len].to_vec();
        let (socket, shared) = (socket.clone(), shared.clone());
        tokio::spawn(async move {
            if let Some(answer) = answer(&shared, &query).await {
                let _ = socket.send_to(&fit_udp(&query, answer), from).await;
            }
        });
    }
}

async fn serve_tcp(listener: TcpListener, shared: Arc<Shared>) {
    loop {
        let Ok((stream, _)) = listener.accept().await else {
            continue;
        };
        let shared = shared.clone();
        tokio::spawn(async move {
            let _ = tokio::time::timeout(TCP_IDLE * 6, serve_tcp_client(stream, &shared)).await;
        });
    }
}

/// DNS over TCP: each message comes with a two-byte length.
async fn serve_tcp_client(mut stream: TcpStream, shared: &Shared) -> std::io::Result<()> {
    loop {
        let mut len = [0u8; 2];
        match tokio::time::timeout(TCP_IDLE, stream.read_exact(&mut len)).await {
            Ok(Ok(_)) => {}
            _ => return Ok(()),
        }
        let mut query = vec![0u8; u16::from_be_bytes(len) as usize];
        stream.read_exact(&mut query).await?;
        let Some(answer) = answer(shared, &query).await else {
            return Ok(());
        };
        let Ok(size) = u16::try_from(answer.len()) else {
            return Ok(());
        };
        stream.write_all(&size.to_be_bytes()).await?;
        stream.write_all(&answer).await?;
    }
}

/// The answer to one query: from the cache, an encrypted service, or the network's DNS. `None`
/// for something that is not a DNS query.
async fn answer(shared: &Shared, query: &[u8]) -> Option<Vec<u8>> {
    let key = cache_key(query)?;
    if let Some(cached) = cached(shared, &key) {
        shared.answered.fetch_add(1, Ordering::Relaxed);
        return Some(with_id(cached, query));
    }
    let answer = match encrypted(shared, query).await {
        Some(answer) => {
            store(shared, key, &answer);
            Some(answer)
        }
        None => plain(shared, query).await,
    };
    let answer = answer.unwrap_or_else(|| servfail(query));
    shared.answered.fetch_add(1, Ordering::Relaxed);
    Some(with_id(answer, query))
}

/// Asks the encrypted services in order. Skipped while in fallback, except every 30 seconds
/// (one query then tries; the others meanwhile go to the network's DNS without waiting).
async fn encrypted(shared: &Shared, query: &[u8]) -> Option<Vec<u8>> {
    {
        let mut health = shared.health.lock().unwrap();
        if health.fallback_since.is_some() {
            if health
                .last_try
                .is_some_and(|t| t.elapsed() < RETRY_ENCRYPTED)
            {
                return None;
            }
            health.last_try = Some(Instant::now());
        }
    }
    // DNS over HTTPS asks for ID 0, so the same question caches the same way (RFC 8484).
    let mut body = query.to_vec();
    body[0] = 0;
    body[1] = 0;
    let mut error = String::new();
    let order = shared.order.lock().unwrap().clone();
    for service in order {
        let started = Instant::now();
        match ask(&shared.client, service, &body).await {
            Ok(answer) => {
                let mut health = shared.health.lock().unwrap();
                if let Some(since) = health.fallback_since.take() {
                    shared.logs.info(
                        SOURCE,
                        format!(
                            "encrypted DNS answers again ({}) after {} s on the network's own DNS",
                            service.name,
                            since.elapsed().as_secs()
                        ),
                    );
                }
                health.error = None;
                health.last_try = None;
                health.answered_by = service.name.to_owned();
                health.latency_ms = started.elapsed().as_millis() as u32;
                return Some(answer);
            }
            Err(e) => {
                shared
                    .logs
                    .debug(SOURCE, || format!("{} did not answer: {e:#}", service.name));
                // The chosen service's (it is asked first), by its deepest cause ("Connection
                // refused"): the rest of the chain repeats the URL.
                if error.is_empty() {
                    error = e
                        .chain()
                        .last()
                        .map(ToString::to_string)
                        .unwrap_or_default();
                }
            }
        }
    }
    let mut health = shared.health.lock().unwrap();
    if health.fallback_since.is_none() {
        health.fallback_since = Some(Instant::now());
        health.last_try = Some(Instant::now());
        shared.logs.warn(
            SOURCE,
            format!(
                "no encrypted DNS service answers ({error}); the network's own DNS answers meanwhile, and DPIMech tries again every 30 seconds"
            ),
        );
    }
    health.error = Some(error);
    None
}

async fn ask(
    client: &reqwest::Client,
    service: &EncryptedDns,
    body: &[u8],
) -> anyhow::Result<Vec<u8>> {
    let reply = client
        .post(service.url())
        .header("content-type", "application/dns-message")
        .header("accept", "application/dns-message")
        .body(body.to_vec())
        .send()
        .await?;
    if !reply.status().is_success() {
        anyhow::bail!("HTTP {}", reply.status());
    }
    let answer = reply.bytes().await?;
    if answer.len() < 12 || answer.len() > 65_535 {
        anyhow::bail!("not a DNS answer ({} bytes)", answer.len());
    }
    Ok(answer.to_vec())
}

/// The network's own DNS servers, plain, as before the encrypted DNS was chosen.
async fn plain(shared: &Shared, query: &[u8]) -> Option<Vec<u8>> {
    for server in &shared.plain {
        let bind: SocketAddr = if server.is_ipv4() {
            "0.0.0.0:0".parse().ok()?
        } else {
            "[::]:0".parse().ok()?
        };
        let Ok(socket) = UdpSocket::bind(bind).await else {
            continue;
        };
        if socket.send_to(query, server).await.is_err() {
            continue;
        }
        let mut buf = vec![0u8; 4096];
        if let Ok(Ok((len, from))) =
            tokio::time::timeout(PLAIN_TIMEOUT, socket.recv_from(&mut buf)).await
            && from == *server
            && len >= 12
            && buf[..2] == query[..2]
        {
            return Some(buf[..len].to_vec());
        }
    }
    None
}

fn cached(shared: &Shared, key: &[u8]) -> Option<Vec<u8>> {
    let mut cache = shared.cache.lock().unwrap();
    match cache.get(key) {
        Some((until, answer)) if Instant::now() < *until => Some(answer.clone()),
        Some(_) => {
            cache.remove(key);
            None
        }
        None => None,
    }
}

fn store(shared: &Shared, key: Vec<u8>, answer: &[u8]) {
    // A failed lookup (SERVFAIL, REFUSED) may work a moment later.
    if !matches!(answer[3] & 0x0f, 0 | 3) {
        return;
    }
    let ttl = min_ttl(answer).unwrap_or(EMPTY_TTL).min(MAX_TTL);
    if ttl == 0 {
        return;
    }
    let mut cache = shared.cache.lock().unwrap();
    if cache.len() >= MAX_CACHED {
        let now = Instant::now();
        cache.retain(|_, (until, _)| *until > now);
        if cache.len() >= MAX_CACHED {
            cache.clear();
        }
    }
    cache.insert(
        key,
        (
            Instant::now() + Duration::from_secs(u64::from(ttl)),
            answer.to_vec(),
        ),
    );
}

// ---------------------------------------------------------------------------------------------
// The few parts of a DNS message this needs (RFC 1035): no full parser.
// ---------------------------------------------------------------------------------------------

/// Where the name starting at `at` ends (after its last byte), following no pointers.
fn skip_name(msg: &[u8], mut at: usize) -> Option<usize> {
    loop {
        let len = *msg.get(at)? as usize;
        if len == 0 {
            return Some(at + 1);
        }
        if len & 0xc0 == 0xc0 {
            return Some(at + 2);
        }
        at += 1 + len;
    }
}

/// A standard query with one question: the question in lower case, plus the DNSSEC flag, is
/// what the answer depends on.
fn cache_key(query: &[u8]) -> Option<Vec<u8>> {
    if query.len() < 12 || query[2] & 0x80 != 0 || u16::from_be_bytes([query[4], query[5]]) != 1 {
        return None;
    }
    let end = skip_name(query, 12)? + 4;
    let question = query.get(12..end)?;
    let mut key: Vec<u8> = question.iter().map(u8::to_ascii_lowercase).collect();
    key.push(query[2] & 0x01); // recursion desired
    key.push(u8::from(dnssec_ok(query, end)));
    Some(key)
}

/// The EDNS record of a query, as clients send it: right after the question.
fn opt_record(query: &[u8], question_end: usize) -> Option<&[u8]> {
    let arcount = u16::from_be_bytes([*query.get(10)?, *query.get(11)?]);
    let rest = query.get(question_end..)?;
    (arcount > 0 && rest.len() >= 11 && rest[0] == 0 && rest[1..3] == [0, 41]).then_some(rest)
}

fn dnssec_ok(query: &[u8], question_end: usize) -> bool {
    opt_record(query, question_end).is_some_and(|opt| opt[7] & 0x80 != 0)
}

/// The largest UDP answer the client takes: 512 bytes, or what its EDNS record says.
fn udp_limit(query: &[u8]) -> usize {
    let Some(end) = skip_name(query, 12).map(|e| e + 4) else {
        return 512;
    };
    opt_record(query, end)
        .map(|opt| u16::from_be_bytes([opt[3], opt[4]]) as usize)
        .unwrap_or(512)
        .max(512)
}

/// An answer too big for UDP is cut down to the question with the "truncated" flag: the client
/// then asks again over TCP, which takes any size.
fn fit_udp(query: &[u8], answer: Vec<u8>) -> Vec<u8> {
    if answer.len() <= udp_limit(query) {
        return answer;
    }
    let Some(end) = skip_name(&answer, 12).map(|e| e + 4) else {
        return answer;
    };
    let mut cut = answer[..end.min(answer.len())].to_vec();
    cut[2] |= 0x02; // TC
    cut[6..12].fill(0); // no answer, authority or additional records
    cut
}

/// The smallest TTL of the answer's records (`None` without records).
fn min_ttl(msg: &[u8]) -> Option<u32> {
    let count = |i: usize| u16::from_be_bytes([msg[i], msg[i + 1]]) as usize;
    if msg.len() < 12 {
        return None;
    }
    let (questions, records) = (count(4), count(6) + count(8));
    let mut at = 12;
    for _ in 0..questions {
        at = skip_name(msg, at)? + 4;
    }
    let mut ttl: Option<u32> = None;
    for _ in 0..records {
        at = skip_name(msg, at)?;
        let header = msg.get(at..at + 10)?;
        let record_ttl = u32::from_be_bytes([header[4], header[5], header[6], header[7]]);
        ttl = Some(ttl.map_or(record_ttl, |t| t.min(record_ttl)));
        at += 10 + u16::from_be_bytes([header[8], header[9]]) as usize;
    }
    ttl
}

fn with_id(mut answer: Vec<u8>, query: &[u8]) -> Vec<u8> {
    answer[..2].copy_from_slice(&query[..2]);
    answer
}

/// "Server failure" for the question: nothing could answer it.
fn servfail(query: &[u8]) -> Vec<u8> {
    let end = skip_name(query, 12).map_or(12, |e| (e + 4).min(query.len()));
    let mut answer = query[..end].to_vec();
    answer[2] = 0x80 | (query[2] & 0x01); // response, recursion desired as asked
    answer[3] = 0x82; // recursion available, SERVFAIL
    answer[4..6].copy_from_slice(&[0, 1]);
    answer[6..12].fill(0);
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A query for `name` (type A), with an EDNS record when `edns` is given (its UDP size).
    fn query(id: u16, name: &str, edns: Option<u16>) -> Vec<u8> {
        let mut q = id.to_be_bytes().to_vec();
        q.extend([0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, u8::from(edns.is_some())]);
        for label in name.split('.') {
            q.push(label.len() as u8);
            q.extend(label.as_bytes());
        }
        q.extend([0, 0, 1, 0, 1]);
        if let Some(size) = edns {
            q.extend([0, 0, 41]);
            q.extend(size.to_be_bytes());
            q.extend([0, 0, 0, 0, 0, 0]);
        }
        q
    }

    /// An answer to `q` with `n` A records of the given TTLs.
    fn answer(q: &[u8], ttls: &[u32]) -> Vec<u8> {
        let end = skip_name(q, 12).unwrap() + 4;
        let mut a = q[..end].to_vec();
        a[2] = 0x81;
        a[3] = 0x80;
        a[6..8].copy_from_slice(&(ttls.len() as u16).to_be_bytes());
        a[8..12].fill(0);
        for ttl in ttls {
            a.extend([0xc0, 12, 0, 1, 0, 1]);
            a.extend(ttl.to_be_bytes());
            a.extend([0, 4, 162, 159, 128, 233]);
        }
        a
    }

    #[test]
    fn the_same_question_shares_a_cache_entry() {
        let a = cache_key(&query(1, "Discord.com", None)).unwrap();
        let b = cache_key(&query(2, "discord.com", None)).unwrap();
        assert_eq!(a, b);
        assert_ne!(a, cache_key(&query(1, "discord.gg", None)).unwrap());
        // An answer is not a question.
        assert!(cache_key(&answer(&query(1, "a.b", None), &[60])).is_none());
        assert!(cache_key(&[0u8; 5]).is_none());
    }

    #[test]
    fn ttl_is_the_smallest_one() {
        let q = query(7, "discord.com", None);
        assert_eq!(min_ttl(&answer(&q, &[300, 120, 900])), Some(120));
        assert_eq!(min_ttl(&answer(&q, &[])), None);
    }

    #[test]
    fn big_answers_are_cut_for_udp() {
        let plain = query(9, "discord.com", None);
        let big = answer(&plain, &[60; 40]); // 40 records: over 512 bytes
        assert!(big.len() > 512);
        let cut = fit_udp(&plain, big.clone());
        assert_eq!(cut[2] & 0x02, 0x02, "truncated flag");
        assert_eq!(&cut[6..12], &[0; 6]);
        assert_eq!(skip_name(&cut, 12).unwrap() + 4, cut.len());
        // A client that takes 4096 bytes gets it whole.
        let edns = query(9, "discord.com", Some(4096));
        assert_eq!(fit_udp(&edns, big.clone()), big);
    }

    #[test]
    fn ids_and_failures_follow_the_query() {
        let q = query(0xabcd, "discord.com", None);
        let a = with_id(answer(&query(0, "discord.com", None), &[60]), &q);
        assert_eq!(&a[..2], &[0xab, 0xcd]);
        let f = servfail(&q);
        assert_eq!(&f[..2], &[0xab, 0xcd]);
        assert_eq!(f[3] & 0x0f, 2);
        assert_eq!(f.len(), q.len());
    }
}
