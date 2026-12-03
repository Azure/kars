# Security Audit - Egress fetch resolved-address validation

Date: 2026-12-03
Scope: `inference-router/src/routes/egress.rs` (`POST /egress/fetch`),
`inference-router/src/egress_dns.rs` (new), `inference-router/src/forward_proxy.rs`
(`is_private_ip`), `inference-router/src/lib.rs`, the new integration suite
`inference-router/tests/egress_fetch_ssrf.rs`, `docs/egress-proxy.md`, and
`docs/runtimes/CONTRACT.md`.
Gated paths: `inference-router/src/routes/egress.rs`.

## Summary

`POST /egress/fetch` lets the agent ask the router to make an HTTP request on
its behalf. The router can reach destinations the agent cannot: the sandbox
NetworkPolicy and egress guard allow only the router UID to reach IMDS
(`169.254.169.254:80`), other sandbox routers, and the AGT relay and registry.
The endpoint's private-target check therefore has to hold for every address
the router actually connects to.

Before this change the check was textual. It rejected IPv4 and unbracketed
IP literals and the names `localhost`, `*.local`, and `*.internal`, then let
the HTTP client resolve the host. Consequences:

- Hostnames resolving to loopback, link-local, or RFC 1918 addresses were
  fetched, in Learn mode and for allowlisted hosts or parent domains.
- Bracketed IPv6 literals (`[::1]`, `[::ffff:127.0.0.1]`) and names with a
  trailing dot (`localhost.`) were not recognised.
- Caller-supplied `Metadata: true` was forwarded, which satisfies IMDS.
- The blocklist and allowlist were evaluated on a host parsed differently
  from the host the client connected to. URLs containing `#`, `\`, or
  userinfo could match an allowed parent domain and connect elsewhere, and a
  trailing dot evaded a blocklist entry.

The combined effect was that an agent able to call `http_fetch` could obtain
responses from router-only destinations, including managed-identity tokens
from IMDS.

## Change

1. The URL is parsed once. Missing or unparsable URLs, schemes other than
   `http`/`https`, and URLs with no host return `400`.
2. Policy uses the parsed host, lower-cased and without trailing dots. The
   same host is passed to `check_egress`, recorded in Learn mode, and used for
   the connection, so the policy decision applies to the host contacted.
3. Private IP literals, including bracketed IPv6, and the local names above are
   rejected with `403` before any connection.
4. Hostnames are resolved by a new `ValidatingResolver` on a dedicated client.
   If any resolved address is private the request fails and the handler
   returns the existing `403` body. Otherwise the connector receives only the
   validated addresses, so the address checked is the address connected to
   and a later DNS answer cannot change it.
5. `Metadata`, `Metadata-Flavor`, `X-aws-ec2-metadata-token`,
   `X-aws-ec2-metadata-token-ttl-seconds`, and `X-Google-Metadata-Request`
   join the existing blocked request headers.
6. `is_private_ip` now applies the full IPv4 check (adding unspecified, CGNAT,
   and broadcast) to IPv4-mapped IPv6 addresses and also checks the NAT64
   prefix `64:ff9b::/96`. Plain IPv4 and other IPv6 results are unchanged.

## T1: New capability / attack surface? (NO new capability)

- No new endpoint, CLI option, CRD field, network destination, permission,
  credential, trust anchor, or dependency. `reqwest`'s existing `dns_resolver`
  hook and `tokio::net::lookup_host` are used.
- No custom cryptography.
- The dedicated client uses the same builder settings as the shared router
  client (idle pool 32, redirects never followed) plus the resolver. The shared
  client used for Foundry, IMDS, and in-cluster calls is unchanged.

## T2: Security-control change? (Egress fetch restricted)

- Every address a hostname resolves to is checked, and only checked addresses
  are connected to. One private address fails the whole request.
- The check runs in Strict and Learn mode, and for allowlisted hosts.
- Metadata-service request headers cannot be set by the agent.
- `is_private_ip` also guards the forward proxy (`resolve_and_validate`), which
  now additionally rejects private IPv4 addresses embedded in IPv4-mapped and
  NAT64 IPv6 answers. This only removes private destinations.

Residual behaviour, unchanged by this PR:

- If the router process has `HTTP_PROXY`, `HTTPS_PROXY`, or `ALL_PROXY` set,
  `reqwest` sends requests through that proxy and the proxy resolves the
  destination. The proxy host itself is exempt from the resolver check. The
  literal and local-name checks still apply. No shipped manifest sets these
  variables on the router.
- In Learn mode, a host is recorded as learned before resolution. A host that
  is then refused for resolving to a private address can still appear in the
  learned list for operator review. The fetch itself is refused.
- `168.63.129.16` is a public-range Azure platform address and is not treated
  as private. The sandbox NetworkPolicy permits router egress to public
  addresses only on TCP 443, so its platform ports (80 and 32526) stay
  unreachable from the router.

## T3: Availability and compatibility (no supported caller is broken)

Callers:

- The OpenClaw `http_fetch` tool (`runtimes/openclaw/src/core/agt-tools/http-fetch.ts`)
  and the sub-agent `http_fetch` and `web_search` tools in
  `runtimes/openclaw/src/core/agt-task-loop.ts` return the router's response body
  to the model whatever the status.
- The Hermes `http_fetch` tool reports any status of 400 or above as an error
  and includes the body.
- The OpenClaw handoff greeting in `runtimes/openclaw/src/index.ts` posts to
  `api.telegram.org`, a public host. It is unaffected.

No caller branches on a specific status code. Response shapes are unchanged:
success is still `{status, headers, body}`, and denials reuse the existing
flat bodies.

| Request | Before | After |
|---|---|---|
| Public host, allowed by policy | `200` | `200` (unchanged) |
| Host denied by blocklist or Strict allowlist | `403` | `403` (unchanged) |
| Private IPv4 literal, `localhost`, `*.local`, `*.internal` | `403` | `403` (unchanged) |
| Bracketed private IPv6 literal, `localhost.` | fetched | `403` |
| Hostname resolving to a private address | fetched | `403` |
| `Metadata` and other metadata headers | forwarded | dropped |
| Missing `url` field | `400` | `400` (unchanged) |
| Unparsable URL, non-HTTP scheme, or no host | policy `403` or `502` | `400` |
| URL whose `#`, `\`, or userinfo hid the real host | matched the parent domain | policy applied to the real host |

Intended behaviour changes:

- An allowlisted name that resolves to a private address, for example an
  in-cluster `*.svc` name, is now refused on this path. The forward proxy
  already refused such names, and `docs/egress-proxy.md` already documented
  the rebinding guard for all egress paths. Workloads needing in-cluster
  services use the controller's in-cluster egress rules, not `/egress/fetch`.
- Invalid URLs return `400` instead of the previous policy `403` or
  `502 builder error`.

## Verification

- Before the fix, the new suite `tests/egress_fetch_ssrf.rs` failed 7/7 on
  base `620d5b41`. A local mock metadata service returned a synthetic token
  through `/egress/fetch` for `[::1]`, `localhost.`, and a `*.localhost`
  name, in Learn mode and with `localhost` allowlisted in Strict mode.
  Policy-differential and trailing-dot cases connected instead of being
  refused.
- After the fix, the suite passes 7/7 on macOS and on Linux
  (`rust:1.95-bookworm` in Podman). The Linux run confirmed the probe name
  resolves to `127.0.0.1`, so no case was skipped. The mock service asserts
  zero connections for every rejected private target.
- New unit tests cover resolver validation (any-private rejection, empty
  answers, IPv4-mapped and NAT64 forms, public addresses), proxy-host
  exemption, the error chain from `reqwest`, and header filtering.
- `cargo fmt --all --check`: passed.
- `cargo clippy --all-targets -- -D warnings`: passed.
- `cargo test --package kars-inference-router`: passed on macOS. On Linux, the
  library tests passed 1062/1062.
- `ci/check-loc.sh`, `ci/no-stubs.sh`, `ci/no-custom-crypto.sh`,
  `ci/no-null-provider-prod.sh`, `ci/a2a-module-isolation.sh`, and
  `ci/check-copyright-headers.sh` pass against `main`.
- AKS staging was not run for this change.

## Verdict

Author review and the evidence above support resolving and pinning
destination addresses in `/egress/fetch`. The change does not alter
responses for public destinations that policy allows. On 2026-12-03, sole
maintainer @pallakatos explicitly authorized pushing this change and
recording the second sign-off under their GitHub identity for this change.
Copilot is the implementation author, not an independent human reviewer. No
approval given for another PR is reused. The audit check is unchanged. This
record does not itself merge or deploy the change.

Signed-off-by: Copilot App <223556219+Copilot@users.noreply.github.com>
Signed-off-by: pallakatos <191481949+pallakatos@users.noreply.github.com>
