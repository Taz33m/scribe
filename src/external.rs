//! Opt-in checks for public web links. Parsing and local checks never call this module.

use reqwest::blocking::{Client, RequestBuilder};
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::header::{LOCATION, RANGE};
use reqwest::Method;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};
use url::{Host, Url};

const HOST_LIMIT: usize = 8;
const MAX_URL_BYTES: usize = 8192;
const RESERVED_SUFFIXES: &[&str] = &[
    "localhost",
    "local",
    "localdomain",
    "internal",
    "home",
    "lan",
    "corp",
    "onion",
    "invalid",
    "test",
    "example",
    "arpa",
];
const HOST_DELAY: Duration = Duration::from_millis(200);
const MAX_REDIRECTS: usize = 5;
const BATCH_TIMEOUT: Duration = Duration::from_secs(60);
const DNS_TIMEOUT: Duration = Duration::from_secs(3);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// One of `ok`, `broken`, `uncertain`, or `skipped`.
    pub status: String,
    /// A short explanation without URLs or server-provided text.
    pub reason: String,
    pub http_status: Option<u16>,
}

impl Outcome {
    fn new(status: &str, reason: &str, http_status: Option<u16>) -> Self {
        Self {
            status: status.into(),
            reason: reason.into(),
            http_status,
        }
    }

    fn skipped(reason: &str) -> Self {
        Self::new("skipped", reason, None)
    }

    fn uncertain(reason: &str) -> Self {
        Self::new("uncertain", reason, None)
    }

    fn response(code: u16) -> Self {
        let (status, reason) = match code {
            200..=299 => ("ok", "Reachable"),
            404 => ("broken", "Page not found"),
            410 => ("broken", "Page removed"),
            401 | 403 | 407 | 451 => ("uncertain", "Access restricted"),
            429 => ("uncertain", "Rate limited"),
            408 | 425 | 500..=599 => ("uncertain", "Server temporarily unavailable"),
            _ => ("uncertain", "Unexpected HTTP response"),
        };
        Self::new(status, reason, Some(code))
    }
}

/// Check up to `limit` distinct starting URLs in lexical order after normalization.
/// Fragments share one check. Original keys may contain sensitive information.
/// This is blocking and sends eligible hosts and paths to the network.
pub fn check(urls: &[String], limit: usize) -> BTreeMap<String, Outcome> {
    check_with(urls, limit, &mut Http, HOST_DELAY)
}

fn check_with(
    urls: &[String],
    limit: usize,
    network: &mut impl Network,
    delay: Duration,
) -> BTreeMap<String, Outcome> {
    let mut results = BTreeMap::new();
    let mut targets = BTreeMap::<Url, Vec<&String>>::new();
    for original in urls {
        match destination(original, None) {
            Ok(url) => targets.entry(url).or_default().push(original),
            Err(outcome) => {
                results.insert(original.clone(), outcome);
            }
        }
    }

    let mut batch = Batch {
        limit,
        hosts: HashMap::new(),
        deadline: Instant::now() + BATCH_TIMEOUT,
        delay,
    };
    for (target, originals) in targets {
        let outcome = batch
            .probe(network, target)
            .map(Outcome::response)
            .unwrap_or_else(|e| e);
        for original in originals {
            results.insert(original.clone(), outcome.clone());
        }
    }
    results
}

// Parse with the same URL implementation used for the request, including alternate
// numeric spellings of IPv4. Reject ambiguous spellings before joining redirects.
fn destination(raw: &str, base: Option<&Url>) -> Result<Url, Outcome> {
    let invalid = || Outcome::skipped("Invalid web address");
    if raw.len() > MAX_URL_BYTES
        || raw.contains('\\')
        || raw.chars().any(char::is_control)
        || raw.trim() != raw
    {
        return Err(invalid());
    }
    let mut url = match base {
        Some(base) => base.join(raw),
        None if raw
            .split_once(':')
            .is_some_and(|(_, rest)| rest.starts_with("//") && !rest.starts_with("///")) =>
        {
            Url::parse(raw)
        }
        None => return Err(invalid()),
    }
    .map_err(|_| invalid())?;
    if !matches!(url.scheme(), "http" | "https") || url.port().is_some() {
        return Err(Outcome::skipped(
            "Only standard HTTP and HTTPS ports are allowed",
        ));
    }
    if base.is_some_and(|b| b.scheme() == "https") && url.scheme() == "http" {
        return Err(Outcome::skipped("Insecure redirect"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(Outcome::skipped("URL contains credentials"));
    }
    if url.query().is_some() {
        return Err(Outcome::skipped("URL contains a query string"));
    }
    url.set_fragment(None);
    if url.as_str().len() > MAX_URL_BYTES {
        return Err(invalid());
    }
    match url.host().ok_or_else(invalid)? {
        Host::Domain(host) => {
            let domain = host.strip_suffix('.').unwrap_or(host);
            if domain.len() > 253
                || !domain.contains('.')
                || domain.split('.').any(|label| {
                    label.is_empty()
                        || label.len() > 63
                        || label.starts_with('-')
                        || label.ends_with('-')
                        || !label
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                })
                || domain
                    .rsplit('.')
                    .next()
                    .is_some_and(|suffix| RESERVED_SUFFIXES.contains(&suffix))
            {
                return Err(Outcome::skipped("Local or reserved hostname"));
            }
            if domain != host {
                let canonical = domain.to_owned();
                url.set_host(Some(&canonical)).map_err(|_| invalid())?;
            }
        }
        Host::Ipv4(ip) => require_public(ip.into())?,
        Host::Ipv6(ip) => require_public(ip.into())?,
    }
    Ok(url)
}

fn require_public(ip: IpAddr) -> Result<(), Outcome> {
    // Deliberately conservative subsets of global unicast. Exclude special-use
    // ranges, transition addresses, and the Azure platform virtual IP.
    let public = match ip {
        IpAddr::V4(v4) => {
            !v4.is_private()
                && !v4.is_link_local()
                && !v4.is_loopback()
                && !v4.is_documentation()
                && !matches!(
                    v4.octets(),
                    [0 | 224..=255, ..]
                        | [100, 64..=127, ..]
                        | [168, 63, 129, 16]
                        | [192, 0, 0, _]
                        | [192, 88, 99, _]
                        | [198, 18..=19, ..]
                )
        }
        IpAddr::V6(v6) => {
            matches!(v6.segments(), [0x2000..=0x3fff, ..])
                && !matches!(
                    v6.segments(),
                    [0x2001, 0..=0x1ff | 0xdb8, ..] | [0x2002, ..] | [0x3fff, 0..=0xfff, ..]
                )
        }
    };
    public
        .then_some(())
        .ok_or_else(|| Outcome::skipped("Non-public address"))
}

struct HostState {
    addresses: Result<Vec<SocketAddr>, Outcome>,
    requests: usize,
    next: Instant,
}

impl HostState {
    fn ready(&self) -> Result<&[SocketAddr], Outcome> {
        if self.requests >= HOST_LIMIT {
            return Err(Outcome::skipped("Host request limit reached"));
        }
        self.addresses.as_deref().map_err(Clone::clone)
    }
}

struct Batch {
    limit: usize,
    hosts: HashMap<String, HostState>,
    deadline: Instant,
    delay: Duration,
}

impl Batch {
    fn probe(&mut self, network: &mut impl Network, mut url: Url) -> Result<u16, Outcome> {
        // Cached DNS failures and capped hosts do not consume another slot.
        if let Some(host) = self.hosts.get(url.host_str().expect("validated host")) {
            host.ready()?;
        }
        if self.limit == 0 {
            return Err(Outcome::skipped("External link limit reached"));
        }
        self.limit -= 1;
        let mut visited = HashSet::new();
        let mut method = Method::HEAD;
        for _ in 0..=MAX_REDIRECTS {
            if !visited.insert(url.clone()) {
                return Err(Outcome::uncertain("Redirect loop"));
            }
            let mut reply = self.request(network, &url, &method)?;
            if method == Method::HEAD && matches!(reply.code, 404 | 405 | 410 | 501) {
                method = Method::GET;
                reply = self.request(network, &url, &method)?;
            }
            if !matches!(reply.code, 301 | 302 | 303 | 307 | 308) {
                return Ok(reply.code);
            }
            let location = reply.location.filter(|v| !v.is_empty()).ok_or_else(|| {
                Outcome::new("uncertain", "Missing redirect location", Some(reply.code))
            })?;
            url = destination(&location, Some(&url))?;
        }
        Err(Outcome::uncertain("Too many redirects"))
    }

    fn request(
        &mut self,
        network: &mut impl Network,
        url: &Url,
        method: &Method,
    ) -> Result<Reply, Outcome> {
        let name = url.host_str().expect("validated host");
        let now = Instant::now();
        let expired = || Outcome::skipped("External check time limit reached");
        if now >= self.deadline {
            return Err(expired());
        }
        let state = self.hosts.entry(name.into()).or_insert_with(|| {
            let addresses = match url.host().expect("validated host") {
                Host::Domain(host) => network.lookup(host, DNS_TIMEOUT.min(self.deadline - now)),
                Host::Ipv4(ip) => Ok(vec![SocketAddr::new(ip.into(), 0)]),
                Host::Ipv6(ip) => Ok(vec![SocketAddr::new(ip.into(), 0)]),
            }
            .and_then(|addresses| {
                if addresses.is_empty() {
                    return Err(Outcome::uncertain("Hostname did not resolve"));
                }
                for addr in &addresses {
                    require_public(addr.ip())?;
                }
                Ok(addresses)
            });
            HostState {
                addresses,
                requests: 0,
                next: now,
            }
        });
        if state.next >= self.deadline {
            return Err(expired());
        }
        if let Some(wait) = state.next.checked_duration_since(Instant::now()) {
            thread::sleep(wait);
        }
        let remaining = self
            .deadline
            .checked_duration_since(Instant::now())
            .ok_or_else(expired)?;
        state.next = Instant::now() + self.delay;
        let reply = network.send(url, method, state.ready()?, REQUEST_TIMEOUT.min(remaining));
        state.requests += 1;
        let reply = reply?;
        if matches!(reply.code, 429 | 503) {
            state.requests = HOST_LIMIT;
        }
        Ok(reply)
    }
}

struct Reply {
    code: u16,
    location: Option<String>,
}

trait Network {
    fn lookup(&mut self, host: &str, timeout: Duration) -> Result<Vec<SocketAddr>, Outcome>;
    fn send(
        &mut self,
        url: &Url,
        method: &Method,
        addresses: &[SocketAddr],
        timeout: Duration,
    ) -> Result<Reply, Outcome>;
}

struct Http;

// A fresh client per request can only use the vetted addresses, even if a DNS
// record changes after validation. Keep the URL hostname for TLS verification.
struct Pinned(Vec<SocketAddr>);

impl Resolve for Pinned {
    fn resolve(&self, _: Name) -> Resolving {
        let addresses: Addrs = Box::new(self.0.clone().into_iter());
        Box::pin(std::future::ready(Ok(addresses)))
    }
}

impl Http {
    fn prepare(
        url: &Url,
        method: &Method,
        addresses: &[SocketAddr],
        timeout: Duration,
    ) -> Result<RequestBuilder, Outcome> {
        let client = Client::builder()
            .no_proxy()
            .referer(false)
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .dns_resolver(Arc::new(Pinned(addresses.to_vec())))
            .user_agent(concat!("Scribe/", env!("CARGO_PKG_VERSION")))
            .timeout(timeout)
            .build()
            .map_err(|_| Outcome::uncertain("HTTP client unavailable"))?;
        let mut request = client.request(method.clone(), url.clone());
        if *method == Method::GET {
            request = request.header(RANGE, "bytes=0-0");
        }
        Ok(request)
    }
}

impl Network for Http {
    fn lookup(&mut self, host: &str, timeout: Duration) -> Result<Vec<SocketAddr>, Outcome> {
        // Absolute names avoid OS search suffixes. getaddrinfo has no timeout.
        let host = format!("{host}.");
        let (tx, rx) = mpsc::channel();
        let failed = || Outcome::uncertain("Hostname did not resolve");
        thread::Builder::new()
            .spawn(move || {
                let _ = tx.send((host.as_str(), 0).to_socket_addrs().map(Iterator::collect));
            })
            .map_err(|_| failed())?;
        rx.recv_timeout(timeout)
            .map_err(|_| Outcome::uncertain("DNS lookup timed out"))?
            .map_err(|_| failed())
    }

    fn send(
        &mut self,
        url: &Url,
        method: &Method,
        addresses: &[SocketAddr],
        timeout: Duration,
    ) -> Result<Reply, Outcome> {
        let request = Self::prepare(url, method, addresses, timeout)?;
        // Read only headers, even when a server ignores Range.
        let response = request.send().map_err(|e| {
            Outcome::uncertain(if e.is_timeout() {
                "Request timed out"
            } else {
                "HTTP request failed"
            })
        })?;
        Ok(Reply {
            code: response.status().as_u16(),
            location: response
                .headers()
                .get(LOCATION)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    const START: &str = "https://example.org/page";

    #[derive(Default)]
    struct Fake {
        lookups: Vec<String>,
        requests: Vec<(Method, String)>,
        replies: VecDeque<(u16, &'static str)>,
    }

    impl Fake {
        fn scripted(replies: &[(u16, &'static str)]) -> Self {
            Self {
                replies: replies.iter().copied().collect(),
                ..Self::default()
            }
        }

        fn run(&mut self, urls: &[&str], limit: usize) -> BTreeMap<String, Outcome> {
            let inputs = urls.iter().map(|s| s.to_string()).collect::<Vec<_>>();
            let result = check_with(&inputs, limit, self, Duration::ZERO);
            assert!(self.replies.is_empty());
            result
        }
    }

    impl Network for Fake {
        fn lookup(&mut self, host: &str, timeout: Duration) -> Result<Vec<SocketAddr>, Outcome> {
            assert!(timeout <= DNS_TIMEOUT);
            self.lookups.push(host.to_owned());
            let mut answers = vec!["1.1.1.1:0".parse().unwrap()];
            match host {
                "mixed.example.org" => answers.push("[fd00::1]:0".parse().unwrap()),
                "missing.example.org" => {
                    return Err(Outcome::uncertain("Hostname did not resolve"))
                }
                "empty.example.org" => answers.clear(),
                _ => {}
            }
            Ok(answers)
        }

        fn send(
            &mut self,
            url: &Url,
            method: &Method,
            addresses: &[SocketAddr],
            timeout: Duration,
        ) -> Result<Reply, Outcome> {
            assert_eq!(addresses, &["1.1.1.1:0".parse::<SocketAddr>().unwrap()]);
            assert!(timeout <= REQUEST_TIMEOUT);
            self.requests.push((method.clone(), url.to_string()));
            let (code, location) = self.replies.pop_front().expect("unexpected HTTP request");
            if code == 0 {
                return Err(Outcome::uncertain("Request timed out"));
            }
            Ok(Reply {
                code,
                location: (!location.is_empty()).then(|| location.to_owned()),
            })
        }
    }

    #[test]
    fn skips_unsafe_input_before_dns() {
        let urls = [
            "file:///path",
            "https://",
            "http://localhost./",
            "http://metadata.google.internal/",
            "https://router",
            "http://sub.localhost",
            "http://bad..name",
            "https://site.invalid/",
            "https://example.org:80/",
            "http://example.org:8080",
            "https://user:secret@example.org/",
            "https://example.org/?token=secret",
            "http://127.1",
            "http://0x7f000001",
            "http://2130706433/",
            "http://10.0.0.1",
            "http://100.64.0.1",
            "http://169.254.169.254",
            "http://168.63.129.16",
            "http://172.31.0.1",
            "http://192.168.0.2",
            "http://192.0.2.3",
            "http://198.18.1.1",
            "http://224.0.0.1",
            "http://[::1]",
            "http://[::ffff:127.0.0.1]",
            "http://[64:ff9b::7f00:1]",
            "http://[fe80::1]",
            "http://[2001:db8::1]",
            "http://[2002:7f00:1::]",
            "http://[3fff::1]",
            "http://[ff00::1]",
        ];
        let mut net = Fake::default();
        let results = net.run(&urls, urls.len());
        assert_eq!(results.len(), urls.len());
        for (url, outcome) in results {
            assert_eq!(outcome.status, "skipped", "{url}");
            assert!(!outcome.reason.contains("secret"));
        }
        assert!(net.lookups.is_empty());
    }

    #[test]
    fn limits_distinct_destinations_in_stable_order() {
        let alias = "HTTPS://EXAMPLE.ORG.:443/page#section";
        let other = "https://other.example.org/";
        let mut net = Fake::scripted(&[(204, "")]);
        let results = net.run(&[other, alias, START, START, "http://localhost"], 1);
        assert_eq!(results.len(), 4);
        assert_eq!(results[START], results[alias]);
        assert_eq!(results[START].status, "ok");
        assert_eq!(results[other].status, "skipped");
        assert_eq!(net.lookups, ["example.org"]);
        assert_eq!(net.requests, [(Method::HEAD, START.into())]);
        let mut empty = Fake::default();
        assert_eq!(empty.run(&[START], 0)[START].status, "skipped");
        assert!(empty.lookups.is_empty());
    }

    #[test]
    fn redirects_revalidate_location_and_all_dns_answers() {
        for target in [
            "//127.0.0.1",
            "https://user:secret@example.org/",
            "?token=secret",
            "http://example.org",
            "file:///etc",
            "https://mixed.example.org",
        ] {
            let mut net = Fake::scripted(&[(302, target)]);
            let outcome = &net.run(&[START], 1)[START];
            assert_eq!(outcome.status, "skipped", "{target}");
            assert!(!outcome.reason.contains("secret"));
            assert_eq!(net.requests.len(), 1);
        }
    }

    #[test]
    fn prepares_anonymous_requests_and_only_ranges_the_get() {
        use reqwest::header::{AUTHORIZATION, COOKIE, PROXY_AUTHORIZATION, REFERER};
        let addresses = ["1.1.1.1:0".parse().unwrap()];
        let url = destination("https://example.org/page#fragment", None).unwrap();
        for method in [Method::HEAD, Method::GET] {
            // Inspect request construction without opening a connection.
            let request = Http::prepare(&url, &method, &addresses, REQUEST_TIMEOUT)
                .unwrap()
                .build()
                .unwrap();
            assert_eq!(request.method(), method);
            assert_eq!(request.url().as_str(), START);
            for header in [AUTHORIZATION, COOKIE, PROXY_AUTHORIZATION, REFERER] {
                assert!(!request.headers().contains_key(header));
            }
            if method == Method::GET {
                assert_eq!(request.headers()[RANGE], "bytes=0-0");
            } else {
                assert!(!request.headers().contains_key(RANGE));
            }
        }
    }

    #[test]
    fn fallback_and_redirects_reuse_pinned_addresses() {
        for code in [404, 405, 410, 501] {
            let mut net = Fake::scripted(&[(code, ""), (301, "/next#section"), (206, "")]);
            let outcome = &net.run(&[START], 1)[START];
            assert_eq!(outcome.status, "ok");
            assert_eq!(outcome.http_status, Some(206));
            assert_eq!(net.lookups, ["example.org"]);
            assert_eq!(
                net.requests,
                [
                    (Method::HEAD, START.into()),
                    (Method::GET, START.into()),
                    (Method::GET, "https://example.org/next".into())
                ]
            );
        }
    }

    #[test]
    fn redirect_loops_and_long_chains_stop() {
        for script in [
            vec![(302, "#fragment")],
            vec![(301, "./next/"); MAX_REDIRECTS + 1],
            vec![(302, "")],
        ] {
            let mut net = Fake::scripted(&script);
            assert_eq!(net.run(&[START], 1)[START].status, "uncertain");
        }
    }

    #[test]
    fn only_definitive_missing_responses_are_broken() {
        for code in [0, 400, 401, 403, 404, 408, 410, 429, 500, 503] {
            let count = if matches!(code, 404 | 410) { 2 } else { 1 };
            let mut net = Fake::scripted(&vec![(code, ""); count]);
            let outcome = &net.run(&[START], 1)[START];
            assert_eq!(outcome.http_status, (code != 0).then_some(code));
            assert_eq!(
                outcome.status,
                if matches!(code, 404 | 410) {
                    "broken"
                } else {
                    "uncertain"
                }
            );
        }
        for url in ["https://empty.example.org", "https://missing.example.org"] {
            assert_eq!(Fake::default().run(&[url], 1)[url].status, "uncertain");
        }
    }

    #[test]
    fn host_budget_counts_redirects_and_stops_after_rate_limiting() {
        let next = "https://example.org/second";
        let other = "https://other.example.org";
        let mut net = Fake::scripted(&[(429, ""), (200, "")]);
        let results = net.run(&[START, next, other], 2);
        assert_eq!(results[next].status, "skipped");
        assert_eq!(results[other].status, "ok");

        let mut net = Fake::default();
        let urls = (0..HOST_LIMIT)
            .map(|i| format!("{START}/{i}"))
            .collect::<Vec<_>>();
        net.replies = [(302, "/redirect")].into();
        net.replies.extend([(200, ""); HOST_LIMIT - 1]);
        let results = check_with(&urls, HOST_LIMIT, &mut net, Duration::ZERO);
        assert_eq!(net.requests.len(), HOST_LIMIT);
        assert_eq!(results[urls.last().unwrap()].status, "skipped");
    }
}
