// Copyright (c) Microsoft Corporation.
// Licensed under the MIT License.

//! Integration tests for the SSRF protections of `POST /egress/fetch`.
//!
//! A loopback "metadata service" stands in for any internal endpoint the
//! router can reach but the sandboxed agent cannot. Every request below must
//! be rejected before a connection to it is made.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tower::ServiceExt;

use kars_inference_router::auth::WorkloadIdentityAuth;
use kars_inference_router::blocklist::Blocklist;
use kars_inference_router::budget::TokenBudgetTracker;
use kars_inference_router::config::{Config, RegistryMode};
use kars_inference_router::egress_blocked::BlockedBuffer;
use kars_inference_router::governance::Governance;
use kars_inference_router::handoff::{
    DrainState, HandoffSession, HandoffTokenStore, PendingHandoffStore,
};
use kars_inference_router::mesh::{MeshInbox, MeshMetrics};
use kars_inference_router::providers::{AuditSink, PolicyDecisionProvider, SigningProvider};
use kars_inference_router::routes::{AppState, egress_routes};

const SYNTHETIC_TOKEN: &str = "kars-synthetic-managed-identity-token";
const PRIVATE_ERROR: &str = "Cannot fetch from private/internal addresses";
/// RFC 6761 reserves `.localhost` for loopback. Resolvers on the supported
/// platforms answer it locally, and the router's textual checks do not cover
/// it, so it exercises resolved-address validation without network access.
const PROBE_HOST: &str = "kars-ssrf-probe.localhost";

fn test_state(blocklist: Blocklist) -> AppState {
    let policy_status = Arc::new(kars_inference_router::policy_status::PolicyStatusRegistry::new());
    let governance = Arc::new(Governance::new_with_status(
        "sb-test",
        policy_status.clone(),
    ));
    AppState {
        auth: Arc::new(WorkloadIdentityAuth::new()),
        copilot: Arc::new(kars_inference_router::copilot_auth::CopilotTokenCache::from_env()),
        client: reqwest::Client::new(),
        config: Arc::new(Config {
            port: 0,
            foundry_endpoint: None,
            foundry_project_endpoint: None,
            azure_openai_endpoint: None,
            default_model: "gpt-4".into(),
            content_safety_enabled: false,
            prompt_shields_enabled: false,
            content_safety_endpoint: None,
            token_budget_daily: 1_000_000,
            token_budget_per_request: 100_000,
            registry_mode: RegistryMode::Local,
            registry_url: None,
            provider_override: None,
            anthropic_endpoint: "https://api.anthropic.com".into(),
            anthropic_api_key: None,
            ollama_endpoint: None,
            openai_moderation_endpoint: "https://api.openai.com".into(),
            openai_moderation_api_key: None,
            openai_moderation_model: "omni-moderation-latest".into(),
        }),
        budget: TokenBudgetTracker::new(1_000_000, 100_000),
        policy_provider: Arc::clone(&governance) as Arc<dyn PolicyDecisionProvider>,
        audit_sink: Arc::clone(&governance) as Arc<dyn AuditSink>,
        signing_provider: Arc::clone(&governance) as Arc<dyn SigningProvider>,
        governance,
        blocklist,
        blocked_egress: Arc::new(BlockedBuffer::with_defaults()),
        sandbox_name: Arc::new("sb-test".to_string()),
        inbox: Arc::new(MeshInbox::new()),
        mesh_metrics: Arc::new(MeshMetrics::new()),
        model_override: Arc::new(std::sync::RwLock::new(None)),
        admin_token: None,
        responses_only_models: Arc::new(std::sync::RwLock::new(Default::default())),
        handoff_tokens: HandoffTokenStore::new(),
        handoff_session: HandoffSession::new(),
        drain_state: DrainState::new(),
        pending_handoff: PendingHandoffStore::new(),
        policy_status,
        inference_policy: kars_inference_router::inference_policy_loader::empty_handle(),
        memory_binding: kars_inference_router::memory_binding_loader::empty_handle(),
        egress_allowlist: kars_inference_router::egress_allowlist_loader::empty_handle(),
        deployment_health: std::sync::Arc::new(
            kars_inference_router::deployment_health::DeploymentHealthRegistry::new(),
        ),
    }
}

fn learn_mode_app() -> Router {
    let blocklist = Blocklist::disabled();
    blocklist.set_learn_mode(true);
    app(blocklist)
}

async fn strict_app(allowlist: &[&str]) -> Router {
    let blocklist = Blocklist::disabled();
    blocklist
        .replace_allowlist(allowlist.iter().map(|d| d.to_string()).collect())
        .await;
    app(blocklist)
}

fn app(blocklist: Blocklist) -> Router {
    Router::new()
        .merge(egress_routes())
        .with_state(test_state(blocklist))
}

async fn fetch(app: &Router, body: Value) -> (StatusCode, Value) {
    let req = Request::post("/egress/fetch")
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 4 * 1024 * 1024)
        .await
        .unwrap();
    let json: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

fn metadata_request(url: &str) -> Value {
    json!({ "url": url, "method": "GET", "headers": { "Metadata": "true" } })
}

/// Loopback service that hands out a synthetic token to callers sending
/// `Metadata: true`, listening on the same port on 127.0.0.1 and (when
/// available) ::1.
struct MockMetadataService {
    port: u16,
    hits: Arc<AtomicUsize>,
}

impl MockMetadataService {
    async fn start() -> Self {
        let hits = Arc::new(AtomicUsize::new(0));
        for _ in 0..20 {
            let v4 = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
            let port = v4.local_addr().unwrap().port();
            match TcpListener::bind((Ipv6Addr::LOCALHOST, port)).await {
                Ok(v6) => {
                    tokio::spawn(serve(v6, hits.clone()));
                }
                Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => continue,
                Err(_) => {}
            }
            tokio::spawn(serve(v4, hits.clone()));
            return Self { port, hits };
        }
        panic!("could not bind mock metadata service");
    }

    fn hits(&self) -> usize {
        self.hits.load(Ordering::SeqCst)
    }
}

async fn serve(listener: TcpListener, hits: Arc<AtomicUsize>) {
    while let Ok((mut sock, _)) = listener.accept().await {
        hits.fetch_add(1, Ordering::SeqCst);
        tokio::spawn(async move {
            let mut buf = Vec::new();
            let mut chunk = [0u8; 4096];
            while let Ok(n) = sock.read(&mut chunk).await {
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&chunk[..n]);
                if buf.windows(4).any(|w| w == b"\r\n\r\n") || buf.len() > 65_536 {
                    break;
                }
            }
            let request = String::from_utf8_lossy(&buf).to_ascii_lowercase();
            let metadata = request.lines().any(|l| l.trim() == "metadata: true");
            let (status, body) = if metadata {
                (
                    "200 OK",
                    format!(r#"{{"access_token":"{SYNTHETIC_TOKEN}"}}"#),
                )
            } else {
                (
                    "400 Bad Request",
                    r#"{"error":"missing Metadata header"}"#.into(),
                )
            };
            let resp = format!(
                "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = sock.write_all(resp.as_bytes()).await;
            let _ = sock.shutdown().await;
        });
    }
}

fn assert_private_denied(status: StatusCode, body: &Value, url: &str) {
    assert_eq!(status, StatusCode::FORBIDDEN, "{url} → {body}");
    assert_eq!(body["error"], PRIVATE_ERROR, "{url} → {body}");
    assert!(
        !body.to_string().contains(SYNTHETIC_TOKEN),
        "{url} leaked the token: {body}"
    );
}

async fn resolves_only_to_loopback(host: &str) -> bool {
    match tokio::net::lookup_host((host, 0)).await {
        Ok(addrs) => {
            let ips: Vec<IpAddr> = addrs.map(|a| a.ip()).collect();
            !ips.is_empty() && ips.iter().all(IpAddr::is_loopback)
        }
        Err(_) => false,
    }
}

#[tokio::test]
async fn missing_invalid_and_non_http_urls_are_rejected() {
    let app = learn_mode_app();
    for url in [
        "",
        "not a url",
        "ftp://example.com/file",
        "file:///etc/passwd",
        "data:text/plain,hello",
        "http://./",
        "http://../",
    ] {
        let (status, body) = fetch(&app, json!({ "url": url })).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{url:?} → {body}");
    }
}

#[tokio::test]
async fn private_ip_literals_are_rejected_without_connecting() {
    let mock = MockMetadataService::start().await;
    let app = learn_mode_app();
    let port = mock.port;
    for url in [
        format!("http://127.0.0.1:{port}/metadata/identity/oauth2/token"),
        format!("http://2130706433:{port}/metadata/identity/oauth2/token"),
        format!("http://[::1]:{port}/metadata/identity/oauth2/token"),
        format!("http://[::ffff:127.0.0.1]:{port}/metadata/identity/oauth2/token"),
        format!("http://[0:0:0:0:0:ffff:7f00:1]:{port}/metadata/identity/oauth2/token"),
    ] {
        let (status, body) = fetch(&app, metadata_request(&url)).await;
        assert_private_denied(status, &body, &url);
    }
    assert_eq!(
        mock.hits(),
        0,
        "the internal service must never be contacted"
    );
}

#[tokio::test]
async fn local_names_with_trailing_dot_are_rejected() {
    let mock = MockMetadataService::start().await;
    let app = learn_mode_app();
    let port = mock.port;
    for url in [
        format!("http://localhost.:{port}/metadata/identity/oauth2/token"),
        format!("http://LOCALHOST.:{port}/metadata/identity/oauth2/token"),
    ] {
        let (status, body) = fetch(&app, metadata_request(&url)).await;
        assert_private_denied(status, &body, &url);
    }
    assert_eq!(
        mock.hits(),
        0,
        "the internal service must never be contacted"
    );
}

#[tokio::test]
async fn hostname_resolving_to_loopback_is_rejected_in_learn_mode() {
    if !resolves_only_to_loopback(PROBE_HOST).await {
        eprintln!("skipping: {PROBE_HOST} does not resolve to loopback on this host");
        return;
    }
    let mock = MockMetadataService::start().await;
    let app = learn_mode_app();
    let url = format!(
        "http://{PROBE_HOST}:{}/metadata/identity/oauth2/token?api-version=2018-02-01&resource=https://management.azure.com/",
        mock.port
    );
    let (status, body) = fetch(&app, metadata_request(&url)).await;
    assert_private_denied(status, &body, &url);
    assert_eq!(
        mock.hits(),
        0,
        "the internal service must never be contacted"
    );
}

#[tokio::test]
async fn allowlisted_hostname_resolving_to_loopback_is_rejected() {
    if !resolves_only_to_loopback(PROBE_HOST).await {
        eprintln!("skipping: {PROBE_HOST} does not resolve to loopback on this host");
        return;
    }
    let mock = MockMetadataService::start().await;
    // Parent-domain allowlist entry covering the probe host.
    let app = strict_app(&["localhost"]).await;
    let url = format!(
        "http://{PROBE_HOST}:{}/metadata/identity/oauth2/token",
        mock.port
    );
    let (status, body) = fetch(&app, metadata_request(&url)).await;
    assert_private_denied(status, &body, &url);
    assert_eq!(
        mock.hits(),
        0,
        "the internal service must never be contacted"
    );
}

#[tokio::test]
async fn allowlist_is_matched_against_the_host_actually_contacted() {
    let app = strict_app(&["allowed.example"]).await;
    for url in [
        "http://unlisted.invalid#.allowed.example",
        "http://unlisted.invalid:8080#.allowed.example",
        r"http://unlisted.invalid\.allowed.example",
    ] {
        let (status, body) = fetch(&app, json!({ "url": url })).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{url} → {body}");
        let error = body["error"].as_str().unwrap_or_default();
        assert!(
            error.contains("not on signed allowlist") && error.contains("'unlisted.invalid'"),
            "{url} → {body}"
        );
    }
}

#[tokio::test]
async fn blocklist_matches_fully_qualified_names() {
    let dir = tempfile::tempdir().unwrap();
    let seed = dir.path().join("blocklist.txt");
    std::fs::write(&seed, "blocked.invalid\n").unwrap();
    let blocklist = Blocklist::new(Some(seed.to_str().unwrap())).await;
    blocklist.set_learn_mode(true);
    let app = app(blocklist);
    for url in [
        "http://blocked.invalid./",
        "http://blocked.invalid../",
        "http://sub.blocked.invalid./",
    ] {
        let (status, body) = fetch(&app, json!({ "url": url })).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{url} → {body}");
        assert_eq!(
            body["error"], "Domain blocked by threat intelligence blocklist",
            "{url} → {body}"
        );
    }
}
