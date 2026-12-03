// Copyright (c) Microsoft Corporation.
// Licensed under the MIT License.

//! egress route handlers and router builder.
//!
//! Extracted from `routes/mod.rs` as part of the Q1 split.

use axum::Json;
use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::{get, post};

use super::AppState;
use crate::errors;

pub fn egress_routes() -> Router<AppState> {
    // Slice 5c.1 removed the in-process approval surface:
    //   POST /egress/approve, POST /egress/deny, GET /egress/pending,
    //   and POST /egress/enforce (it mutated the runtime allowlist
    //   bypassing the signed bundle). The allowlist is now exclusively
    //   sourced from the controller-published, cosign-verified bundle
    //   mounted at `${EGRESS_ALLOWLIST_DIR}/allowlist.json`. The
    //   slice-5a `BlockedBuffer` (`GET /egress/blocked` via
    //   `/egress/learned/blocked`) remains the observability surface.
    //   Operator-driven runtime approvals will land in Slice 5c.2 as a
    //   separate `EgressApproval` CRD.
    //
    // Only the agent-facing fetch tool lives here; the routes that
    // toggle learn mode or reveal the learned/effective allowlist are in
    // `operator_egress_routes` behind the operator-tier gate.
    Router::new().route("/egress/fetch", post(egress_fetch))
}

/// Egress routes reserved for operators (`kubectl exec … probe`,
/// `kubectl port-forward`). Mounted behind
/// [`crate::operator_auth::operator_auth_middleware`] so the sandboxed
/// agent cannot disable the signed allowlist or enumerate it.
pub fn operator_egress_routes() -> Router<AppState> {
    Router::new()
        .route("/egress/learn", post(egress_learn_toggle))
        .route("/egress/learned", get(egress_learned))
        .route("/egress/learned/clear", post(egress_learned_clear))
        .route("/egress/learned/blocked", get(egress_learned_blocked))
        .route("/egress/allowlist", get(egress_allowlist))
}

/// GET /egress/learned/blocked — list blocked egress attempts captured in
/// enforce mode. S12.f: sibling of `/egress/learned` (allowed-observation
/// learn buffer). Hostname + port only — no paths, headers, or payload data.
/// RBAC: mounted in the operator tier (`operator_egress_routes`) — same-pod
/// callers must be the router UID or root; remote callers need the admin
/// token.
async fn egress_learned_blocked(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
) -> impl IntoResponse {
    let limit = headers
        .get("x-kars-limit")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(256)
        .min(4096);
    let entries = state.blocked_egress.snapshot(limit);
    Json(serde_json::json!({
        "total": state.blocked_egress.len(),
        "count": entries.len(),
        "entries": entries,
    }))
}

/// GET /egress/learned — list all domains observed during learn mode.
async fn egress_learned(State(state): State<AppState>) -> impl IntoResponse {
    let domains = state.blocklist.get_learned_domains().await;
    Json(serde_json::json!({
        "learn_mode": state.blocklist.is_learn_mode(),
        "count": domains.len(),
        "domains": domains,
    }))
}

/// POST /egress/learn — toggle learn mode at runtime.
async fn egress_learn_toggle(
    State(state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let enabled = body
        .get("enabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    state.blocklist.set_learn_mode(enabled);
    Json(serde_json::json!({
        "learn_mode": enabled,
    }))
}

/// POST /egress/learned/clear — clear learned domains (after export/review).
async fn egress_learned_clear(State(state): State<AppState>) -> impl IntoResponse {
    state.blocklist.clear_learned().await;
    Json(serde_json::json!({
        "status": "cleared",
        "learn_mode": state.blocklist.is_learn_mode(),
    }))
}

/// POST /egress/fetch — audited, allowlist-checked HTTP proxy for sandbox egress.
///
/// Security model:
/// 1. Blocklist → hard deny (threat intelligence)
/// 2. Allowlist → approved domains pass through
/// 3. Unknown domain → deny (Strict) or log + allow (Learn). There is no
///    in-process pending-approval queue — widening egress is an operator action
///    on the signed allowlist bundle (Slice 5c.1).
/// 4. Learn mode → log + allow (discovery phase only)
/// 5. Private/internal targets → always deny (SSRF protection): IP literals
///    and local names are rejected up front, and every address a hostname
///    resolves to is validated by [`crate::egress_dns::ValidatingResolver`]
///    before connecting (the validated addresses are the ones connected to)
/// 6. Redirects → returned as-is (never followed)
/// 7. Response capped at 2 MB
///
/// Only `http`/`https` URLs are accepted. Policy checks use the host the
/// request is actually sent to, and cloud metadata request headers are
/// never forwarded.
///
/// Body: { "url": "https://...", "method": "GET"|"POST"|..., "headers": {}, "body": "..." }
/// Returns: { "status": <http_code>, "headers": {...}, "body": "..." }
async fn egress_fetch(
    State(state): State<AppState>,
    Json(req): Json<serde_json::Value>,
) -> impl IntoResponse {
    let url = req.get("url").and_then(|v| v.as_str()).unwrap_or("");
    let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("GET");
    let req_body = req.get("body").and_then(|v| v.as_str()).unwrap_or("");
    let req_headers = req.get("headers").and_then(|v| v.as_object());

    if url.is_empty() {
        return errors::flat(StatusCode::BAD_REQUEST, "Missing 'url' field").into_response();
    }

    let Ok(parsed) = reqwest::Url::parse(url) else {
        return errors::flat(StatusCode::BAD_REQUEST, "Invalid 'url'").into_response();
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return errors::flat(
            StatusCode::BAD_REQUEST,
            "Only http and https URLs are supported",
        )
        .into_response();
    }
    let Some(host) = parsed.host_str().map(policy_host).filter(|h| !h.is_empty()) else {
        return errors::flat(StatusCode::BAD_REQUEST, "URL has no host").into_response();
    };

    // SSRF protection, part 1: IP literals and local names. Hostnames are
    // additionally validated after resolution by the egress-fetch client.
    if is_private_literal_or_local_name(&host) {
        tracing::warn!(url = %url, "Egress fetch blocked: private/internal target");
        return private_target_denied(url);
    }

    let sandbox: &str = &state.sandbox_name;

    // Check egress access: blocklist → allowlist (Strict denies the rest).
    // Policy is evaluated on the host the request will actually be sent to.
    if let Err(reason) = state.blocklist.check_egress(&host, sandbox).await {
        tracing::warn!(url = %url, reason = %reason, "Egress fetch denied");
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({
            "error": reason,
            "url": url,
            "action": "If legitimate, an operator can add the host to the baseline allowlist ('kars egress <name> --approve <host>', which re-signs) or grant it temporarily ('kars egress allow-extra <name> --host <host> --ttl <dur> --reason <why>').",
        }))).into_response();
    }

    // Record in learn mode
    state.blocklist.record_learned(&host).await;

    tracing::info!(url = %url, method = %method, "Egress fetch proxied");

    // Build and send the request
    let http_method = match method.to_uppercase().as_str() {
        "POST" => reqwest::Method::POST,
        "PUT" => reqwest::Method::PUT,
        "PATCH" => reqwest::Method::PATCH,
        "DELETE" => reqwest::Method::DELETE,
        "HEAD" => reqwest::Method::HEAD,
        _ => reqwest::Method::GET,
    };

    let client = match crate::egress_dns::egress_fetch_client() {
        Ok(client) => client,
        Err(e) => {
            tracing::error!(error = %e, "Egress fetch client unavailable");
            return errors::flat(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Egress fetch client unavailable",
            )
            .into_response();
        }
    };
    let mut request = client.request(http_method, parsed);

    if let Some(headers) = req_headers {
        for (k, v) in headers {
            if !is_forwardable_request_header(k) {
                continue;
            }
            if let Some(val) = v.as_str()
                && let Ok(name) = reqwest::header::HeaderName::from_bytes(k.as_bytes())
            {
                request = request.header(name, val);
            }
        }
    }

    if !req_body.is_empty() {
        request = request.body(req_body.to_string());
    }

    const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024; // 2 MB

    match request
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
    {
        Ok(resp) => {
            let status = resp.status().as_u16();
            // Strip sensitive response headers
            const STRIPPED_RESP_HEADERS: &[&str] = &[
                "set-cookie",
                "authorization",
                "x-api-key",
                "x-auth-token",
                "proxy-authenticate",
                "proxy-authorization",
                "www-authenticate",
            ];
            let resp_headers: serde_json::Map<String, serde_json::Value> = resp
                .headers()
                .iter()
                .filter_map(|(k, v)| {
                    let name = k.as_str();
                    if STRIPPED_RESP_HEADERS.contains(&name) {
                        None
                    } else {
                        v.to_str().ok().map(|val| {
                            (name.to_string(), serde_json::Value::String(val.to_string()))
                        })
                    }
                })
                .collect();
            // Cap response body to prevent OOM
            let body_bytes = resp.bytes().await.unwrap_or_default();
            let body = if body_bytes.len() > MAX_RESPONSE_BYTES {
                let truncated = String::from_utf8_lossy(&body_bytes[..MAX_RESPONSE_BYTES]);
                format!(
                    "{}... [truncated at {} bytes]",
                    truncated, MAX_RESPONSE_BYTES
                )
            } else {
                String::from_utf8_lossy(&body_bytes).into_owned()
            };
            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "status": status,
                    "headers": resp_headers,
                    "body": body,
                })),
            )
                .into_response()
        }
        Err(e) => {
            if let Some(blocked) = crate::egress_dns::private_address_error(&e) {
                tracing::warn!(
                    url = %url,
                    host = %blocked.host(),
                    ip = %blocked.ip(),
                    "Egress fetch blocked: host resolves to a private/internal address"
                );
                return private_target_denied(url);
            }
            tracing::warn!(url = %url, error = %e, "Egress fetch failed");
            (
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({
                    "error": format!("Request failed: {}", e),
                    "url": url,
                })),
            )
                .into_response()
        }
    }
}

/// Request headers the agent may not set on an egress fetch: hop-by-hop and
/// proxy headers, plus the headers cloud instance-metadata services require.
const BLOCKED_REQ_HEADERS: &[&str] = &[
    "host",
    "transfer-encoding",
    "content-length",
    "proxy-authorization",
    "proxy-connection",
    "metadata",
    "metadata-flavor",
    "x-aws-ec2-metadata-token",
    "x-aws-ec2-metadata-token-ttl-seconds",
    "x-google-metadata-request",
];

fn is_forwardable_request_header(name: &str) -> bool {
    !BLOCKED_REQ_HEADERS.contains(&name.to_ascii_lowercase().as_str())
}

/// The URL host as used for policy decisions: lower-case, without trailing
/// root-label dots. IPv6 literals keep their brackets.
fn policy_host(host: &str) -> String {
    host.trim_end_matches('.').to_ascii_lowercase()
}

fn is_private_literal_or_local_name(host: &str) -> bool {
    let unbracketed = host.trim_start_matches('[').trim_end_matches(']');
    match unbracketed.parse::<std::net::IpAddr>() {
        Ok(ip) => crate::forward_proxy::is_private_ip(&ip),
        Err(_) => host == "localhost" || host.ends_with(".local") || host.ends_with(".internal"),
    }
}

fn private_target_denied(url: &str) -> axum::response::Response {
    (
        StatusCode::FORBIDDEN,
        Json(serde_json::json!({
            "error": "Cannot fetch from private/internal addresses",
            "url": url,
        })),
    )
        .into_response()
}

/// GET /egress/allowlist — list approved egress domains.
async fn egress_allowlist(State(state): State<AppState>) -> impl IntoResponse {
    let domains = state.blocklist.get_allowlist().await;
    Json(serde_json::json!({
        "count": domains.len(),
        "domains": domains,
    }))
}

// ==========================================================================

#[cfg(test)]
mod tests {
    use super::is_forwardable_request_header;

    #[test]
    fn metadata_and_hop_by_hop_headers_are_not_forwarded() {
        for name in [
            "Metadata",
            "metadata",
            "Metadata-Flavor",
            "X-aws-ec2-metadata-token",
            "X-AWS-EC2-Metadata-Token-TTL-Seconds",
            "X-Google-Metadata-Request",
            "Host",
            "Proxy-Authorization",
        ] {
            assert!(!is_forwardable_request_header(name), "{name}");
        }
        for name in ["Authorization", "Accept", "Content-Type", "X-Api-Key"] {
            assert!(is_forwardable_request_header(name), "{name}");
        }
    }
}
