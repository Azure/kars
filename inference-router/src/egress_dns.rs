// Copyright (c) Microsoft Corporation.
// Licensed under the MIT License.

//! Resolved-address validation for the agent-facing `POST /egress/fetch` tool.
//!
//! The handler's textual checks only see the host written in the URL. An
//! ordinary-looking hostname can still resolve to loopback, RFC 1918,
//! link-local (including the instance metadata endpoint) or other internal
//! ranges that the router — unlike the agent — is allowed to reach.
//!
//! [`ValidatingResolver`] is installed as the DNS resolver of the dedicated
//! egress-fetch HTTP client. Every address a hostname resolves to is checked
//! with [`crate::forward_proxy::is_private_ip`] before any connection is made,
//! and the HTTP connector only connects to the addresses returned here, so the
//! address that was validated is the address that is used (no second lookup
//! that a rebinding DNS server could answer differently).
//!
//! Hosts of proxies configured through the standard proxy environment
//! variables are exempt: when a proxy applies, the client connects to the
//! proxy and the proxy resolves the target.

use std::collections::HashSet;
use std::error::Error;
use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, LazyLock};

use reqwest::dns::{Addrs, Name, Resolve, Resolving};

use crate::forward_proxy::is_private_ip;

/// Proxy variables read by reqwest's automatic proxy detection.
const PROXY_ENV_VARS: &[&str] = &[
    "ALL_PROXY",
    "all_proxy",
    "HTTP_PROXY",
    "http_proxy",
    "HTTPS_PROXY",
    "https_proxy",
];

/// Returned by [`ValidatingResolver`] when a hostname resolves to a
/// private/internal address.
#[derive(Debug)]
pub struct PrivateAddressError {
    host: String,
    ip: IpAddr,
}

impl PrivateAddressError {
    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn ip(&self) -> IpAddr {
        self.ip
    }
}

impl fmt::Display for PrivateAddressError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} resolves to private/internal address {}",
            self.host, self.ip
        )
    }
}

impl Error for PrivateAddressError {}

/// DNS resolver that refuses hostnames resolving to private/internal
/// addresses.
#[derive(Debug, Clone, Default)]
pub struct ValidatingResolver {
    exempt_hosts: Arc<HashSet<String>>,
}

impl ValidatingResolver {
    /// Exempts the hosts of proxies configured in the process environment.
    pub fn from_env() -> Self {
        Self::with_exempt_hosts(proxy_hosts_from(|name| std::env::var(name).ok()))
    }

    pub fn with_exempt_hosts<I>(hosts: I) -> Self
    where
        I: IntoIterator<Item = String>,
    {
        let exempt_hosts = hosts
            .into_iter()
            .map(|h| normalize_host(&h))
            .filter(|h| !h.is_empty())
            .collect();
        Self {
            exempt_hosts: Arc::new(exempt_hosts),
        }
    }

    fn is_exempt(&self, host: &str) -> bool {
        self.exempt_hosts.contains(&normalize_host(host))
    }
}

impl Resolve for ValidatingResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_owned();
        let exempt = self.is_exempt(&host);
        Box::pin(async move {
            let addrs: Vec<SocketAddr> =
                tokio::net::lookup_host((host.as_str(), 0)).await?.collect();
            let addrs = validate_resolved(&host, addrs, exempt)?;
            Ok(Box::new(addrs.into_iter()) as Addrs)
        })
    }
}

/// Accepts `addrs` only if none of them is private/internal (or `exempt`).
pub fn validate_resolved(
    host: &str,
    addrs: Vec<SocketAddr>,
    exempt: bool,
) -> Result<Vec<SocketAddr>, Box<dyn Error + Send + Sync>> {
    if addrs.is_empty() {
        return Err(format!("no addresses found for {host}").into());
    }
    if !exempt && let Some(addr) = addrs.iter().find(|a| is_private_ip(&a.ip())) {
        return Err(Box::new(PrivateAddressError {
            host: host.to_owned(),
            ip: addr.ip(),
        }));
    }
    Ok(addrs)
}

/// Finds a [`PrivateAddressError`] anywhere in an error's source chain.
pub fn private_address_error<'a>(
    err: &'a (dyn Error + 'static),
) -> Option<&'a PrivateAddressError> {
    let mut current = Some(err);
    while let Some(e) = current {
        if let Some(found) = e.downcast_ref::<PrivateAddressError>() {
            return Some(found);
        }
        current = e.source();
    }
    None
}

/// Hosts named by the proxy environment variables, as returned by `lookup`.
pub fn proxy_hosts_from(lookup: impl Fn(&str) -> Option<String>) -> Vec<String> {
    PROXY_ENV_VARS
        .iter()
        .filter_map(|name| lookup(name))
        .filter_map(|value| proxy_host(&value))
        .collect()
}

fn proxy_host(value: &str) -> Option<String> {
    let uri = value.trim().parse::<axum::http::Uri>().ok()?;
    let host = normalize_host(uri.host()?);
    (!host.is_empty()).then_some(host)
}

fn normalize_host(host: &str) -> String {
    host.trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_ascii_lowercase()
}

/// Builds an HTTP client for egress fetches that validates every resolved
/// address with `resolver`. Redirects are never followed.
pub fn build_client(resolver: ValidatingResolver) -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .pool_max_idle_per_host(32)
        .redirect(reqwest::redirect::Policy::none())
        .dns_resolver(Arc::new(resolver))
        .build()
}

static EGRESS_FETCH_CLIENT: LazyLock<Result<reqwest::Client, String>> =
    LazyLock::new(|| build_client(ValidatingResolver::from_env()).map_err(|e| e.to_string()));

/// The process-wide egress-fetch client.
pub fn egress_fetch_client() -> Result<&'static reqwest::Client, &'static str> {
    EGRESS_FETCH_CLIENT.as_ref().map_err(String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::net::Ipv4Addr;

    fn addr(ip: &str) -> SocketAddr {
        SocketAddr::new(ip.parse().unwrap(), 0)
    }

    fn private_ip_of(err: &(dyn Error + Send + Sync + 'static)) -> Option<IpAddr> {
        private_address_error(err).map(PrivateAddressError::ip)
    }

    #[test]
    fn validate_accepts_public_addresses() {
        let addrs = vec![
            addr("20.42.0.1"),
            addr("2603:1030::1"),
            addr("::ffff:20.42.0.1"),
            addr("64:ff9b::142a:1"),
        ];
        let ok = validate_resolved("example.com", addrs.clone(), false).unwrap();
        assert_eq!(ok, addrs);
    }

    #[test]
    fn validate_rejects_when_any_address_is_private() {
        for private in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "::1",
            "fe80::1",
            "fd00::1",
            "::ffff:169.254.169.254",
            "::ffff:100.64.0.1",
            "64:ff9b::a9fe:a9fe",
        ] {
            let addrs = vec![addr("20.42.0.1"), addr(private)];
            let err = validate_resolved("rebind.example", addrs, false).unwrap_err();
            assert_eq!(
                private_ip_of(err.as_ref()),
                Some(private.parse().unwrap()),
                "{private} must be rejected"
            );
        }
    }

    #[test]
    fn validate_rejects_empty_resolution() {
        let err = validate_resolved("nothing.example", vec![], false).unwrap_err();
        assert!(private_ip_of(err.as_ref()).is_none());
    }

    #[test]
    fn proxy_hosts_are_parsed_like_reqwest_env_proxies() {
        let env: HashMap<&str, &str> = HashMap::from([
            ("HTTPS_PROXY", "http://user:secret@Proxy.Corp.:3128"),
            ("http_proxy", "proxy-http.corp:8080"),
            ("ALL_PROXY", "socks5h://[fd00::10]:1080"),
            ("all_proxy", ""),
        ]);
        let mut hosts = proxy_hosts_from(|name| env.get(name).map(|v| v.to_string()));
        hosts.sort();
        assert_eq!(hosts, vec!["fd00::10", "proxy-http.corp", "proxy.corp"]);
    }

    #[test]
    fn is_exempt_matches_normalized_hosts_only() {
        let resolver = ValidatingResolver::with_exempt_hosts(["Proxy.Corp".to_string()]);
        assert!(resolver.is_exempt("proxy.corp"));
        assert!(resolver.is_exempt("PROXY.CORP."));
        assert!(!resolver.is_exempt("evil.proxy.corp"));
        assert!(!ValidatingResolver::default().is_exempt("proxy.corp"));
    }

    #[tokio::test]
    async fn resolver_rejects_name_resolving_to_loopback() {
        let resolver = ValidatingResolver::default();
        let err = match resolver.resolve("localhost".parse().unwrap()).await {
            Ok(_) => panic!("localhost must not resolve through the validating resolver"),
            Err(e) => e,
        };
        let ip = private_ip_of(err.as_ref()).expect("PrivateAddressError");
        assert!(ip.is_loopback());
    }

    #[tokio::test]
    async fn resolver_allows_exempt_loopback_name() {
        let resolver = ValidatingResolver::with_exempt_hosts(["localhost".to_string()]);
        let addrs: Vec<SocketAddr> = match resolver.resolve("localhost".parse().unwrap()).await {
            Ok(addrs) => addrs.collect(),
            Err(e) => panic!("exempt host must resolve: {e}"),
        };
        assert!(addrs.iter().all(|a| a.ip().is_loopback()));
    }

    #[tokio::test]
    async fn client_error_exposes_private_address_error() {
        let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .unwrap();
        let port = listener.local_addr().unwrap().port();
        let client = build_client(ValidatingResolver::default()).unwrap();
        let err = client
            .get(format!("http://localhost:{port}/"))
            .send()
            .await
            .expect_err("request to a loopback-resolving name must fail");
        let blocked = private_address_error(&err).expect("PrivateAddressError in source chain");
        assert_eq!(blocked.host(), "localhost");
        assert!(blocked.ip().is_loopback());
    }
}
