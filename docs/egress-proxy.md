# Network Egress & Proxy

## Where the policy lives

Egress policy is **not its own CRD**. It's a sub-block of the `KarsSandbox`
spec, alongside everything else that scopes to a single agent:

```yaml
apiVersion: kars.azure.com/v1alpha1
kind: KarsSandbox
metadata:
  name: my-agent
spec:
  networkPolicy:
    egressMode: Learn                # Learn | Strict (default: Learn)
    allowedEndpoints:                # inline allowlist (current source of truth)
      - api.telegram.org
      - api.openai.com
    allowlistRef:                    # optional: cosign-signed OCI artifact
      registry: myacr.azurecr.io     # advisory today; authoritative mode tracked in the roadmap
      repository: policy/egress-allowlist/my-agent
      digest: sha256:abc123…
```

The controller compiles this into **one enforcement point with one safety net**:

- **Router-side allowlist** (the **policy point**) — L7 host-header / SNI
  matching on every outbound HTTP request, served from `inference-router`
  shared state and reloaded on `KarsSandbox` updates. This is where egress
  policy is actually decided.
- **Kubernetes `NetworkPolicy`** (a **safety net**) — L3/L4 egress to peer
  pods, cluster DNS, and the explicit pod-IP allowlist generated from
  `allowedEndpoints`. Only matters if the router process itself is bypassed
  or compromised. Don't rely on it as the policy layer.

`allowlistRef` is an _advisory_ second source today (cosign-signed OCI artifact
for supply-chain integrity); when set, the controller verifies it on every
reconcile and surfaces `AllowlistVerified` / `AllowlistDrift` conditions on the
`KarsSandbox`. Inline `allowedEndpoints` remains the runtime source of truth
until the authority flip lands — tracked in [`roadmap.md`](roadmap.md). See
**Signed OCI egress allowlist** below.

## How outbound traffic actually leaves a sandbox

A sandbox pod has **two containers** and **three outbound paths**. Knowing which
path a piece of traffic takes is the key to debugging egress.

| Path | Triggered by | Listener | Mechanism | Used for |
|---|---|---|---|---|
| **A. Inference / tools** | Plugins talking to the local inference-router | `127.0.0.1:8443` | Direct HTTPS to the router | LLM calls, Foundry tools, `/egress/fetch`, Content Safety, AGT relay/registry |
| **B. Transparent (catch-all)** | Any library that does plain `fetch()` on `:80`/`:443` and ignores `HTTPS_PROXY` | `127.0.0.1:8444` | iptables `NAT REDIRECT` of UID-1000 traffic | Unwitting SDKs, third-party libraries, anything Node 22 `fetch()` issues |
| **C. Explicit forward proxy** | Code honouring `HTTPS_PROXY` (set by `proxy-bootstrap.js` for Node 22 fetch) | `127.0.0.1:8444` | HTTP `CONNECT` tunnel via undici dispatcher | Same listener as B, just reached via app-level proxy CONNECT instead of NAT |

The inference-router (UID 1001) runs **two listeners** in the same process:

- `:8443` — main HTTPS API (inference, governance, Foundry, AGT, **plus** `/egress/*` JSON endpoints)
- `:8444` — `forward_proxy::start()` — transparent + CONNECT-style HTTP proxy that all UID-1000 traffic reaches via the iptables NAT redirect

All three paths resolve to the **same** `blocklist::check_egress()` decision
function — there is no policy-bypass route.

## Layer 1: iptables egress-guard (safety net)

> The router is the policy point — see "Layer 2" below. The iptables rules
> described here are a **safety net** that contains blast radius if the
> router process is compromised or bypassed. Do not treat them as
> policy.

An init container (`egress-guard`) runs at pod startup with `NET_ADMIN`/`NET_RAW`
and installs the rules below for the agent container (UID 1000 / `openclaw`).
The inference-router (UID 1001) is **not** subject to these rules.

**Filter chain (`OUTPUT`)** — what UID 1000 may do at all:

| Rule | Effect |
|---|---|
| `-m owner --uid-owner 1000 -o lo -j ACCEPT` | Allow loopback (reach `:8443` and `:8444`) |
| `-m owner --uid-owner 1000 -p udp --dport 53 -j ACCEPT` | Allow DNS over UDP |
| `-m owner --uid-owner 1000 -p tcp --dport 53 -j ACCEPT` | Allow DNS over TCP |
| `-m owner --uid-owner 1000 -m conntrack --ctstate ESTABLISHED,RELATED -j ACCEPT` | Reply packets for inbound connections (WebUX, Telegram, A2A ingress) |
| `-m owner --uid-owner 1000 -j DROP` | **Drop everything else** |

**NAT chain (`OUTPUT`)** — pull HTTP/HTTPS into the proxy:

| Rule | Effect |
|---|---|
| `-t nat -A OUTPUT -m owner --uid-owner 1000 ! -o lo -p tcp --dport 80 -j REDIRECT --to-port 8444` | TCP/80 → transparent proxy |
| `-t nat -A OUTPUT -m owner --uid-owner 1000 ! -o lo -p tcp --dport 443 -j REDIRECT --to-port 8444` | TCP/443 → transparent proxy |

The NAT redirect happens **before** the filter table is consulted, so the
redirected packet now has destination `127.0.0.1:8444`, which then matches the
loopback `ACCEPT` in the filter chain. Net effect: any TCP/80 or TCP/443
attempt by the agent container — no matter what library issued it — lands at
the forward proxy.

This denies, by construction:

- **IMDS credential theft** (`169.254.169.254`) from the agent container
- **Direct data exfiltration** to any external host
- **Lateral movement** to other pods (NetworkPolicy adds belt-and-braces)

Source: `controller/src/reconciler/mod.rs::1356–1369` (egress-guard init container).

## Layer 2: Forward proxy (the policy point)

> This is where egress policy is **actually enforced**: every L7 destination
> is matched against the allowlist before bytes leave the router.
> The iptables layer above and the K8s `NetworkPolicy` below it are
> safety nets, not policy.

`inference-router/src/forward_proxy.rs` listens on `:8444` and handles **both**
paths B and C:

- **Path B (transparent):** packets arrive via NAT REDIRECT. The original
  destination is recovered from the kernel's `SO_ORIGINAL_DST` and the SNI is
  read from the TLS ClientHello.
- **Path C (CONNECT):** the client speaks HTTP `CONNECT host:port` first
  (Node's undici dispatcher does this when `HTTPS_PROXY=http://127.0.0.1:8444`).
  This is what `proxy-bootstrap.js` enables for Node 22, whose built-in
  `fetch()` ignores `HTTPS_PROXY` by itself.

Both feed the same decision pipeline below.

## Layer 3: `/egress/fetch` (explicit JSON tool)

Tools that need a request/response shape rather than a tunnel use the
`http_fetch` tool, which `POST`s JSON to `127.0.0.1:8443/egress/fetch` (path A).
The router executes the call, applies the same allowlist/blocklist/learn-mode
logic, and returns the response body to the agent — no tunnel is ever opened
from the agent container's network namespace.

Because the router can reach destinations the agent cannot (for example IMDS),
`/egress/fetch` also enforces these rules:

- Only `http` and `https` URLs are accepted. Missing, unparsable, or other-scheme
  URLs return `400`.
- The blocklist and allowlist are evaluated on the host the request is actually
  sent to: the parsed URL host, lower-cased, without a trailing dot.
- Private, loopback, link-local, CGNAT, and unspecified IP literals (IPv4,
  IPv6, and IPv4-mapped or NAT64 IPv6) and the names `localhost`, `*.local`,
  and `*.internal` are rejected with `403` before any connection is made.
- Every other hostname is resolved by the router. If **any** resolved address
  is private, the request is rejected with `403`; otherwise the router connects
  only to the addresses it validated, so a second DNS answer cannot redirect
  the connection (DNS rebinding). This applies in Learn and Strict mode and to
  allowlisted hosts. In-cluster services are not reachable through this path.
- Cloud metadata request headers (`Metadata`, `Metadata-Flavor`,
  `X-aws-ec2-metadata-token*`, `X-Google-Metadata-Request`) and hop-by-hop or
  proxy headers are not forwarded.
- Redirects are returned to the caller, never followed.

When the router itself is configured with an outbound HTTP proxy
(`HTTP_PROXY`/`HTTPS_PROXY`/`ALL_PROXY`), the proxy resolves the destination
host; the literal and local-name checks above still apply.

## Decision pipeline (shared by all three paths)

```mermaid
flowchart TD
  A_TOOL["Path A: agent tool<br/>POST /egress/fetch (:8443)"] --> CHECK
  B_NAT["Path B: lib fetch ()<br/>iptables NAT 80/443 → :8444"] --> FP
  C_PROXY["Path C: HTTPS_PROXY<br/>CONNECT → :8444"] --> FP
  FP["forward_proxy.rs<br/>extract host (SNI / Host / CONNECT)"] --> CHECK

  CHECK["blocklist::check_egress (host)"] --> BL{"Domain on<br/>blocklist?"}
  BL -->|yes| DENY["403 + audit reason"]
  BL -->|no| TLD{"High-risk TLD?<br/>.tk · .ml · .ga · .cf · .gq · .top · .buzz · .surf · .rest · .onion"}
  TLD -->|yes| DENY
  TLD -->|no| PRIV{"DNS resolves to<br/>private/loopback IP?<br/>(rebinding guard)"}
  PRIV -->|yes| DENY
  PRIV -->|no| MODE{"Egress mode"}
  MODE -->|learn| LOG["Append to learned set<br/>→ operator review (kars egress --learned)"]
  LOG --> ALLOW
  MODE -->|strict| AL{"Domain on signed allowlist?<br/>(parent-domain match)"}
  AL -->|yes| ALLOW["Tunnel / forward request"]
  AL -->|no| PEND["403 denied<br/>recorded in BlockedBuffer (/egress/learned/blocked)"]

  classDef bad fill:#fde2e1,stroke:#c0392b,color:#0b1220
  classDef good fill:#dff5e1,stroke:#27ae60,color:#0b1220
  classDef wait fill:#fff3cd,stroke:#d68910,color:#0b1220
  class DENY,PEND bad
  class ALLOW,LOG good
  class MODE,BL,TLD,PRIV,AL wait
```

Verified against `inference-router/src/forward_proxy.rs`,
`inference-router/src/egress_dns.rs`, and `inference-router/src/blocklist.rs`
(`check_egress`, the high-risk TLD list, the parent-domain allowlist match, and
the DNS rebinding guard). Denied attempts
under Strict mode are recorded in the slice-5a `BlockedBuffer`
(`GET /egress/learned/blocked`) — there is no in-process pending-approval queue.

## Learn → enforce lifecycle

```mermaid
stateDiagram-v2
  state "Learn mode" as Learn
  state "Operator review" as Review
  state "Enforce mode" as Enforce
  [*] --> Learn
  note right of Learn
    kars add <name>
    All domains logged
    Blocklist still enforced
  end note
  note right of Review
    kars egress <name> --learned
    operator approves into the baseline:
    kars egress <name> --approve <host>
  end note
  note right of Enforce
    kars egress <name> --enforce
    (egressMode=Strict + signed bundle)
    Only allowlisted hosts pass (host match)
    New domains → denied (not queued)
  end note
  Learn --> Review: operator inspects learned set
  Review --> Review: --approve / --deny (baseline + re-sign)
  Review --> Enforce: --enforce (seal: Strict + sign)
  Enforce --> Learn: --learn (rare; debugging only)
```


## Operator Workflow

Egress is driven by the `KarsSandbox` CRD and a cosign-signed allowlist bundle —
there is **no in-router approval queue**. "Approve" means *add to the baseline
`allowedEndpoints` and re-sign*; "enforce" means *switch `egressMode` to Strict
and sign the baseline*. For a temporary, time-boxed grant, use an
`EgressApproval` CR via `kars egress allow-extra` (see below).

### 1. Deploy with Learn Mode (default)

Learn mode is the default (`spec.networkPolicy.egressMode: Learn`). The blocklist
is still enforced — learn mode only affects unknown, non-malicious domains.

### 2. Review Discovered Domains

```bash
kars egress <name>           # Show status + summary
kars egress <name> --learned # Detailed list of discovered domains
kars egress <name> --pending # Learned domains not yet in the allowlist
```

### 3. Approve Trusted Domains (into the signed baseline)

```bash
kars egress <name> --approve api.telegram.org        # defaults to :443; re-signs
kars egress <name> --approve example.com:8443        # explicit port
```

`--approve` adds the host (default port `443`) to `spec.networkPolicy.allowedEndpoints`
and re-signs the bundle by default (pass `--no-sign` only for local dev). Approving
a parent domain (e.g. `telegram.org`) covers its subdomains.

For a **temporary** grant that expires on its own (no re-sign needed):

```bash
kars egress allow-extra <name> --host api.telegram.org --ttl PT4H --reason "incident INC-123"
```

### 4. Lock Down (seal)

```bash
kars egress <name> --enforce     # egressMode=Strict + sign the baseline
```

After sealing, only allowlisted `host:port` pairs are reachable. Any new domain
the agent tries to reach is **denied** (it is still recorded in the learn buffer
for review via `--pending`, but there is no pending-approval queue that widens
egress automatically).

## CLI Reference

| Command | Description |
|---------|-------------|
| `kars egress <name>` | Show egress status (blocklist, learn mode, counts) |
| `kars egress <name> --pending` | Show learned domains not yet in the allowlist |
| `kars egress <name> --approve <domain[:port]>` | Add a domain to the baseline allowlist (default port 443) and re-sign |
| `kars egress <name> --deny <domain>` | Remove a domain from the baseline allowlist and re-sign |
| `kars egress <name> --allowlist` | Show currently approved domains |
| `kars egress <name> --learned` | Show domains discovered during learn mode |
| `kars egress <name> --enforce` | Seal: switch to Strict egress mode and sign the baseline |
| `kars egress <name> --learn` | Enable learn mode (durable: patches `egressMode`) |
| `kars egress <name> --no-learn` | Disable learn mode (switches to Strict) |
| `kars egress <name> --status` | Show blocklist and learn mode status |
| `kars egress allow-extra <name> --host <h> --ttl <dur> --reason <r>` | Grant a temporary, TTL-scoped egress host via an `EgressApproval` CR |
| `kars egress <name> --namespace <ns>` | Target a specific Kubernetes namespace |

The CLI discovers the running pod via `kubectl get pods` and executes `curl`
commands inside the `inference-router` container to interact with the router API.

## API Endpoints (Router)

All endpoints are served by the inference router on `127.0.0.1:8443`.

| Endpoint | Method | Description |
|----------|--------|-------------|
| `/egress/fetch` | POST | Proxy an HTTP request (blocklist → allowlist → learn) |
| `/egress/allowlist` | GET | List approved domains (from the compiled bundle) |
| `/egress/learned` | GET | List domains discovered in learn mode |
| `/egress/learned/clear` | POST | Clear learned domains (after export/review) |
| `/egress/learned/blocked` | GET | List egress attempts blocked under Strict mode |
| `/egress/learn` | POST | Toggle learn mode at runtime (`{"enabled": true|false}`) |
| `/blocklist/status` | GET | Blocklist status (enabled, domain count, learn mode) |
| `/blocklist/check` | POST | Check if a domain is blocklisted |

> **Removed (Slice 5c.1):** the in-process approval endpoints `/egress/approve`,
> `/egress/deny`, `/egress/pending`, and `/egress/enforce` no longer exist. The
> allowlist is now sourced exclusively from the controller-published,
> cosign-verified bundle (`spec.networkPolicy.allowlistRef`), built from
> `allowedEndpoints`; runtime widening is an `EgressApproval` CR. The CLI flags
> `--approve`/`--deny`/`--enforce` operate on the CRD + signing pipeline, not
> these routes.

### `/egress/fetch` Request/Response

**Request:**
```json
{
  "url": "https://api.telegram.org/bot.../sendMessage",
  "method": "POST",
  "headers": {"Content-Type": "application/json"},
  "body": "{\"chat_id\": 123, \"text\": \"Hello\"}"
}
```

**Success (200):**
```json
{
  "status": 200,
  "headers": {"content-type": "application/json", "...": "..."},
  "body": "{\"ok\": true, \"result\": {...}}"
}
```

**Denied (403):**
```json
{
  "error": "Domain 'evil.com' not on allowlist — denied under Strict egress",
  "url": "https://evil.com/exfil",
  "action": "If legitimate, add it to the baseline: 'kars egress <name> --approve evil.com' (re-signs), or grant temporarily with 'kars egress allow-extra <name> --host evil.com --ttl PT1H --reason ...'."
}
```

**Private or internal target (403):** returned for private IP literals, local
names, and hostnames that resolve to any private address.
```json
{
  "error": "Cannot fetch from private/internal addresses",
  "url": "http://169.254.169.254/metadata/identity/oauth2/token"
}
```

**Invalid request (400):** a missing or unparsable `url`, a scheme other than
`http`/`https`, or a URL without a host.
```json
{
  "error": "Only http and https URLs are supported"
}
```

## Blocklist

The blocklist engine combines multiple layers of threat intelligence:

| Source | Description | Update Frequency |
|--------|-------------|-----------------|
| **Seed file** | Curated domain list loaded from ConfigMap at startup | On pod restart |
| **OISD** | Community-maintained blocklist (50k+ domains) | Every 6 hours |
| **Opt-in feeds** | Feeds named in `BLOCKLIST_EXTRA_FEEDS` (none by default, see below) | Every 6 hours |
| **High-risk TLDs** | `.tk`, `.ml`, `.ga`, `.cf`, `.gq`, `.top`, `.buzz`, `.surf`, `.rest`, `.onion` | Static |
| **Bare IP blocking** | URLs with IP addresses instead of domains | Static |

Key properties:
- Stored in `Arc<RwLock<HashSet<String>>>` — lock-free reads, rare write locks
- Parent domain matching: blocking `example.com` also blocks `sub.example.com`
- Max 500,000 domains per source (seed file, OISD, each extra feed) and 1,000,000 across
  all sources (memory safety limits). A source that would pass the total gets only the
  space the others leave, and the router logs the truncation.
- **Always enforced**, even when learn mode is on

### Auto-Refresh

The blocklist stays current through multiple refresh mechanisms:

| Mechanism | Frequency | Source |
|-----------|-----------|--------|
| Router background task | Every 6 hours | Fetches the latest [OISD](https://oisd.nl/) list and any opt-in feeds |
| K8s CronJob | Every 6 hours | Updates the ConfigMap mounted at `/etc/kars/blocklist/domains.txt` |
| GitHub Actions CI | Daily | Refreshes the seed file in the repository (≤ 24h old) |

**Safe refresh:** Each source keeps the entries of its last successful load. When OISD or an
extra feed fails, the router keeps that source's previous entries until it loads again and
logs a warning naming the source, so a partial outage does not weaken coverage. A feed that
has never loaded adds nothing until it does (also logged). No wipe-on-failure.

### Opt-in Feeds

OISD is the only built-in feed. Operators can add more with `BLOCKLIST_EXTRA_FEEDS`, a
comma-separated list of `hosts:<https-url>` (hostfile lines, `0.0.0.0 domain`) and
`domains:<https-url>` (one domain per line) entries. It is empty by default.

Set it on the controller, which forwards it to every router:

```yaml
controller:
  extraEnv:
    - name: BLOCKLIST_EXTRA_FEEDS
      value: "domains:https://hole.cert.pl/domains/v2/domains.txt"
```

- `https` URLs only, without credentials in the URL. Invalid entries are skipped with a
  warning in the router log, which names the entry by its position, not by its URL.
- A feed must answer `200` from the configured URL. Redirects are not followed (the
  router's HTTP client never follows them), so configure the URL that serves the list.
- Fetch errors are logged with the feed host only, never the URL or its query string, so
  a token in the query stays out of the logs.
- At most 8 extra feeds. Each one has the same caps as OISD: 60 s timeout, 50 MB body
  (checked while the body streams in, after decompression), 500,000 domains, within the
  1,000,000-domain total.
- Loaded by the router only. The CronJob and the seed file stay OISD-only, since the
  ConfigMap is capped at 1 MiB.
- A listed domain is a hard deny like any other blocklist entry, so add only feeds you
  trust.

Examples of public feeds:

| Feed | Entry |
|------|-------|
| [CERT Polska warning list](https://cert.pl/en/warning-list/) | `domains:https://hole.cert.pl/domains/v2/domains.txt` |
| [NetAPI compromised domains](https://netapi.com/compromised-urls/) (CC BY 4.0) | `hosts:https://netapi.com/api2/?method=compromised&dataset_type=url&format=hosts` |

## Agent Integration

Agents use the `http_fetch` tool to make external HTTP requests. The tool
is implemented as a `POST` to the local inference router:

```json
{
  "url": "https://api.telegram.org/bot.../sendMessage",
  "method": "POST",
  "headers": {"Content-Type": "application/json"},
  "body": "{\"chat_id\": 123, \"text\": \"Hello\"}"
}
```

The agent never has direct network access — every request is audited, checked
against the blocklist, and subject to the allowlist/learn-mode policy. All
decisions are recorded in the governance audit log.

## Source Files

| File | Description |
|------|-------------|
| `inference-router/src/blocklist.rs` | Blocklist engine, allowlist, learn mode |
| `inference-router/src/routes/egress.rs` | HTTP handlers for `/egress/*` endpoints |
| `cli/src/commands/egress.ts` | CLI `kars egress` command |
| `controller/src/reconciler/mod.rs` | iptables init container + NetworkPolicy generation |

## Signed OCI egress allowlist

This adds supply-chain integrity for egress allowlists.
The `--sign` flag seals the current allowlist as a content-addressed,
cosign-signed OCI artifact and wires the digest into the `KarsSandbox` CRD
so the controller can verify it on every reconcile.

### Signing an allowlist

```bash
kars egress <name> --enforce --sign \
  --registry myacr.azurecr.io \
  [--repository policy/egress-allowlist/<name>] \
  [--sign-mode keyless|identity-token|keyed] \
  [--sign-key azurekms://...]
```

`--sign` must be combined with `--enforce` or `--approve` — using it alone is
an error.

**What happens (in order):**

1. CLI reads `KarsSandbox.spec.networkPolicy.allowedEndpoints` +
   `metadata.generation`.
2. Builds a byte-stable canonical YAML (`buildCanonicalAllowlist`): keys
   sorted, no trailing whitespace, LF line endings, `generation` and the
   AMID list baked in.
3. Pushes the artifact to the registry via `oras` (`buildOrasPushArgv`).
4. Signs the OCI manifest with `cosign` (`buildCosignSignArgv`).
5. Patches `spec.networkPolicy.allowlistRef` with the resulting
   `<registry>/<repo>@sha256:<digest>` reference (`buildPatchArgv`).
6. If `oras push` or `cosign sign` fails, the patch is skipped — no orphan
   `allowlistRef` ever lands on a `KarsSandbox`.

### Sign-mode auto-detection

| Environment | Auto-detected mode | Trigger condition |
|-------------|--------------------|-------------------|
| Interactive TTY | `keyless` | No `SIGSTORE_ID_TOKEN` / `OIDC_TOKEN`, TTY attached |
| GitHub Actions / CI | `identity-token` | `SIGSTORE_ID_TOKEN` or `OIDC_TOKEN` set |
| Explicit KMS | `keyed` | `--sign-mode keyed --sign-key azurekms://...` |

Override with `--sign-mode` if auto-detection picks the wrong mode.

### Controller verification

When `spec.networkPolicy.allowlistRef` is set the controller verifies the
artifact on every reconcile using the `SignerPolicy` ConfigMap.

**`SignerPolicy` ConfigMap wire shape** (name: `kars-signer-policy`,
namespace: `kars-system`):

```yaml
apiVersion: v1
kind: ConfigMap
metadata:
  name: kars-signer-policy
  namespace: kars-system
data:
  fulcioIssuers: |
    https://token.actions.githubusercontent.com
    https://accounts.google.com
  sanPatterns: |
    https://github.com/Azure/kars/*
    *.microsoft.com
```

Both keys are required and must contain at least one non-comment line.
A malformed or empty ConfigMap sets `SignerPolicyMalformed` condition and
blocks verification — there is no silent fallback to permissive defaults.
If the ConfigMap is absent, the controller falls back to the
`KARS_SIGNER_FULCIO_ISSUERS` / `KARS_SIGNER_SAN_PATTERNS`
environment variables as an emergency operator override.

### Status conditions on `KarsSandbox`

| Condition | Value | Meaning |
|-----------|-------|---------|
| `AllowlistVerified` | `True / Verified` | Artifact fetched, signature verified, allowlist applied |
| `AllowlistVerified` | `False / VerifyFailed` | Signature check failed — sandbox stays on last-known-good |
| `AllowlistDrift` | `True / InlineDiffersFromArtifact` | `spec.networkPolicy.allowedEndpoints` diverges from the signed artifact |
| `AllowlistDrift` | `False / InSync` | Inline and artifact are identical |

These conditions are only emitted when `spec.networkPolicy.allowlistRef` is
set. An unset `allowlistRef` leaves both conditions absent.

**Fail-closed behaviour:** if no last-known-good (LKG) allowlist is cached
and verification fails, `status.failClosedNoLkg` is set to `true` and
the sandbox NetworkPolicy blocks all egress until a valid artifact is
reachable.

### Status

| Mode | Behaviour |
|-------|-----------|
| **Advisory** (current) | Non-authoritative — inline `spec.networkPolicy.allowedEndpoints` is still the source of truth. Signed artifact is advisory. |
| **Authoritative** (on roadmap) | Signed artifact becomes the only source of truth; inline field is read-only. |

### GitOps mode (`--emit-manifest`)

To produce a Kubernetes manifest instead of patching live:

```bash
kars egress <name> --enforce --sign \
  --registry myacr.azurecr.io \
  --emit-manifest ./egress-allowlist-<name>.yaml
```

The emitted manifest is a `KarsSandbox` patch fragment with
`spec.networkPolicy.allowlistRef` pre-filled. Commit it to Git;
apply with `kubectl apply -f`. The YAML is deterministic (same input
→ same bytes) to enable diff-based drift detection in CI.

### Required tools

| Tool | Purpose |
|------|---------|
| `oras` | Push OCI artifacts to ACR |
| `cosign` | Sign + verify OCI manifests |

Both must be in `$PATH`.

### Source files

| File | Role |
|------|------|
| `cli/src/commands/egress/sign.ts` | Producer: `buildCanonicalAllowlist`, `buildOrasPushArgv`, `buildCosignSignArgv`, `buildPatchArgv`, `buildEmitManifestYaml`, `autoDetectSignMode` |
| `controller/src/signer_policy.rs` | `SignerPolicy` ConfigMap watcher, `SharedSignerPolicy` state, `SignerPolicyState` |
| `controller/src/policy_fetcher.rs` | `AllowlistVerified` / `AllowlistDrift` conditions, fail-closed logic |

## Ephemeral approvals — `EgressApproval` CR

Sometimes an agent needs to reach a host *just once* — debugging, a
short-lived API key validation, a one-shot data import. Editing the
baseline `KarsSandbox.spec.networkPolicy.allowedEndpoints` for these is
poor hygiene: the change persists indefinitely, ripples through GitOps,
and pollutes audit history. **`EgressApproval`** is the explicit, ephemeral,
auditable grant lane.

### Shape

```yaml
apiVersion: kars.azure.com/v1alpha1
kind: EgressApproval
metadata:
  name: debug-stripe-2026-05-14
  namespace: kars-system   # same namespace as the sandbox
spec:
  sandbox: my-agent             # name of the sibling KarsSandbox
  hosts:                        # 1..16 entries (small scoped grants only)
    - host: api.stripe.com
      port: 443
    - host: hooks.stripe.com
  reason: "INC-4421 debug pipe"  # 1..512 chars, no ASCII control bytes
  ticket: "INC-4421"             # optional, 1..128 chars
  ttl: PT2H                      # ISO 8601, ≤ 7 days (helm-tunable ceiling)
```

### Lifecycle

```
                           ┌──────────────────┐
                           │     Pending      │
                           │ BlockedOnSandbox │  ← sibling sandbox not Ready yet
                           └────────┬─────────┘
                                    │ sandbox reaches phase=Ready
                                    ▼
                           ┌──────────────────┐
                           │     Pending      │
                           │ AwaitingRouter   │  ← merged-allowlist CM written,
                           └────────┬─────────┘    router hasn't echoed digest yet
                                    │ router POSTs loaded digest matching merged
                                    ▼
                           ┌──────────────────┐
                           │      Active      │   ← grant is LIVE on data plane
                           │ RouterConfirmed  │
                           └────────┬─────────┘
                                    │ now ≥ status.expiresAt
                                    ▼
                           ┌──────────────────┐
                           │     Expired      │   ← terminal; CM file removed,
                           │     Expired      │      finalizer dropped
                           └──────────────────┘
```

The controller computes a merged-allowlist sha256 digest (baseline
`allowedEndpoints` ∪ all approval hosts, length-prefixed canonical
encoding) and writes per-approval files into a sibling ConfigMap
`karssandbox-<sandbox>-egress-approvals`. The inference-router mounts
this CM, unions the entries with the baseline allowlist, and POSTs the
loaded digest back to `controller/internal/policy-status`. **The
controller only promotes `phase=Pending → Active` when the loaded digest
exactly matches the compiled merged digest** — the same `Ready ⇔
router echo` invariant used by `ToolPolicy`, `InferencePolicy`, and
`KarsMemory`.

On TTL expiry the reconciler:

1. removes the per-approval file from the sibling CM,
2. recomputes the merged digest,
3. stamps `phase=Expired` (terminal),
4. drops the finalizer so the API server can garbage-collect the CR.

### CLI (operator surface)

```bash
# Grant
kars egress allow-extra <sandbox> \
  --host api.stripe.com:443 \
  --host hooks.stripe.com \
  --reason "INC-4421 debug pipe" \
  --ticket INC-4421 \
  --ttl PT2H

# List active + pending grants for a sandbox
kars egress approvals <sandbox>

# Revoke early (before TTL elapses)
kars egress revoke debug-stripe-2026-05-14
```

`allow-extra` builds an `EgressApproval` CR and applies it via `kubectl
apply -f -`. `approvals` filters by `spec.sandbox`. `revoke` deletes the
CR — the finalizer takes care of tearing down the merged-allowlist file
and recomputing the digest.

### Headlamp panel

The kars Headlamp plugin registers `EgressApproval` in the sidebar
(list view, CR detail page). Every `KarsSandbox` detail page also renders
an **Egress Approvals** card listing all approvals scoped to that sandbox
with columns: NAME, PHASE, HOSTS, TTL, EXPIRES, REASON, MERGED-DIGEST.

### Why a separate CRD instead of a `KarsSandbox` field?

| Concern | Inline field | Separate CR |
|---------|--------------|-------------|
| TTL / expiry | Operator-tracked, error-prone | Built into reconciler |
| Audit trail | Mixed with baseline edits in Git | Standalone resource, distinct audit events |
| Finalizer cleanup on expiry | n/a | Reconciler removes file, drops finalizer |
| Cross-team review | Touching the agent spec | Touching just the grant |
| Revoke | Edit + apply baseline | `kubectl delete egressapproval <name>` |
| Multi-grant composition | Manual list management | Each grant is an independent resource |

Inline `allowedEndpoints` remains the durable baseline. `EgressApproval`
is the short-lived overlay. The router computes the union and enforces
that on every outbound request.

### Status conditions

| Type | Status | Reason | Meaning |
|------|--------|--------|---------|
| `Ready` | `True` | `RouterConfirmed` | Grant is live on the data plane. |
| `Ready` | `False` | `BlockedOnSandbox` | Sibling `KarsSandbox` is not yet `phase=Ready`. |
| `Ready` | `False` | `AwaitingRouterEcho` | Merged CM written; router hasn't echoed digest yet. |
| `Ready` | `False` | `ReasonInvalid` | `spec.reason` violated server-side validation. |
| `Ready` | `False` | `Expired` | Terminal — TTL elapsed; grant is no longer in effect. |
| `Progressing` | `False` | `Active` / `Expired` | Reconciler is idle. |
| `Progressing` | `True` | (other) | Reconciler is currently working toward the goal. |

`status` also exposes `effectiveAt`, `expiresAt`, `mergedDigest`,
`hostCount`, and `usageCount` for operator visibility.

### TTL ceiling

Hard ceiling is 7 days (`604800s`). Helm chart defaults to 24h via
`EGRESS_APPROVAL_MAX_TTL_SECONDS` on the controller deployment. Set
`controller.egressApproval.maxTtlSeconds` to tighten.

### Audit

Every approval emits a Kubernetes Event on each phase transition. For
production audit, watch the controller's structured logs for
`event=egress_approval_state_change` (includes `sandbox`, `name`,
`phase`, `reason`, `mergedDigest`, `hostCount`, `ttlSeconds`,
`ticket?`, `effectiveAt`, `expiresAt`).
