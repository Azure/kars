<!-- Copyright (c) Microsoft Corporation.
Licensed under the MIT License. -->

# kars Headlamp Plugin

Adds an **kars** sidebar to the [Headlamp](https://headlamp.dev/) Kubernetes
dashboard with list + detail views for the 11 kars custom resources:

- KarsSandbox
- InferencePolicy
- KarsMemory
- McpServer
- A2AAgent
- ToolPolicy
- TrustGraph
- KarsPairing
- KarsEval
- EgressApproval
- **KarsSREAction** (Slice 3 — operator-approved typed apply-fix)

## SRE Console (Slice 4 primary UX)

`/kars/sre` is the dedicated console for the kars-sre operator —
the page a new shift opens to triage cluster health. It bundles:

- 🔴 **Pending Approval** — KarsSREActions awaiting the operator's
  decision, with inline **Approve** / **Reject** buttons that
  PATCH `.spec.approval.state` directly (no terminal hop).
- 🔄 **In-flight** — actions the controller is currently
  executing or watching for recovery.
- 📊 **Cluster Health** — sandbox phase + degraded count summary.
- 🚨 **Active Incidents** — failure-class events from `kars-*`
  namespaces in the last 15 min (same filter the proactive
  watcher uses).
- ✅ **Recent** — terminal-phase actions (Recovered / Failed /
  Expired / Rejected) from the last hour for post-incident review.

Live-updates via Headlamp's `useList()` (watch + long-poll) so the
Proposed → Approved → Applied → Recovered walk is visible without F5.

SRE views use the signed-in user's Kubernetes permissions. Failed sandbox,
action, or workload reads appear as **SRE state unavailable**, not an absent
installation, empty approval queue, or healthy cluster. The install prompt
requires a successful sandbox inventory read. Signing in through OIDC does not
grant additional Kubernetes access.

The sibling **`/kars/sre/chat`** page embeds the Hermes WebUI in
an iframe (local port-forward by default, apiserver service-proxy
fallback). Run `kars connect sre --web --port 18789` in another
terminal to populate the iframe.

Detail panes show `.spec`, `.status`, and a typed Conditions table with
status colouring (Ready / Provisioned → green, Degraded / Failed → red,
everything else → amber).

Policy metrics are fleet-wide aggregates, not per-policy attribution.
ToolPolicy enforcement shows the controller's confirmation and report because
its status does not expose a separate loaded digest. InferencePolicy and
KarsMemory retain their compiled-versus-loaded digest comparisons.

> **Status chip semantics.** Chips are **reason-aware**: when the
> `Ready` condition carries a hard-failure reason
> (`SignatureMismatch`, `BundleVerifyFailed`, `AuthMisconfigured`,
> `MemoryStoreMissing`, `RuntimeAdapterMissing`, `ShapeInvalid`,
> `AllowlistDrift`, `PolicyCompileFailed`) the chip renders **red**;
> transient reasons (`AwaitingRouterEnforcement`,
> `AwaitingFoundryProvisioning`, `NoSandboxesReferencing`, `Pending`)
> render **amber**. The reason is appended as a secondary muted label.
> The KarsSandbox detail pane renders **all** servers referenced by
> `governance.mcpServerRefs[]` via `McpServerFleetCard` (per-server
> phase + reason + JWKS digest + tool count + `MISSING` chip for
> dangling refs).

## Build

Use Node.js 22 for the plugin build toolchain.

```bash
npm ci
npm test
npm run build       # → dist/main.js
```

The Headlamp Plugin Build & Test CI job installs this lockfile, runs the tests
and production bundle build, and audits dependencies. Vitest, its mocker and
Istanbul coverage provider use paired patched versions through npm overrides.
Passing these checks does not establish installed Headlamp acceptance.

### Dependency maintenance

Keep Vitest, its mocker and Istanbul coverage provider paired at 4.1.12, with
Vite 6.4.5 and the Storybook 9.1.21 security override. Refresh compatible
transitives in the lockfile rather than replacing the Headlamp toolchain.
Three scoped overrides cross upstream dependency ranges because their current
major lines have no published fix for the corresponding advisory:

| Consumer | Override | Compatibility contract |
| --- | --- | --- |
| React docgen and quick-temp's rimraf 5 | glob 10 → 14.0.6 (`GHSA-3g3m-2fjr-6pw4`, `GHSA-qxr8-q827-836c`, `GHSA-c6wh-w8c3-cv3g`) | Retains `globSync`, promise-based `glob`, absolute string results and cancellation; neither consumer uses the removed CLI shell option. |
| TypeScript ESLint | minimatch 10 → 11.0.9 (`GHSA-g3hv-75wg-m249`, `GHSA-cf2h-pxjq-68xw`, `GHSA-c859-jr93-m5j4`) | Retains the named `minimatch` function with `dot`; legacy callable minimatch 3 stays separate. Glob 14 owns its compatible minimatch 11 implementation rather than overriding glob 10's internals. |
| Storybook webpack builder | webpack-dev-middleware 6 → 7.4.6 (`GHSA-g84c-rxfj-3j2c`) | Retains the webpack 5 middleware and callback lifecycle. Version 7 requires Node ≥18.12 and memfs 4; Node 22 satisfies this. The published 7.4.6 release includes the containment fix. |

Scope the glob overrides to React docgen and `quick-temp → rimraf` explicitly.
With a broad `glob@^10` override, npm 10.9.9 restores glob 10 under quick-temp
and rejects this lockfile, while npm 11 accepts it. Validate manifest-only copies
with the hosted npm version using `npm ci --dry-run --ignore-scripts --no-audit`
before publishing; do not generate the lock from an existing `node_modules` tree.

`src/dependency-contracts.test.ts` covers those consumer APIs, a real in-memory
webpack middleware lifecycle, and rejection of the non-slash-terminated
`publicPath` traversal. Run the clean install, complete tests, production build,
and all-severity audit on GitHub after any lockfile update; a static comparison
against previously reported advisories is not a fresh audit.

Two known low-severity advisories currently have **no published patched version**
and remain unresolved, not suppressed:

- [`GHSA-gcqx-w48m-w2h4`](https://github.com/advisories/GHSA-gcqx-w48m-w2h4):
  Headlamp → Storybook react-webpack5 → builder-webpack5 →
  fork-ts-checker-webpack-plugin 8 → deepmerge 4.3.1. The checker merges build
  configuration; this is development tooling, not a plugin runtime dependency.
- [`GHSA-848j-6mx2-7j84`](https://github.com/advisories/GHSA-848j-6mx2-7j84):
  Headlamp → vite-plugin-node-polyfills → node-stdlib-browser → crypto-browserify
  → browserify-sign/create-ecdh → elliptic 6.6.1. Headlamp's maintained Vite config
  enables only process, buffer and stream polyfills, not crypto. This reduces
  current bundle reachability but does not clear the installed dependency finding
  or establish the security of the separately supplied Headlamp host.

A maintained-release check also found no dependency-removal path: Headlamp
0.14.0 still declares both Storybook's webpack framework and the Node polyfill
plugin. Storybook builder-webpack5 9.1.21 retains fork-ts-checker 8; even
builder-webpack5 10.6.5 retains fork-ts-checker 9.1.0, which still requires
`deepmerge ^4.2.2`. Vite's polyfill plugin 0.28.0 still requires
node-stdlib-browser 1.3.1, whose crypto-browserify route still requires elliptic.
These are ordinary, non-optional dependencies. Polyfill `include`, `exclude`,
and `overrides` configure bundle aliases, not the installed dependency graph;
the existing limited `include` setting therefore cannot remove the audit finding.

Neither dependency is removed or replaced with an API-incompatible library to
make the audit appear clean. Both remain in full dependency audit coverage.
All-severity clearance requires a maintained upstream release that fixes or
replaces these dependencies; upgrading the checked toolchain versions alone
does not achieve it.

The lockfile keeps `tar` on 7.5.24, the newest 7.x release. The tar advisories
published from 2026-12-01 (for example `GHSA-25mm-r35j-6hgm` and
`GHSA-9239-v992-p74f`) are fixed only in tar 8. Tar 8 is a new API: it has no
Node.js stream `extract`, which `@headlamp-k8s/pluginctl` 0.1.1 pipes through
for the build tool's `install` and `update` commands. Headlamp 0.14.0 still
requires tar 7. The Headlamp audit therefore remains blocking until upstream
supports tar 8 or the maintainers accept a reviewed tar 8 override. Tar is
development tooling only; this plugin's build does not extract archives.

The Core Helm installation packages this plugin into the AL3 Headlamp image.
Build `sandbox-images/headlamp/Dockerfile` from the repository root; update that
image through the owning Core release, not by copying files into a running pod.
The CLI preserves this bundled plugin when it detects a Core-owned Headlamp.
See [AL3 Headlamp packaging](../../sandbox-images/headlamp/README.md) for access
and authentication requirements.

For standalone CLI installations, `kars dev --target local-k8s` builds the plugin
and mounts it through a ConfigMap. That legacy installation is separate from the
Core-owned immutable image.

## Standalone install (manual)

Only use this on an independently managed, writable Headlamp installation.
It is not supported on the Core chart's read-only AL3 image.

```bash
# Build
npm install && npm run build

# Copy into a running Headlamp pod
POD=$(kubectl get pod -n headlamp -l app.kubernetes.io/name=headlamp -o jsonpath='{.items[0].metadata.name}')
kubectl cp dist headlamp/$POD:/headlamp/plugins/kars
kubectl rollout restart deployment/headlamp -n headlamp
```

## Adding a new CRD

The plugin is data-driven. Append one entry to `KARS_CRDS` in
`src/index.tsx` — list/detail routes and the sidebar entry are
generated automatically. No per-CRD boilerplate required.

## Mesh Topology + observability

The **Mesh Topology** sidebar entry renders a live SVG tree of the AGT mesh:

```
                  AGT Relay
                /     |     \
      controller   controller   controller
       / | \         |           / \
      sub sub sub   sub         sub sub
```

Layout is built from `KarsSandbox` CRs grouped by the
`kars.azure.com/parent=<name>` label (the same label the
`kars operator` CLI uses for its blessed-TUI topology).
Sandboxes without the label are controllers (top tier); sandboxes
with it are sub-agents fanned out under their parent.

### Data sources

| Datum | Prometheus query (5 s poll) |
|-------|-----------------------------|
| Per-sandbox mesh msgs sent (lifetime) | `kars_mesh_messages_sent_total` |
| Per-sandbox mesh msgs received (lifetime) | `kars_mesh_messages_received_total` |
| Per-sandbox mesh msgs sent (5 m increase) | `sum by (sandbox) (increase(kars_mesh_messages_sent_total[5m]))` |
| Per-sandbox mesh msgs received (5 m increase) | `sum by (sandbox) (increase(kars_mesh_messages_received_total[5m]))` |
| Local AGT trust-graph size | `kars_agt_known_agents` |
| Relay connected agents | `sum(agentmesh_relay_connected_agents)` |
| Relay throughput (msg/s, 5 m) | `sum(rate(agentmesh_relay_messages_routed_total[5m]))` |
| Relay totals (routed / stored / delivered) | `sum(agentmesh_relay_messages_{routed,stored,delivered}_total)` |

The `sandbox=<name>` label on every per-sandbox metric is added at
**scrape time** by the `kars-sandbox-router` PodMonitor in
`deploy/helm/kars/templates/monitoring-podmonitor.yaml` (relabel:
`__meta_kubernetes_pod_label_kars_azure_com_sandbox` →
`sandbox`). The Rust router exports plain `IntCounter`s — no
in-process per-sandbox cardinality.

### What the counter actually counts

`kars_mesh_messages_{sent,received}_total` ticks **once per
WebSocket frame** that the inference router proxies between OpenClaw
and the relay (in `inference-router/src/routes/mesh.rs`). Concretely:

- ✅ **Counted**: KNOCK (Signal-Protocol session establishment),
  X3DH bundle exchange, every encrypted `mesh_send` call, and the
  explicit `sendHeartbeat()` ticks `agt-transport.ts` schedules
  every 30 s (vanilla AGT MeshClient doesn't auto-heartbeat —
  see `vendor/` patch notes).
- ❌ **Not counted**: WebSocket `Ping` / `Pong` keepalives — the
  router short-circuits these with `continue` before the
  `fetch_add`. Registry HTTP calls (`/v1/agents/...`,
  `/v1/agents/{did}/heartbeat`) also don't count — those go over
  HTTP, not the WS relay.

**Why sent ≫ received early on:** a fresh sandbox emits ≥ 1 KNOCK
per peer it's aware of (e.g. execbrief with 3 sub-agents → ≥ 3
KNOCKs) plus a heartbeat every 30 s, but only receives back the
relay's KNOCK-ack (single inbound frame) until a real conversation
starts. The counters reset on pod restart — they live in the
router process, not the relay.

### Per-node decorations

For each controller / sub-agent circle the plugin renders:

- `↑<sent_lifetime> ↓<received_lifetime>` (counter values)
- `N children · M trust`, where:
  - **children** = sub-agent CRs labeled
    `kars.azure.com/parent=<this>`. Deterministic; comes
    straight from the Kubernetes API.
  - **trust** = peers in *this* router's local AGT trust graph
    (`kars_agt_known_agents`). Only populates after live
    traffic and resets to 0 on pod restart — so for a freshly
    restarted controller you'll see `3 children · 0 trust` until
    the first KNOCK round-trip completes.

Edge thickness ∝ traffic (5 m rate, sum of sent+received). Two
pulse colours per relay-edge:

- **Yellow** (sandbox → relay): outbound msgs, speed ∝ sent rate
- **Light blue** (relay → sandbox): inbound msgs, speed ∝ recv rate

Controller → sub-agent edges are dashed (logical hierarchy; the
actual frames still flow via the relay).

### Channel discovery

Credential discovery uses the logged-in operator's existing Kubernetes permissions.
Denied or failed Secret reads are shown as unavailable, never as “No channels
configured.” Loading is explicit; any known inline channels remain visible with
an incomplete-discovery notice. The plugin does not grant additional Secret access.

### Token Usage panels

The Overview page and each KarsSandbox detail page also render a
**💰 Token Usage (24 h)** card that joins:

- `InferencePolicy.spec.tokenBudget.{dailyTokens,perRequestTokens}`
  (read via Headlamp's Kubernetes client)
- `sum by (sandbox) (increase(kars_tokens_total[24h]))` from
  Prometheus

The sandbox → policy link uses
`KarsSandbox.spec.inferenceRef.name` in the sandbox CR's namespace.
Declared daily/per-request settings are shown separately from observed usage;
they do not establish effective account limits. Record-only beta accounting has
no spending ceiling, and these metrics cannot determine remaining budget or expiry.
The panels therefore do not compute remaining tokens, utilization or over-budget
warnings from a rolling window. Production enforcement remains unchanged.
Loading, failed, malformed and non-finite telemetry is displayed as unavailable,
not zero consumption. Missing sandbox/direction samples stay unknown; the fleet
total includes only observed sandboxes and reports its sample coverage.

### Grafana connection

Grafana is optional (`monitoring.grafana.enabled`, disabled by default). Without
an explicit endpoint, both dashboard entry points check the selected cluster's
`monitoring/kps-grafana` Service using the operator's existing permissions. Missing,
loading and forbidden discovery are distinguished; an absent installation does
not render a broken iframe.

For local Headlamp, the documented `kars headlamp` command starts the Grafana
forward on port 3000 when that Service exists. For remote or separately managed
Grafana, set the existing `window.KARS_GRAFANA_URL` override to its browser-reachable
HTTP(S) base URL (including any subpath). Remote Headlamp never assumes a localhost
Grafana. URL credentials, query strings, fragments and non-HTTP(S) schemes are
rejected. Both entry points open Grafana in a separate tab, preserving the selected
sandbox filter and Grafana's authenticated session. Headlamp does not embed Grafana:
its default anti-framing policy and browser cookie protections remain unchanged.
The inference-policy link remains available while telemetry is loading or failing.
Idle inference and policy-evaluation histograms show **No observations**, not zero
latency; absent evaluation counters show **No samples**, not a fabricated count.

### Prometheus connection

By default the plugin queries the existing standalone stack's
`monitoring/kps-kube-prometheus-stack-prometheus:9090` Service through Headlamp's
authenticated Kubernetes API proxy, pinned to the selected cluster. The logged-in
operator needs `get` on `services/proxy` for that Service in `monitoring`; the
Headlamp pod's ServiceAccount is not granted this access on the operator's behalf.
Switching clusters invalidates the previous telemetry, including late responses.

For a separately managed endpoint, explicitly set
`window.KARS_PROMETHEUS_URL = 'https://...'` (or `http://127.0.0.1:19091` for an
intentional local forward). External requests do not receive Kubernetes
credentials and require the endpoint's normal browser/CORS access.

The Core chart's monitoring dependency or the separate standalone observability
installer supplies Prometheus. Missing Services, denied proxy access and unavailable
endpoints remain explicit telemetry failures. There is no automatic fallback to a
local forward or a different cluster.
