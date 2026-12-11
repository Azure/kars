# Changelog

All notable changes to kars will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased] — `crd-well-oiled-machine`

## [0.1.28] — 2026-12-11

### Security

- `/egress/fetch` validates DNS results before connecting and uses only the
  validated addresses. Private, loopback and link-local destinations are
  rejected, including IPv4-mapped and NAT64 IPv6 forms. Egress policy uses
  the canonical destination host, and cloud metadata request headers are
  no longer forwarded (#640).
- `ws` upgraded to 8.23.0 in the mesh and OpenClaw runtime lockfiles
  (GHSA-37g9-w4hg-h9qr); CLI `cross-spawn` upgraded to 7.1.2
  (GHSA-ghv9-86vm-4v8m) (#641, #646).
- Rust lockfile updates include `url` 2.5.9, `form_urlencoded` 1.2.3,
  `curve25519-dalek` 5.1.0 and `pin-project-lite` 0.2.19. Time-limited
  exceptions for kube-client's unused OpenSSL connector and the nightly-only
  `curve25519-dalek` 4.1.3 AVX-512 backend remain tracked in #644 and #645,
  expiring 2027-03-03. Dependency bans prevent introducing `openssl` or
  `hyper-openssl` (#646).
- `serde_json` upgraded to 1.0.157 for RUSTSEC-2026-0649, RUSTSEC-2026-0650
  and RUSTSEC-2026-0659 through a minimal AGT Rust maintenance pin; the
  yanked `ecdsa` 0.17.0 is replaced by 0.17.1. No new advisory exceptions
  are added (#655).

### Changed

- `/egress/fetch` rejects hostnames resolving to private addresses even when
  allowlisted, in both Learn and Strict modes; in-cluster services are not
  reachable through this path. Invalid or non-HTTP(S) URLs return `400`.
  When an outbound HTTP proxy is configured, the proxy resolves hostnames;
  literal-address and local-name checks still apply. The shared router
  client for Foundry and IMDS is unchanged (#640).

### Dependency and CI maintenance

- Refreshed Headlamp build dependencies, including `cross-spawn`,
  `minimatch`, `ws`, `terser`, `pbkdf2` and `tar`, and normalized lockfile
  download URLs to the public npm registry (#648).
- Headlamp's npm audit gate rejects unlisted high/critical advisories,
  expired exceptions and audit errors. Remaining `tar` 7.x advisories on
  unused install/update paths are tracked in #647 with exact package/GHSA
  exceptions expiring 2027-03-03; they are not represented as fixed (#648).

## [0.1.27] — 2026-11-20

### Security

- Inference-router endpoints that change or reveal a sandbox's own security
  controls (`/egress/learn`, `/egress/learned*`, `/egress/allowlist`,
  `/agt/audit*`, `/agt/rate-limit`, `/agt/reputation`) now accept only
  operator callers. Same-pod callers must run as root or as the router's own
  UID; callers outside the pod keep the existing `ROUTER_ADMIN_ALLOW_IPS` and
  admin-token checks. Agent-facing endpoints and supported operator workflows
  (`kubectl exec … kars-inference-router probe`, `kubectl port-forward`,
  Docker-mode `docker exec`) are unchanged (#633).
- Signed OCI policy verification upgraded to Sigstore 0.15. Legacy Rekor
  evidence is bound to the exact signed layer, the Sigstore-validated signer
  and the manifest digest pinned in the policy reference; Rekor certificate
  chains bind only the leaf certificate. The locked dependency graph no longer
  contains `crypto-bigint` 0.5.x (RUSTSEC-2026-0387) (#620).
- OAuth issuer verification keeps existing RSA, ECDSA and Ed25519 key
  compatibility. Weak or small-order Ed25519 issuer keys are now rejected;
  issuers using such keys must rotate them (#620).

### Changed

- Blocklist: the retired URLhaus hostfile (410 Gone since 2026-10-21) is no
  longer fetched; OISD remains the only built-in feed. Operators can opt in to
  up to eight extra HTTPS `hosts:`/`domains:` feeds with
  `BLOCKLIST_EXTRA_FEEDS` (set through Helm `controller.extraEnv`; empty by
  default). Thanks @slavaolesik (#585).

### Added

- Multi-cloud LLM providers (Anthropic, Ollama) and a pluggable guardrail
  pipeline (OpenAI Moderation) for `InferencePolicy`. Both fields are optional
  and existing policies keep their Azure upstream; details below (#488).

### Dependency and CI maintenance

- Consolidated Dependabot updates across Rust, CLI, runtimes, Headlamp and
  GitHub Actions, including `rustix` 1.1.6 (RUSTSEC-2026-0486) and an AES-GCM
  0.11 adaptation pinned by an HKDF/AES-GCM v1 wire-format compatibility
  vector (#512, #592, #605, #616).
- GitHub Actions pinned to full-length commit SHAs with a Dependabot cooldown
  (#513, #514); Headlamp Webpack dev-middleware compatibility verified in CI
  (#619).
- `quinn-udp` 0.5.16 (RUSTSEC-2026-0538) and a scoped, expiring exception for
  the unmaintained-`chrono` advisory RUSTSEC-2026-0543, tracked in #634
  (#635).

### Multi-cloud LLM providers + pluggable guardrails (slice 1: Anthropic, Ollama, OpenAI Moderation)

First slice of the "multi-cloud LLM providers + native guardrails"
roadmap theme. Credentials stay router-side (secret mount / env on the
sidecar) — the agent process keeps talking to the localhost proxy and
never sees a provider key.

**`InferencePolicy` CRD (controller)**

- `spec.provider` — new optional typed enum (`InferenceProvider`:
  `azure-openai` | `anthropic` | `ollama` | `bedrock`), serialized with
  the same kebab-case tags `ModelRef.provider` strings have always
  documented, so existing YAML values stay valid. `bedrock` is
  schema-accepted for forward-compat; the router answers 501 until the
  Bedrock client lands (declared intent is never silently rerouted).
- `spec.guardrails[]` — new optional ordered guardrail pipeline
  (`{provider: openai-moderation, applyTo: input|output|both}`, 1–8
  stages via CEL). Both new fields are mutually exclusive with
  `spec.bundleRef` (CEL + reconciler defense-in-depth) and flow through
  `compile_to_profile` into the compiled `inference-policy.json`
  (`"provider"` / `"guardrails"` keys, null when absent).
- Helm CRD template regenerated (`crd-inferencepolicy.yaml`).
- Reconciler forwards router-only provider config to every sidecar when
  present on the controller env: `ANTHROPIC_API_KEY`,
  `ANTHROPIC_ENDPOINT`, `OLLAMA_ENDPOINT`, `OPENAI_MODERATION_API_KEY`
  (falls back to `OPENAI_API_KEY`), `OPENAI_MODERATION_ENDPOINT`.
  Endpoints (not secrets) join `CONFIG_HASH_INPUTS`.

**Inference router — multi-provider upstreams**

- New `provider` module: tag parsing + fail-closed resolution.
  `spec.provider` is the sole routing selector; the pre-existing
  `modelPreference.primary.provider` tag stays informational (it drove
  no routing before this slice), so an unchanged CR that only set a
  model preference keeps its Azure upstream. Unknown tags warn and fall
  back to Azure; missing endpoint/credential → 503; unimplemented
  `bedrock` → 501. Never a silent Azure fallback for a selected
  non-Azure provider.
- `UpstreamConfig` carries `provider` + router-held `api_key`;
  `proxy.rs` gains per-provider URL shapes (Anthropic: path verbatim;
  Ollama: OpenAI-compat under `/v1/`) and auth schemes (Anthropic:
  `x-api-key` + default `anthropic-version`; Ollama: no credential).
  Agent-supplied `x-api-key` headers are stripped as before.
- `provider: anthropic` serves the Anthropic Messages surface natively
  (`/anthropic/v1/messages`, `/v1/messages`): streaming, tool use and
  multi-modal content pass through. OpenAI-shaped `/v1/chat/completions`
  under an Anthropic policy returns an explicit 501 pointing at the
  Messages surface (mirrors the GitHub-Models 501 precedent).
- `provider: ollama` serves `/v1/chat/completions` (buffered + SSE)
  against `OLLAMA_ENDPOINT` with token metering and budget tracking.
- Routing + guardrails are wired on `/v1/chat/completions` and the
  Anthropic Messages routes only. Every other inference-bearing route
  (`/v1/completions`, `/v1/responses`, `/v1/embeddings`, image
  generation, and the Foundry proxy families that serve model output —
  `/agents*`, `/openai/responses*`, `/openai/conversations*`) doesn't
  implement either and **fails closed** (501 on a non-Azure provider,
  403 when guardrails are declared) rather than silently bypass the
  policy; a plain Azure policy uses them unchanged. The Foundry proxy
  guard is default-deny: only an explicit exempt set of canonical
  management/storage APIs (memory stores, files, vector stores, …)
  bypasses it, and paths are canonicalized before routing — benign
  empty segments (`//`, trailing `/`) are collapsed, while dot,
  percent-encoded-dot, and encoded-slash/backslash segments are
  rejected (400) so a request cannot normalize into a different
  upstream route than the one classified.

**Inference router — pluggable guardrail pipeline**

- New `guardrails` module: `Guardrail` trait + OpenAI Moderation
  backend (`POST {endpoint}/v1/moderations`, model
  `omni-moderation-latest`, override via `OPENAI_MODERATION_MODEL`).
- Enforcement on the governed routes: request pre-flight (input
  stages), buffered responses (including all Responses-API recovery
  paths), and SSE streams via **hold-and-release** windows
  (`GUARDRAIL_STREAM_SCAN_CHARS`, default 1000, clamped to the 16k scan
  cap) — no assistant message text is delivered before a scan covers
  it, including across partial-line chunk boundaries; flagged streams
  are cut with a structured SSE error frame + `data: [DONE]`. Text over
  16k chars is scanned in successive windows, not truncated, so nothing
  can be hidden past the cap. Tool-call arguments and provider
  extended-"thinking" deltas are not yet scanned (roadmap).
- Fail-closed contract: declared-but-unbuildable stages reject the
  request (503 `guardrail_misconfigured`); backend outages block (502
  `guardrail_unavailable`); unparseable bodies are scanned as raw text
  rather than skipped. New `kars_guardrail_scans_total` metric
  (provider / direction / outcome) and `x-kars-decision*` headers on
  every block.

Tests: compile/round-trip + enum wire-tag pins (controller), provider
resolution truth table, loader parsing, hold-and-release SSE guard
(clean / violation / split-event / scan-error), and wiremock
integration tests against fake Anthropic / Ollama / moderation
upstreams (`inference-router/tests/multi_provider_guardrails.rs`).

## [0.1.26] — 2026-08-25

### Security and dependency maintenance

- Restored the current CI/security baseline after advisory and toolchain drift:
  patched Rust and npm dependencies, retained fail-hard audit gates, and
  preserved customer-facing CLI, CRD, router API, and mesh contracts.
- Fixed predictable shared-temporary-file races before generated manifests are
  consumed by `kubectl` or `az`.
- Upgraded and corrected Sigstore verification, explicitly selected JWT crypto
  providers under workspace feature unification, and refreshed verified
  build/release action pins.
- Cleared the actionable Dependabot and serious CodeQL backlog; remaining
  findings were either fixed or dispositioned with documented rationale.

### Fixed

- `kars add <name> --runtime langgraph` now accepts the canonical spelling.
  The historical `lang-graph` spelling remains supported as a compatibility
  alias for existing scripts.

### Fixed — `--runtime langgraph` accepted (canonical spelling)

`kars add <name> --runtime langgraph` previously failed with
`Unknown --runtime value: langgraph` because the CLI flag parser only
accepted the hyphenated `lang-graph`, even though the `--runtime` help
text, the docs (`cli-reference.md`, `runtimes.md`, `README.md`), the
controller (`plan_langgraph`), the runtime images
(`kars-runtime-langgraph`) and the Helm values all use the unhyphenated
`langgraph`. `langgraph` is now the canonical CLI flag; `lang-graph`
continues to work as a back-compat alias (accepted by `flagToKind`,
but not surfaced in pickers or the "Valid values" error text). Fixes
the `--runtime langgraph` example shown in the getting-started guide and
launch materials. (`cli/src/runtime.ts`, `cli/src/commands/operator/dialogs/spawn.ts`)

### Upstream alignment — AGT mesh-identity hardening merged

[microsoft/agent-governance-toolkit#2719](https://github.com/microsoft/agent-governance-toolkit/pull/2719)
merged into AGT main on 2026-05-31 (+2289 / −560 across 14 files,
upstream commit `a8a96bf4`). This was the Phase 6 Entra-signed mesh-trust
work kars upstreamed:

- **mesh-relay**: opt-in Entra-signed JWT verification on the connect
  frame. `entra_verifier.py` (330 LOC) — JWKS fetcher + RS256/RS384/RS512
  verifier + `aud`/`tid`/`exp`/`iat` claim enforcement. Opt-in via
  `AGENTMESH_ENTRA_AUDIENCE` + `AGENTMESH_ENTRA_TENANT_ID`; rejects
  empty/missing tokens with WebSocket code 4003 (no silent fallback).
- **mesh-registry**: per-agent session counters
  (`total_sessions` / `successful_sessions` / `failed_sessions` /
  `timeout_sessions`) + derived `completion_rate` reputation field.
  Bumped by both `/v1/registry/reputation/session` and the simple
  heartbeat path.
- **mesh-registry**: `POST /v1/registry/verify` endpoint surfacing
  the per-agent verification status for cross-cluster trust decisions.
- Plus 49 new tests across `tests/test_entra_verifier.py`,
  `tests/test_relay.py`, `tests/test_registry.py`; CHANGELOG +
  agent-mesh/README + security-audit doc additions.

**kars impact**: from this point on, the kars Phase 6 verified-tier
mesh stack consumes vanilla upstream AGT — no vendored fork required.

### Slice 5e.4 — `EgressApproval` E2E coverage + docs

Closes the Slice 5e arc with operator-facing documentation and Kind-based
E2E coverage. No controller, router, CLI, or Headlamp code touched.

**E2E (`tests/e2e/run.sh`, +180 LOC, 2 new test functions)**

- `test_crd_egress_approval` applies a valid `EgressApproval` scoped to
  the existing `e2e-test` sandbox, polls `status.observedGeneration` to
  confirm the reconciler ran, asserts `status.hostCount == 2`, accepts
  the §3 honest-state triple `(phase, Ready, reason)` ∈
  `{(Pending,False,BlockedOnSandbox), (Pending,False,AwaitingRouterEcho), (Active,True,RouterConfirmed)}`,
  confirms the finalizer is set, and exercises delete-with-finalizer.
  Pattern mirrors `test_crd_kars_memory` (§3 honest-state acceptance
  set) since the sibling sandbox doesn't reliably reach `Ready` in Kind.
- `test_crd_egress_approval_cel_rejects` confirms the four most
  operator-facing CEL gates reject malformed CRs at the apiserver:
  empty `hosts`, `ttl: PT0S`, reason with control byte, malformed `ttl`
  string. Each test attempts `kubectl apply` and fails if it succeeds.
- Both wired into `main()` after `test_crd_admission_rejects_invalid`,
  before `test_cleanup_sandbox`.

**Docs**

- `docs/egress-proxy.md` — new section **Ephemeral approvals —
  `EgressApproval` CR**: shape, lifecycle diagram (Pending→Active→Expired),
  CLI invocations, status-condition table, TTL ceiling, audit signal,
  and a "Why a separate CRD?" comparison table.
- `docs/api/crd-reference.md` — new `EgressApproval` section + at-a-glance
  row; spec validation table; status field reference; cross-link to
  `docs/egress-proxy.md`.

**Verify**

- `bash -n tests/e2e/run.sh` clean.
- `shellcheck -S warning tests/e2e/run.sh` clean on new code.
- No code changes outside docs + e2e harness.

### Slice 5e.3 — `kars egress allow-extra/approvals/revoke` CLI + Headlamp panel

Operator surface for the producer-consumer loop landed in Slice 5e.2. Three
new CLI subcommands under `kars egress` and a sandbox-detail card in
the Headlamp plugin. No new controller or router code — pure operator UX.

**CLI (`cli/src/commands/egress/approval.ts`, ~430 LOC + 52 vitest cases)**

- `kars egress allow-extra <sandbox> --host h1 [--host h2 ...] --reason "<text>" [--ttl PT4H] [--ticket INC-123] [--name explicit-name] [--dry-run]`
  Builds an `EgressApproval` CR scoped to the named sandbox, applies via
  `kubectl apply -f -` with namespace defaulted from kube-context. Reuses
  `buildCR/stripUndefined` from `crd-helpers.ts` plus parsers mirroring the
  controller-side `parse_iso8601_duration_secs` and `validate_reason`. Host
  syntax: `host[:port]` parsed by `parseHostEndpoint`. `--from-file <path>`
  bypasses flag construction for advanced callers.
- `kars egress approvals <sandbox> [--namespace ns] [--json]` lists
  current `EgressApproval` CRs filtered by `spec.sandbox=<sandbox>`,
  rendered through `formatTable` with columns `NAME PHASE HOSTS TTL EXPIRES REASON`.
- `kars egress revoke <name> [--namespace ns] [--yes]` deletes a single
  approval with a confirm prompt by default; reconciler will tear down the
  CM key + finalizer.
- `__test` export surfaces `parseHostEndpoint`, `parseIsoDurationSecs`,
  `validateReasonText`, `buildEgressApprovalSpecFromFlags`,
  `deriveApprovalName`, `summarizeApprovalRow`, and the three `*Command()`
  commander factories for vitest.

**Headlamp plugin (`tools/headlamp-plugin/src/index.tsx`)**

- `EgressApproval` registered in `KARS_CRDS` — auto-wires list view,
  sidebar entry, and CR detail page (Spec / Status / Conditions tables).
- New `SandboxEgressApprovalsCard` rendered inside `SandboxExtras` on every
  KarsSandbox detail page: lists approvals whose `spec.sandbox` matches the
  current sandbox in the same namespace; columns `NAME PHASE HOSTS TTL EXPIRES REASON MERGED-DIGEST`.
  Cross-resource read pattern mirrors the existing "Related Resources" card
  for ToolPolicy/InferencePolicy/KarsMemory links.

**Tests / verify gates**

- CLI: 52 new vitest cases (parsers, builder, summarizer, command-surface
  presence). `npm run typecheck` + `npm run lint` (oxlint) + `npm test` clean.
- Headlamp: vite build clean (21.54 kB → 6.68 kB gzip).
- No controller / router code touched — the wire contract from 5e.2 is
  unchanged.

### Slice 5e.2 — `EgressApproval` reconciler + router consumer wired end-to-end

Closes the consumer half of Slice 5e: `EgressApproval` CRs now drive a real
data-plane change. The reconciler computes a merged-allowlist digest, writes
per-approval files into a sibling ConfigMap mounted into the sandbox router,
and only promotes `phase=Pending→Active` once the router echoes the digest
on `/internal/policy-status` under `PolicyKind::EgressApproval`. On TTL
expiry the reconciler drops the file, removes the finalizer, and stamps
`phase=Expired` (terminal). This is the first full producer↔consumer loop
for the grant lane of `principles.md §2.4` / `signing-model.md §6` —
principles.md §3 (`Ready ⇔ router echo`) and §5 (no scaffolding) are both
satisfied.

**Producer side (controller)**

- `controller/src/egress_approval_compile.rs` (new, ~360 LOC including
  tests): `approvals_configmap_name(sandbox) → karssandbox-{sandbox}-egress-approvals`,
  `approval_file_key(name) → approval-{name}.json`, `compile_approval_file`
  (canonical JSON: name, sandbox, hosts (sorted, deduped), reason, ticket,
  effectiveAt, expiresAt), and `merged_allowlist_digest` — the
  length-prefixed sha256 over the UNION of baseline allowlist + approval
  hosts. Cross-binary parity with the router-side digest in
  `egress_allowlist_loader::compile_merged_endpoints_body`.
- `controller/src/egress_approval_reconciler.rs` (new, ~870 LOC, 28 unit
  tests): the full state machine.
  - **Validate**: `parse_iso8601_duration_secs` (hand-rolled grammar; accepts
    `PT15M`, `PT4H`, `P1D`, `PT1H30M`, `PT30S`; rejects `P1W/Y`, `P1H` with
    `H` before `T`, `PT1D` with `D` after `T`, `PT0M`); `validate_reason`
    rejects empty / >512 bytes / ASCII control bytes (except \t\n\r).
    TTL is clamped to `min(env_ceiling, 604800s)` (1 week hard ceiling).
  - **Sibling sandbox**: requires `phase=Ready` else stamps
    `Pending(BlockedOnSandbox)` and requeues at 5s.
  - **Idempotency**: `effective_at` is stamped only on first transition;
    re-reconciles preserve the prior value. `expires_at = effective_at + ttl`.
  - **Expiry**: at `now ≥ expires_at` the reconciler drops the per-approval
    CM key (SSA empty `data: {}` from the per-approval field manager +
    JSON-merge `null` defense-in-depth), stamps `phase=Expired`, and
    removes the finalizer.
  - **CM write**: SSA-apply under per-approval field manager
    `kars-controller/egressapproval/{approval_name}` so siblings on
    the same ConfigMap don't trample each other.
  - **Router poll**: `poll_referencing_sandboxes` against the merged
    digest under `PolicyKind::EgressApproval`. `Confirmed → Active`;
    `Awaiting → Pending(AwaitingRouterEcho)` + 5s requeue.
  - **Finalizer**: `kars.azure.com/egress-approval-cleanup`.
  - **Env knob**: `EGRESS_APPROVAL_MAX_TTL_SECONDS` (default 86400 / 1d via
    Helm; capped at one week absolute).
- `controller/src/main.rs` spawns the reconciler in its own `select!` arm
  next to the existing CRDs.
- `controller/src/reconciler/mod.rs` injects an optional ConfigMap mount
  for the per-sandbox approvals CM into the `inference-router` container
  at `/etc/kars/egress-approvals`, with `EGRESS_APPROVAL_DIR` env
  pushed alongside.
- `controller/src/reconciler/governance_mounts.rs` adds the
  `EGRESS_APPROVAL_DIR` path constant.
- `controller/src/status/phase.rs` adds `PHASE_ACTIVE` + `PHASE_EXPIRED`
  with phase-taxonomy-guard coverage.
- `controller/src/field_managers.rs` adds the `EGRESS_APPROVAL` field
  manager (the per-approval scoping is layered on top by the reconciler).

**Consumer side (inference-router)**

- `inference-router/src/policy_status.rs` adds the `PolicyKind::EgressApproval`
  variant (wire string `"EgressApproval"`).
- `inference-router/src/egress_allowlist_loader.rs` gains the
  `_with_approvals` variants — `load_and_install_with_approvals` and
  `spawn_egress_allowlist_watcher_with_approvals` — which scan an
  optional approvals directory, UNION every `approval-*.json` host
  with the baseline allowlist, register the digest under
  `PolicyKind::EgressApproval`, and rebuild the L7 blocklist
  accordingly. The watcher reacts to mtime changes in either directory.
- `inference-router/src/main.rs` boot now wires the approvals dir via
  `EGRESS_APPROVAL_DIR` env (default `/etc/kars/egress-approvals`).

**Helm / RBAC**

- `deploy/helm/kars/values.yaml`: new `egressApproval.maxTtlSeconds: 86400`.
- `deploy/helm/kars/templates/controller-deployment.yaml`: pushes
  `EGRESS_APPROVAL_MAX_TTL_SECONDS` env onto the controller pod.

**Test coverage**

Controller: +28 reconciler tests (ISO 8601 parser corners, reason validation,
TTL ceiling env parsing, status-patch shape for all 5 transitions including
prior-`effective_at` preservation, field-manager scoping, finalizer DNS
format, cross-binary digest parity with the compile module, policy-kind
wire-string parity with the router). +1 phase taxonomy guard run.
Router: +0 net new (the `_with_approvals` extension landed in Slice 5e.0;
21 tests there cover the merge + watcher paths).
Helm drift: green (egressapproval CRD unchanged from 5e.1).



Opens the **grant lane** of `principles.md §2.4` /
`signing-model.md §6`: a namespaced, short-TTL, attributable widening
of a sandbox's baseline egress allowlist. The CRD shape, admission
CEL, Helm manifest, and `kars:egress-approver` ClusterRole all
land here; the reconciler + router merge + CLI ship in Slices 5e.2 →
5e.4.

The slice is intentionally **additive-only** — no consumer paths run
yet. The CRD installs cleanly, admission rejects malformed approvals,
and operators can experiment by `kubectl apply`-ing fixtures without
any side effect on running sandboxes.

**Producer side (controller)**

- `controller/src/egress_approval.rs` (new, ~370 LOC including tests)
  defines `EgressApprovalSpec { sandbox, hosts, reason, ticket, ttl }`
  and `EgressApprovalStatus { phase, observedGeneration, effectiveAt,
  expiresAt, mergedDigest, hostCount, usageCount, conditions }` plus
  a `condition_reasons` module pinning the seven stable reason strings
  (`BlockedOnSandbox`, `RouterConfirmed`, `AwaitingRouterEcho`,
  `TtlExceedsCeiling`, `TtlInvalid`, `ReasonInvalid`, `Expired`).
  Group `kars.azure.com`, version `v1alpha1`, shortname `eappr`,
  five printer columns (Sandbox / Phase / Expires / Hosts / Age).
  `hosts` reuses the existing `crd::EndpointConfig` — no parallel
  endpoint type.
- `controller/src/crd_validations.rs` gains `egress_approval_validations()`
  (9 CEL rules: sandbox length cap, host-count 1–16, per-host port
  range, reason length cap + ASCII control-byte guard, ticket length
  cap, ISO 8601 positive-duration regex + non-zero guard) and
  `egress_approval_crd()` injecting them.
- `controller/src/main.rs` declares `mod egress_approval` behind an
  `#[allow(dead_code)]` (the explicit marker for the unread-today
  reconciler surface, matching the Slice 1c.6 pattern).
- `controller/src/helm_drift.rs` extends the drift-detection suite
  with the new `crd-egressapproval.yaml` manifest and a one-shot
  dumper.

**Forward-compatible to Slice 5e+ (deferred, demand-gated)**: the
cryptographic-attestation field (`spec.attestation: Option<Attestation>`)
adds without a schema break. The 1c.6 `SignerPolicy.spec.ed25519Keys[]`
registry is the future verification anchor.

**Helm**

- `deploy/helm/kars/templates/crd-egressapproval.yaml` (new) —
  the helm-installed CRD manifest. Schema generated via the standard
  `DUMP_EGRESSAPPROVAL_CRD_YAML=1 cargo test` workflow + helm labels
  applied. Helm-drift test passes byte-for-byte.
- `deploy/helm/kars/templates/rbac.yaml` —
  - extends the existing `kars-controller` ClusterRole with
    `egressapprovals` / `egressapprovals/status` /
    `egressapprovals/finalizers` (the reconciler in 5e.2 needs all
    three);
  - adds a new `kars:egress-approver` ClusterRole carrying
    `get/list` on `karssandboxes` (so an approver can verify the
    target before granting) and `get/list/watch/create/delete` on
    `egressapprovals` (`update` intentionally excluded — approvals
    are immutable; revocation is `delete`). Aggregation labels
    (`aggregate-to-admin`, `aggregate-to-edit`) wire it into the
    standard k8s composite roles cleanly. Not bound by default —
    operators bind explicitly per cluster convention.

**Tests**

- 11 new tests in `egress_approval` module: spec round-trip with/
  without optional fields, camelCase wire-shape pin, status round-trip,
  status defaults, `merged_host_count` correctness,
  condition_reasons string-stability pin, CRD shape + printcolumn
  shape pins.
- 5 new tests in `crd_validations` covering the CEL rule list:
  non-empty, message + rule populated on every rule, schema-injection
  count matches, core-invariant coverage (sandbox / hosts cap / port
  / reason / control-byte guard / ticket / TTL ISO-8601 regex),
  serde round-trip.
- helm-drift suite reports 16 passing tests (was 14): the new dumper
  + the new drift assertion.
- Total controller suite **697 → 713** (+16 new). `cargo clippy
  --all-targets -- -D warnings` clean across the workspace,
  `cargo fmt --check` clean.

**Out of scope (deferred to subsequent 5e sub-slices)**

- Reconciler (Pending → Active → Expired state machine, finalizer,
  expiry tick, sibling-sandbox-Ready gate, TTL ceiling enforcement
  beyond CEL) — Slice 5e.2.
- Router-side merge logic + per-approval usage counter +
  `/internal/policy-status` echo extension — Slice 5e.3.
- CLI surface (`kars egress approve / revoke / approvals`) —
  Slice 5e.4.
- Cryptographic attestation (ed25519 signature over canonical
  approval bytes, verified against `SignerPolicy.spec.ed25519Keys[]`)
  — Slice 5e+ (demand-gated; the registration half landed in 1c.6).
- Headlamp panel — Slice 5e.6 (deferable, mirrors the 1c.6 chip
  deferral pattern).

### Slice 1c.6 — `SignerPolicy.spec.ed25519Keys[]` + unified `kars policy sign --kind X`

Wraps the Slice 1c-real signing-generalization arc with two
forward-compat surfaces: the controller-side registration point for
ephemeral-grant signing keys (Slice 5e+ verifier consumer) and a
single CLI dispatch covering all five signed policy artifact kinds.

**Producer side (controller)**

- `controller/src/signer_policy.rs` gains an optional
  `ed25519Keys: [{id, publicKeyBase64, allowedSubjects[]}]` JSON
  array in the SignerPolicy ConfigMap, parsed via
  `parse_ed25519_keys` with strict validation: DNS-label IDs
  (≤ 63 chars, `[a-z0-9-]`, no leading/trailing dash, deduped),
  base64 keys decoding to **either** 32-byte raw Ed25519 **or**
  44-byte SPKI/DER form (cosign-compat), non-empty allowedSubjects
  list (empty strings within rejected), `deny_unknown_fields`. The
  parsed keys surface on `SignerPolicy::ed25519_keys()` and ride
  through `policy_fetcher::SignerPolicyConfig` via the existing
  `From<SignerPolicy>` impl. No verifier wired today —
  `#[allow(dead_code)]` flags mark them as the Slice 5e+ grant-lane
  consumer surface, and `apply_configmap` emits a `tracing::info!`
  with the registered key count so operators get immediate feedback
  that their config landed. **20 new unit tests** cover absent,
  empty-array, raw-pubkey, DER-pubkey, multi-key, malformed JSON,
  non-array, DNS-label edge cases, base64 errors, allowed-subjects
  hygiene, deduplication, and the round-trip through `SharedSignerPolicy`
  + `SignerPolicyConfig`. Controller test count: 677 → **697**.

**CLI side**

- New `cli/src/commands/policy/sign.ts` registers
  `kars policy sign --kind {egress-allowlist | agt-profile |
   inference-policy | memory-binding | mcp-server-bundle}
   --file <path> --registry <host> --repository <repo>` (plus
  optional `--tag`, `--sign-mode`, `--sign-key`, `--json`,
  `--print-bundle-ref`). Per-kind dispatch table maps `--kind` to
  the exact media type the controller's `policy_canonical::*::parse`
  expects, byte-for-byte mirroring the `MEDIA_TYPE` consts. The
  command does only cheap pre-flight (file exists, non-empty,
  valid UTF-8) and pushes the operator's pre-canonicalised bytes
  as-is via `oras push` + `cosign sign` — canonical-form validation
  remains the controller's authoritative responsibility, exposed
  via crisp `Degraded / SpecInvalid` conditions on the consuming
  CRD. `kars egress … --sign` stays unchanged for back-compat
  (it owns the egress-specific canonical-bytes builder). 13 new
  CLI unit tests cover the per-kind media-type table, unknown-kind
  rejection, the file pre-flight branches (missing / empty /
  non-UTF-8 / unknown kind), the digest-format check, the default
  tag, and the `renderBundleRefSnippet` YAML output.

**Why this closes the 1c-real arc**

Slice 1c.1–1c.5 wired every policy kind to
`fetch_and_verify_generic` on the controller side, satisfying
`principles.md §2` architecturally. The CLI surface remained
egress-only — operators authoring the other four kinds had to
drop down to raw `oras push` + `cosign sign`. Slice 1c.6 collapses
that authoring asymmetry into one command without touching the
data plane. The ed25519Keys field is the smallest possible
forward-compat surface the controller needs to absorb Slice 5e's
EgressApproval verifier without a second SignerPolicy migration:
the wire shape, parser, validation rules, accessor, and audit
event all land here so 5e's PR is pure consumer wiring.

**Files changed**

- `controller/src/signer_policy.rs` — wire docs, `Ed25519Key`
  struct, 5 new error variants, `parse_ed25519_keys` helper,
  `ed25519_keys()` accessor, 20 unit tests
- `controller/src/policy_fetcher.rs` — `ed25519_keys` on
  `SignerPolicyConfig` with `#[allow(dead_code)]` + Slice 5e+
  comment, `From<SignerPolicy>` impl pass-through, one test
  struct init updated
- `cli/src/commands/policy.ts` — wires
  `registerPolicySignSubcommand`
- `cli/src/commands/policy/sign.ts` — new (~280 LOC)
- `cli/src/commands/policy/sign.test.ts` — new (13 tests)

### Slice 1c.5 — `McpServer.spec.bundleRef` (signed OCI artifact)

Fifth and final per-kind step in the Slice 1c-real
signing-generalization arc. `McpServer` now joins `EgressAllowlist`
(1c.1), `ToolPolicy` (1c.2), `InferencePolicy` (1c.3), and
`KarsMemory` (1c.4) on the unified
`policy_fetcher::fetch_and_verify_generic` pipeline.

**Producer side (controller)**

- New `controller/src/policy_canonical/mcp_server.rs` —
  `McpServerKind: PolicyKind` impl. Bundle carries the server
  identity + tool surface: `url`, `oauth` (issuer / audience /
  resource / pkce), `productionMode`, `scopes`, `allowedTools`,
  `displayName`. The `allowedSandboxes` selector stays on the CR
  — the parser explicitly rejects it inside a bundle so one signed
  artifact can be referenced by multiple `McpServer` CRs with
  different sandbox selectors (the multi-tenant fan-out pattern
  established in 1c.4). Structural validation: type-checked
  scalars, non-empty string arrays, RFC 7636 PKCE constraint
  surfaced via the canonical-form parser too. Media type
  `application/vnd.kars.mcp-server-bundle.v1+json`. Per-kind
  cache slot via `OnceLock<CachedValue::McpServer(...)>` on the
  shared `policy_canonical` cache. 22 unit tests covering every
  rejection path.
- `McpServerSpec.bundleRef: Option<OciArtifactRef>` added; the
  inline content fields (`url`, `oauth`, `productionMode`,
  `scopes`, `allowedTools`, `displayName`) are now `Option`-typed
  and required only on the inline path.
- `McpServerStatus.bundleRefDigest: Option<String>` surfaces the
  verified OCI manifest digest after a successful
  `fetch_and_verify_generic::<McpServerKind>` call.
- `mcp_server_reconciler::resolve_mcp_source` — 4-way match
  (no inline / inline only / bundle only / both) mirroring
  `inference_policy_reconciler::resolve_inference_source` and
  `kars_memory_reconciler::resolve_memory_source`. On the bundle
  path, merges the verified content onto the CR's
  `allowedSandboxes` selector to produce the effective spec
  consumed by the rest of the reconcile loop (JWKS write,
  productionMode guard, signing secret, ConfigMap mirror).
  `FetchError` variants map through the shared
  `policy_fetcher::reason_for_error` vocabulary. On any degraded
  branch (mutex / fetch / verify) the per-server JWKS ConfigMap
  write is skipped so the router's last-good server registry
  remains in force until the operator fixes the spec.

**Admission**

- CEL rules on `McpServerSpec` rewritten:
  - The pre-existing `productionMode → oauth.issuer` rule and the
    `productionMode → url https://` rule are now wrapped in
    `has(self.bundleRef) || !has(self.productionMode) || …` so
    the inline-path validations only fire when the bundle path is
    unused (and `productionMode` is set + true).
  - New mutex rule:
    `!has(self.bundleRef) || (!has(self.url) && !has(self.oauth) && !has(self.productionMode) && !has(self.scopes) && !has(self.allowedTools) && !has(self.displayName))`
    — rejects mixed shapes at apply-time.

**Schema**

- Regenerated `deploy/helm/kars/templates/crd-mcpserver.yaml`
  via `DUMP_MCP_CRD_YAML=1 cargo test …
  helm_drift::tests::dump_mcp_crd_yaml`. Adds the `spec.bundleRef`
  block, makes the content fields optional in the schema, and adds
  the new CEL mutex rule + `status.bundleRefDigest`. CNCF C10
  labels preserved.

**Out of scope (deferred)**

- CLI dispatch `kars policy sign --kind mcp-server-bundle`
  — lands with the unified CLI in Slice 1c.6.
- `SignerPolicy.ed25519Keys[]` forward-compat for the grant lane
  — Slice 1c.6.
- `EgressApproval` CRD — Slice 5e-thin (independent code path).

Test deltas: controller 654 → 677 (+22 mcp_server parser tests +
+1 mcp_server_validations injection). clippy `-D warnings` clean,
fmt clean, helm_drift clean, workspace tests clean. Router
untouched — wire contract unchanged (per-server JWKS bytes are
identical whether the spec is inline or merged from a verified
bundle).

### Slice 1c.4 — `KarsMemory.spec.bundleRef` (signed OCI artifact)

Fourth step in the Slice 1c-real signing-generalization arc.
`KarsMemory` now joins `EgressAllowlist` (1c.1), `ToolPolicy` (1c.2),
and `InferencePolicy` (1c.3) on the unified
`policy_fetcher::fetch_and_verify_generic` pipeline.

**Producer side (controller)**

- New `controller/src/policy_canonical/memory.rs` —
  `MemoryKind: PolicyKind` impl. Bundle carries `storeName`, `scope`,
  `retentionDays`, `deleteOnSandboxDelete`, `displayName`. The
  `sandboxRef` selector stays in the CR — the parser explicitly
  rejects it inside a bundle so one signed artifact can be referenced
  by multiple `KarsMemory` CRs targeting different sandboxes.
  Structural validation: DNS-label `storeName` (1-63), non-empty
  `scope`, `retentionDays > 0`, type-checked `deleteOnSandboxDelete`
  / `displayName`. Media type
  `application/vnd.kars.memory-binding.v1+json`. Per-kind cache
  slot via `OnceLock<CachedValue::Memory(...)>` on the shared
  `policy_canonical` cache. 18 unit tests covering every rejection
  path.
- `KarsMemorySpec.bundleRef: Option<OciArtifactRef>` added; the
  inline content fields (`storeName`, `scope`, `retentionDays`,
  `deleteOnSandboxDelete`, `displayName`) are now `Option`-typed and
  required only on the inline path.
- `KarsMemoryStatus.bundleRefDigest: Option<String>` surfaces the
  verified OCI manifest digest after a successful
  `fetch_and_verify_generic::<MemoryKind>` call.
- `kars_memory_reconciler::resolve_memory_source` — 4-way match
  (no inline / inline only / bundle only / both) mirroring
  `inference_policy_reconciler::resolve_inference_source`. On the
  bundle path, merges the verified content onto the CR's
  `sandboxRef` selector to produce the effective spec for
  `compile_to_binding`. `FetchError` variants map through the shared
  `policy_fetcher::reason_for_error` vocabulary. On any degraded
  branch (mutex / fetch / verify) the binding ConfigMap write is
  skipped so the router's last-good binding remains in force until
  the operator fixes the spec.
- `kars_memory_compile::compile_to_binding` now tolerates the new
  Optional spec fields, applying the same defaults the inline path
  always implied (`deleteOnSandboxDelete` defaults to `true`, others
  to empty / `None`).

**Admission**

- CEL rule on `KarsMemorySpec`:
  `!has(self.bundleRef) || (!has(self.storeName) && !has(self.scope) && !has(self.retentionDays) && !has(self.deleteOnSandboxDelete) && !has(self.displayName))`
  — rejects mixed shapes at apply-time. The pre-existing `storeName`
  and `scope` rules are wrapped in `has(self.bundleRef) || …` so the
  inline-path validations only fire when the bundle path is unused.

**Schema**

- Regenerated `deploy/helm/kars/templates/crd-karsmemory.yaml`
  via `DUMP_CLAWMEMORY_CRD_YAML=1 cargo test …
  helm_drift::tests::dump_karsmemory_crd_yaml`. Adds the
  `spec.bundleRef` block, relaxes `required: [storeName, scope]` on
  the spec to `required: [sandboxRef]`, and adds the new CEL mutex
  rule + `status.bundleRefDigest`. CNCF C10 labels preserved.

**Out of scope (deferred)**

- CLI dispatch `kars policy sign --kind memory-binding` — lands
  with the unified CLI in Slice 1c.6.

Test deltas: controller 636 → 654 (+18 memory parser tests).
clippy `-D warnings` clean, fmt clean, helm_drift clean, CNCF
conformance clean. Router untouched — wire contract unchanged
(`compile_to_binding` produces identical bytes from the effective
spec regardless of provenance).

### Slice 1c.3 — `InferencePolicy.spec.bundleRef` (signed OCI artifact)

Third step in the Slice 1c-real signing-generalization arc.
`InferencePolicy` now joins `EgressAllowlist` (1c.1) and `ToolPolicy`
(1c.2) on the unified `policy_fetcher::fetch_and_verify_generic`
pipeline: a single `kars policy sign --kind inference-policy`
command (lands in Slice 1c.6) produces a cosign-signed OCI artifact
that the controller pulls by digest and validates per
`SignerPolicy`.

**Producer side (controller)**

- New `controller/src/policy_canonical/inference.rs` —
  `InferenceKind: PolicyKind` impl with the per-kind canonical-form
  parser. Accepts only `tokenBudget`, `contentSafety`,
  `modelPreference`, `displayName` keys at top-level (a bundle is
  selector-agnostic so one signed artifact can be referenced by
  multiple `InferencePolicy` CRs with different `appliesTo`
  selectors). Structural validation rejects negative budgets,
  unrecognised severity types, empty `primary.deployment`,
  malformed `fallback[]` entries, and mis-typed `requirePromptShields`.
  Media type `application/vnd.kars.inference-policy.v1+json`.
  Per-kind cache slot via `OnceLock<CachedValue::Inference(...)>` on
  the shared `policy_canonical` cache, gated by `policy_fetcher::CACHE_TTL`.
  17 unit tests covering every rejection path.
- `InferencePolicySpec.bundleRef: Option<OciArtifactRef>` field
  added at spec top-level (mutex with `tokenBudget`/`contentSafety`/
  `modelPreference`/`displayName` — selector flows through CR,
  content flows from bundle).
- `InferencePolicyStatus.bundleRefDigest: Option<String>` field
  surfaces the verified OCI manifest digest after a successful
  `fetch_and_verify_generic::<InferenceKind>` call (distinct from
  `compiledDigest` which is the wire-contract value the router
  echoes back via `/internal/policy-status`).
- `inference_policy_reconciler::resolve_inference_source` —
  4-way match (no inline, no bundle / inline only / bundle only /
  both) mirroring `tool_policy_reconciler::resolve_agt_profile_source`.
  On the bundle path, merges the verified content fields onto the
  CR's `appliesTo` selector to produce the effective spec for
  `compile_to_profile`. `FetchError` variants map through the shared
  `policy_fetcher::reason_for_error` vocabulary (same as egress + tools).

**Admission**

- CEL rule on `InferencePolicySpec`:
  `!has(self.bundleRef) || (!has(self.tokenBudget) && !has(self.contentSafety) && !has(self.modelPreference) && !has(self.displayName))`
  — rejects mixed shapes at apply-time so the reconciler-side
  defense-in-depth check only fires on stale clusters running an
  older CRD revision.

**Schema**

- Regenerated `deploy/helm/kars/templates/crd-inferencepolicy.yaml`
  via `DUMP_INFERENCEPOLICY_CRD_YAML=1 cargo test …
  helm_drift::tests::dump_inferencepolicy_crd_yaml`. Adds the new
  `spec.bundleRef` block + the new CEL rule + the new
  `status.bundleRefDigest` field. CNCF C10 labels preserved.

**Out of scope (deferred)**

- CLI dispatch `kars policy sign --kind inference-policy`
  — lands with the unified CLI in Slice 1c.6.

Test deltas: controller 619 → 636 (+17 inference parser tests).
clippy `-D warnings` clean, fmt clean, helm_drift clean, CNCF
conformance clean. Router untouched — wire contract unchanged.

### Slice 1c.2 — `ToolPolicy.spec.agtProfile.bundleRef` (signed OCI artifact)

Continues the Slice 1c-real signing-generalization arc started in
1c.1 (`PolicyKind` trait + `policy_canonical` module). 1c.2 wires
the first per-kind consumer: `ToolPolicy.spec.agtProfile` now
accepts a signed OCI artifact as an alternative to inline YAML.

- **`AgtProfileSource.bundleRef`** — new field on `ToolPolicy.spec.agtProfile`,
  mutually exclusive with `inline`. The controller pulls the artifact
  via `policy_fetcher::fetch_and_verify_generic::<ToolsKind>`, cosign-
  verifies against the active `SignerPolicy`, parses the bytes through
  `policy_canonical::tools::parse` (UTF-8 + YAML mapping + required
  fields `version` / `agent` / `policies`), and writes the verified
  bytes into the compiled-profile `ConfigMap` under
  `agt-profile.yaml`. The wire contract with the router is **identical
  to the inline path** — the router doesn't know which source produced
  the bytes; the length-prefixed content digest (Slice 1b) closes the
  echo loop the same way either way.
- **OCI artifact media type:**
  `application/vnd.kars.agt-profile.v1+yaml`. Mismatches surface
  as `Ready=False / reason=InvalidRef`.
- **`ToolPolicyStatus.agtProfileBundleDigest`** — new status field
  carrying the verified OCI manifest digest (distinct from
  `agtProfileDigest`, which is the length-prefixed content digest the
  router echoes). `None` for the inline path. Populated only after
  cosign verification succeeds.
- **Mutual exclusion** — admission CEL
  (`!has(self.agtProfile) || !(has(self.agtProfile.inline) && has(self.agtProfile.bundleRef))`)
  rejects specs that set both at apply time. The reconciler also
  performs a runtime defense-in-depth check (`reason=InvalidSpec`) for
  older clusters lacking the latest CRD.
- **Error taxonomy** — fetch/verify failures reuse the egress
  `FetchError` vocabulary verbatim via `reason_for_error`:
  `SignerPolicyMissing` / `SignerPolicyMalformed` / `InvalidRef` /
  `Unauthorized` / `NotFound` / `SignatureVerifyFailed` /
  `IdentityMismatch` / `CanonicalFormViolation` / `Transient`. One
  vocabulary across all signed-policy kinds — operator docs stay
  minimal as 1c.3 / 1c.4 / 1c.5 land.
- **Canonical form for AGT YAML** intentionally permits comments
  (operator-authored YAML profiles); the OCI digest pins the bytes
  loaded into the router, so the byte-frozen "no comments" rule that
  the egress allowlist applies for semantic-deduplication does not
  apply here. Validation is structural (UTF-8 + parseable YAML mapping
  + required top-level fields).
- **TODO comments removed** in `controller/src/tool_policy.rs` —
  the long-deferred *"Slice 1c will add bundleRef"* §5 violation is
  now closed (the field is shipped).

`controller/src/policy_canonical/tools.rs` — new ~300 LOC module
with the `ToolsKind` `PolicyKind` impl, per-kind cache, and 15
unit tests (minimal/with-policies/with-comments parse, all
required-field rejection paths, non-UTF8/non-mapping rejection,
finalize/cache roundtrip, cross-kind cache isolation).

`controller/src/tool_policy_reconciler.rs` — new
`resolve_agt_profile_source` helper unifies the inline / bundleRef /
none / both-set cases into a single
`(bytes, oci_digest, degraded)` triple consumed by the existing
`ensure_profile_configmap` flow. 5 new unit tests covering all four
spec-shape cases + a tripwire test pinning the `fetch_error_to_degraded`
mapping to the shared `reason_for_error` taxonomy.

CRD schema regenerated; 14 helm_drift tests pass. 619 controller
tests (was 597 at 1c.1), clippy `-D warnings` clean, fmt clean.

### Slice 5d — `AllowlistDrift` structured diff + Headlamp banner

Closes Slice 5 DoD #5. The `AllowlistDrift=True` condition already
fires when a `KarsSandbox` carries both `allowedEndpoints` (inline)
and `allowlistRef` (signed artifact) and they diverge — but until
now the message was a single human sentence with no machine-readable
diff. Operators had to manually compare two host lists to see what
the bundle was missing.

- **`DriftSummary` payload appended to the condition message.**
  Format: `"… artifact wins | drift={JSON}"` where the JSON object
  has `added` (entries only inline — operator intent missing from
  the signed authority) and `removed` (entries only in the bundle —
  authority has hosts the operator did not echo). Entries are
  `host:port` strings, port normalized to `443`, sorted
  lexicographically. Empty-list contracts: no drift ⇒ no JSON
  payload at all (legacy message preserved). Pinned in
  `controller/src/policy_fetcher.rs::DriftSummary` and
  serde-roundtrip-tested.
- **Headlamp plugin banner.** Every `KarsSandbox` detail view now
  shows a yellow "Allowlist drift detected" section when the
  `AllowlistDrift` condition is `True`. The banner parses the
  trailing JSON and renders a two-row table (only-in-inline /
  only-in-bundle) with the host list. Falls back to the raw
  condition message when the JSON suffix is absent
  (forward-compat).
- **No wire surface change.** The drift JSON is a suffix of an
  existing condition message — no new CRD field, no router
  protocol bump, no controller env var. Old plugins ignore the
  suffix; new plugins parse it.

### Slice 5c.2 — `Unsigned` warning condition + helm `requireSigned` fail-closed toggle

Surfaces the gap when a `KarsSandbox` uses
`spec.networkPolicy.allowedEndpoints` (inline) without a signed
`spec.networkPolicy.allowlistRef`, and gives operators a single
helm switch to flip the policy from *allow with warning* to
*fail-closed*.

- **Default behaviour (no change to working sandboxes):** inline
  allowlists keep reconciling. The controller now additionally
  stamps `AllowlistVerified=False / reason=Unsigned` so operators
  see the missing attestation in `kubectl describe karssandbox` and
  in the Headlamp panel. The L4 NetworkPolicy and the L7 router
  allowlist mount are still programmed from the inline list — no
  egress regression.
- **`egress.requireSigned: true`** (new helm value, default
  `false`): when set, the controller refuses to program user egress
  for inline-only allowlists. `endpoints` is dropped, the L7 mount
  is published empty (router rejects every L7 attempt), and the
  sandbox stamps `Degraded=True / reason=Unsigned` with an
  actionable message pointing operators to either sign the bundle
  via `allowlistRef` or relax the helm value.
- Threaded through `controller-deployment.yaml` as the
  `REQUIRE_SIGNED_ALLOWLIST` env var. `policy_fetcher`'s
  `require_signed_allowlist()` reads it on every reconcile so
  operators can toggle without a controller restart.
- New `reason::UNSIGNED` constant in `status::conditions`. Existing
  cosign verify path (`allowlistRef` set) is unchanged — it already
  emits `AllowlistVerified=True / reason=Verified` on success and
  the appropriate verify-fail reasons otherwise.
- Reconciler's `fail_closed_no_lkg` short-circuit now distinguishes
  *verify-fail-no-LKG* (`reason=FailedClosed`) from the new
  *require-signed-rejection* path (`reason=Unsigned`) so the
  Degraded message is actionable in either case.
- Tests: 3 new + 1 updated unit tests in `policy_fetcher::tests`
  (`resolve_inline_only_with_require_signed_fails_closed`,
  `resolve_inline_empty_with_require_signed_is_noop`,
  `require_signed_allowlist_parses_truthy_values`, plus the
  existing `resolve_inline_only_emits_authoritative_inline` now
  asserts the `Unsigned` warning).
- Closes Slice 5 DoD #7 (attestation surface) — note: full signed
  *bundleRef path was always-on since S12.e; Slice 5c.2 closes the
  loop on the *unsigned* side so the cosign infra is no longer
  silent for inline-only sandboxes.

### Slice 5c.1 — Egress allowlist mount + router echo (DoD #2 wire)

Wires the controller-published signed egress allowlist into the
router's L7 enforcement via the same ConfigMap → mount → loader →
`/internal/policy-status` echo pattern used by KarsMemory (Slice 3a).
Also strips the decorative, unsigned in-memory mutable allowlist
surface that had no audit trail and no signing.

**Controller (producer):**
- `controller/src/egress_allowlist_compile.rs` (new, ~245 lines) —
  pure compiler from `EgressAllowlistSpec` → canonical JSON +
  length-prefixed sha256 (`u64-BE(name.len()) || name || u64-BE(body.len()) || body`).
  Hosts sorted by `(host,port)`, lowercased, dedup, port default 443.
  Identical wire layout to KarsMemory binding. 12 unit tests.
- `controller/src/reconciler/mod.rs` — publishes
  `karssandbox-{name}-egress-allowlist` ConfigMap, mirrors into
  sandbox namespace, mounts at `/etc/kars/egress/allowlist.json`,
  sets `EGRESS_ALLOWLIST_DIR=/etc/kars/egress` env, stamps
  `kars.azure.com/egress-allowlist-digest` annotation.

**Router (consumer):**
- `inference-router/src/egress_allowlist_loader.rs` (new, ~480 lines)
  — `LoadedEgressAllowlist` handle, `load_and_install()` swaps the
  shared `Blocklist` allowlist on `Loaded`, drains to empty on
  `NoBinding`, leaves prior state intact on `Error` (transient
  parse blip must not knock data plane offline). mtime poller
  mirrors `memory_binding_loader`. ~12 tests.
- `inference-router/src/blocklist.rs` — new `replace_allowlist`
  taking `&[(host, port)]`. Atomically swaps the live allowlist.
- `inference-router/src/main.rs` — watcher spawn parallel to
  memory binding loader.
- `inference-router/src/routes/mod.rs` — `AppState.egress_allowlist`
  handle field; initial install at construction.
- `PolicyKind::EgressAllowlist` echo on `/internal/policy-status`.

**Decorative surface removal (no signing, no audit ⇒ deleted):**
- `controller/src/crd.rs` — `NetworkPolicyConfig.approval_required`
  field gone; `KarsSandboxStatus.pending_approvals` gone.
- `controller/src/status/mod.rs` — `pendingApprovals` JSON literals
  gone.
- `controller/src/mesh_peer/offload.rs` — auto-minted CR no longer
  sets `approvalRequired`.
- Router: `/egress/approve|deny|pending|enforce` routes gone;
  `pending_approvals`, `PendingApproval`, `allow_domain`,
  `deny_domain`, `get_pending_approvals`, `record_proxy_block` gone
  from `blocklist.rs`/`forward_proxy.rs`/`egress.rs`.
- CLI: `cli/src/commands/operator/actions.ts` — `approveDomain` and
  `denyDomain` removed; `enforceEgress` no longer POSTs to deleted
  `/egress/enforce`, just CRD-patches.
- CLI: `cli/src/commands/operator.ts` — `a` and `Shift-A` (approve)
  key handlers gone; `d` simplified to delete-agent only.
- CLI: `approvalRequired: true` removed from 7 producer call sites
  (`add.ts`, `handoff.ts`, `up/sandbox_bringup.ts`,
  `migrate/from_kagent.ts`, `dev/local-k8s.ts`, `add.test.ts`).
- CLI panels: phantom `spec.approvalRequired` reads on ToolPolicy
  removed from `datasource.ts`, `types.ts`, `layout.ts`,
  `toolpolicy.ts`, `dialogs/agent_detail.ts`, `fixtures.ts` —
  the field never existed in the ToolPolicy CRD schema (ToolPolicy
  has per-rule `rules[].approval`, not `spec.approvalRequired`).
- Headlamp: `pendingApprovals` removed from `OverviewMetrics`,
  `computeMetrics`, Stat tile, Network Policy table.
- Helm: `approvalRequired` schema block removed from
  `crd.yaml`; status `pendingApprovals` removed.
- Docs/examples: stale `approvalRequired: true` lines stripped from
  9 example manifests, `docs/security-validation.md`, and
  `docs/internal/competitive.md`.

**Wire contract:**
- File: `allowlist.json`, env: `EGRESS_ALLOWLIST_DIR`,
  mount: `/etc/kars/egress/`,
  PolicyKind wire string: `"EgressAllowlist"`.
- Schema: `{"schemaVersion":1,"endpoints":[{"host","port"}]}`.

Verified: 863 router lib tests, 574 controller tests, 692 CLI tests,
`cargo clippy --workspace --all-targets -D warnings` clean,
`cargo fmt --check` clean, headlamp build clean.

### Slice 5f — security.md egress reframe (DoD #6)

Slice 5 DoD #6 is *"docs/architecture.md, docs/security-model.md,
README.md reframed"* — saying explicitly that the router is THE
enforcement point for egress and that the K8s NetworkPolicy +
iptables `egress-guard` are **safety nets** that fail closed only
if the router is bypassed or compromised.

- `docs/architecture.md` and `README.md` were already correctly
  reframed in earlier slices.
- `docs/security.md` (the project's security-model doc; the
  principles.md reference to `docs/security-model.md` resolves here)
  Layer 5 section rewritten: explicit "router is THE policy
  enforcement point", iptables/NetworkPolicy labelled "safety net #1"
  and "safety net #2" with prose explaining the failure modes each
  catches.

### Slice 5b — `egressMode` enum replaces `learnEgress` bool (DoD #3)

Replaces `KarsSandbox.spec.networkPolicy.learnEgress: bool` with
`egressMode: Strict | Learn` enum across the controller, router,
CLI, Headlamp plugin, helm CRD schema, and docs. Default = `Learn`.
The `Approval` variant is deferred to Slice 5c (no consumer yet
per principles §5). No back-compat shim: the repo has no live
deployments, so the legacy field was removed cleanly rather than
deprecated.

- `controller/src/crd.rs`: new `EgressMode` enum (`#[derive(Default)]`
  with `#[default]` on `Learn`); replaces `NetworkPolicyConfig.learn_egress`.
  Tests cover default + wire-format round-trip in PascalCase.
- `controller/src/reconciler/mod.rs`: emits `EGRESS_MODE=strict|learn`
  on the sandbox pod env. No back-compat `EGRESS_LEARN_MODE`.
- `inference-router/src/routes/mod.rs`: consumes `EGRESS_MODE`, defaults
  to Learn when unset.
- `inference-router/src/spawn/mod.rs`: sub-agent CR builder reads
  `networkPolicy.egressMode` and emits the new field on respawn.
  Internal `SpawnRequest.learn_egress: bool` retained (not wire).
- `deploy/helm/kars/templates/crd.yaml`: `learnEgress` removed
  from the schema; `egressMode` enum-validated.
- `cli/src/commands/{add,policy,handoff,handoff/helpers,up/sandbox_bringup,
  dev/local-k8s,operator/actions}.ts`: every CR producer/reader migrated.
- `tools/headlamp-plugin/src/index.tsx`: all 4 egress readers consume
  `egressMode` directly. Phase chips + dashboard counters honour the
  new enum.
- `docs/use-cases.md`, `docs/egress-proxy.md`: doc samples updated.

### Slice 5a — Surface blocked egress attempts (DoD #1)

First slice in the Slice 5 "egress polish + observability" sequence.
Closes Slice 5 DoD #1 (*"`kars egress blocked` lists every host the
agent attempted that the enforcement layer refused"*) by exposing the
existing in-process `BlockedBuffer` over operator-facing surfaces.

- `inference-router/src/egress_blocked.rs`: new `snapshot_since` +
  `top_hosts` methods on `BlockedBuffer`. Newest-first ordering by
  `last_seen_unix`; `top_hosts` aggregates across `(sandbox, port)` by
  hostname with a deterministic secondary sort for tied counts. 7
  unit tests cover filter cutoffs, dedup count carry-through,
  aggregation across sandboxes/ports, `n=0` early return, and the
  100-cap truncation.
- `inference-router/src/routes/internal.rs`: two new endpoints
  mounted on the admin-gated `protected` router:
  - `GET /internal/egress/blocked?since=<rfc3339|unix|-Nm>` — full list.
  - `GET /internal/egress/blocked/top?window=<duration>&n=<int>` —
    top-N rolling-window aggregate.
  Both emit `schema_version: 1` envelopes carrying RFC 3339 strings
  alongside raw Unix seconds for downstream parsers. Hand-rolled
  duration + RFC 3339 parsers (no `chrono` dep) with 7 unit + 6
  integration tests covering bare seconds, `s/m/h/d` suffixes,
  relative `-Nm` form, malformed input → `0`, the `n ≤ 100` cap, and
  the `window` default of 5m.
- `cli/src/commands/egress/blocked.ts`: new
  `kars egress blocked <sandbox> [--since 10m] [--top]
  [--window 1h] [--n 20] [--watch] [--json]` subcommand. Mirrors
  the `kars inspect` token-resolution path
  (`router-admin-token` secret first, in-pod `admin-token` file
  fallback) and uses in-pod `kubectl exec curl` to avoid
  port-forward collisions. `--watch` re-renders every 5s with VT
  clear; `--top` overrides `--since` (window is its own filter).
  13 vitest unit tests cover query-string composition, the renderer
  surface (HOST/PORT/SANDBOX/LAST_SEEN/COUNT columns, empty-state
  message, since-filter line, top-N window line) and the
  `unixToIso(0) === "epoch"` sentinel.

Producer→consumer loop is real and complete: the router has been
populating `BlockedBuffer` from the forward proxy since S12.f; this
slice just makes that surface visible to operators without giving
the agent any new wire access.

### Slice 4e — Slice 4 docs consolidation (DoD #8)

Closes Slice 4 DoD #8 (*"CHANGELOG + `docs/api/mcpserver.md` updated"*).
Per-CRD doc pages have been consolidated into
[`docs/api/crd-reference.md`](docs/api/crd-reference.md) +
[`docs/api/lifecycle.md`](docs/api/lifecycle.md) since Slice 1; the
remaining gap was stale singular-form prose:

- `docs/api/crd-reference.md`: `spec.mcpRefs` corrected to
  `spec.mcpServerRefs`; `McpServer` section rewritten to reflect the
  Slice 4 plural model — per-server `/etc/kars/mcp/<name>/`
  volumes, multi-issuer `OAuthVerifier`, namespaced
  `{server}.{tool}` dispatch, `allowed_tools` semantics
  (`["*"]` vs explicit subset vs empty = fail-closed).
- `docs/api/lifecycle.md`: `/v1/mcp/*` proxy reference updated to
  `/mcp` (the actual route); new "Plural binding (`mcpServerRefs`,
  Slice 4)" subsection documents the per-server volume layout,
  OAuth verifier population (4d.3), and namespaced forwarder
  catalog (4d.4); `Ready` row gains plural-McpServer + KarsMemory
  echo coverage. Stale-file sweep (DoD #6) explicitly documented
  as producer-side: each reconcile rewrites the current ref set,
  removed-server volumes disappear on next kubelet pod sync.

No code changes. Closes Slice 4.

### Slice 4d.4 — namespaced MCP tool forwarder (DoD #3 — dispatch half)

Closes the dispatch half of Slice 4 DoD #3 (*"…with namespaced tool
names; tool calls route to the correct upstream"*). The router no
longer serves only the in-tree `EchoDispatcher` at `/mcp` — when at
least one McpServer is discovered with a usable upstream URL, traffic
is dispatched to a new `RouterToolDispatcher` that proxies into the
upstream MCP server declared by `McpServer.spec.url`.

What this PR adds:

- **Controller — `McpServerMeta` extension.** `mcp_server_reconciler.rs`
  now writes two additional fields into the per-server `meta.json`
  key alongside Slice 4d.3's OAuth metadata: `url` (the upstream MCP
  server URL) and `allowedTools` (the per-server allow-list). Empty
  fields are skipped via `skip_serializing_if` to keep the wire shape
  forward-compatible.
- **Router — `DiscoveredMcpServerMeta` extension.** `mcp::registry`'s
  consumer-side struct gains the matching `url` + `allowed_tools`
  fields. The struct now derives `Default` so future field additions
  don't break test fixtures (4 existing test literals updated to use
  `..Default::default()` trailing spread for forward-compat).
- **Router — `mcp::forwarder` module (new).** Introduces
  `RouterToolDispatcher` implementing `AsyncToolDispatcher`. At
  startup, `RouterToolDispatcher::discover()` walks the registry and
  for each server:
    - POSTs JSON-RPC `tools/list` to `meta.url` (per-call timeout,
      default 5 s, configurable via `MCP_FORWARDER_DISCOVERY_TIMEOUT_SECS`).
    - Filters the response through `meta.allowed_tools` (`["*"]`
      exposes every upstream tool; an explicit list selects the
      named subset; empty fails closed).
    - Prefixes each tool with the server's snake_case name (so
      `github-mcp` exposing `search` is advertised as
      `github_mcp.search`).
  Servers with empty URL, empty allow-list, an OAuth requirement
  (deferred to Slice 4d.5), unreachable upstreams, or HTTP/JSON-RPC
  errors during discovery are recorded in `skipped` with a human-
  readable reason and excluded from the catalog. The router still
  starts — operators see the gap via the structured logs at startup.
- **Router — `mcp::tools::AsyncToolDispatcher` swap-in.**
  `McpRouteState` gains a `with_tools()` builder. When the registry
  is non-empty, `main::build_mcp_router()` swaps the default
  `EchoDispatcher` for the forwarder via that builder; otherwise
  the existing dev/echo behaviour is preserved untouched.
- **Dispatch path.** On `tools/call`, `RouterToolDispatcher::invoke`
  splits the namespaced name on the first `.` to find the
  destination server, then forwards a JSON-RPC `tools/call`
  envelope to the upstream URL. Upstream protocol errors surface
  as `is_error: true` `ToolCallOutput`s; HTTP 5xx/4xx surface as
  `DispatchError::ExecutionFailed`; missing prefixes / unknown
  suffixes surface as `DispatchError::UnknownTool`.

Outbound auth scope: **unauthenticated upstreams only.** Servers
whose `meta.json` carries an `issuer` are deliberately skipped with
`reason = "outbound OAuth unsupported in 4d.4 …"` — outbound OAuth
(client-credentials / on-behalf-of) lands in Slice 4d.5 once we
have a real credential source wired (sandbox-mounted secret per
McpServer). This is the §5 anti-scaffolding boundary: the consumer
that ships in 4d.4 is the one we can actually drive end-to-end.

Test coverage (15 new unit tests in `mcp::forwarder::tests`,
exercising both happy path and every skip-reason branch):

- `server_name_to_prefix_converts_hyphens` — name→prefix mapping.
- `split_namespaced_name_happy_and_edge` — dispatch parser including
  multi-dot tool suffixes (`foundry.memory.update` survives intact).
- `filter_by_allowlist_star_returns_all` / `_named_subset` — the
  two allow-list semantics, asserted on real `ToolDefinition`s.
- `discover_happy_path_builds_namespaced_catalog` — full end-to-end:
  mock upstream `tools/list` → forwarder catalog carries the
  prefixed names.
- `discover_filters_by_allow_list` — same, with a non-`*` allow-list.
- `discover_skips_servers_with_empty_url` /
  `_requiring_outbound_oauth` / `_with_empty_allow_list` /
  `_whose_upstream_returns_500` — each skip reason is recorded with
  the expected substring (operator-actionable).
- `invoke_forwards_call_and_returns_content` — `tools/call`
  round-trips through the mock upstream and the agent sees the
  upstream-provided content unchanged.
- `invoke_unknown_tool_returns_unknown_tool` — three negative
  branches (wrong prefix, unknown suffix, no `.` at all).
- `invoke_surfaces_upstream_json_rpc_error_as_is_error` — JSON-RPC
  errors collapse into `ToolCallOutput { is_error: true, ... }`
  (per MCP spec: protocol errors vs. semantic errors).
- `invoke_returns_execution_failed_on_upstream_5xx` — HTTP 5xx
  surfaces as `DispatchError::ExecutionFailed` with the status in
  the reason string.
- `multi_server_namespaces_dispatch_correctly` — two mock upstreams,
  the dispatcher routes each invocation to its own server's URL.

Backward compatibility:

- Registries with no `meta.json` files or no `url` fields fall
  through to the existing `EchoDispatcher`, preserving the Slice 4d.3
  / 4d.1 dev surface.
- The single-issuer `MCP_JWKS_PATH` legacy path remains the third
  fallback for production mode without a registry.

Files touched:

- `controller/src/mcp_server_reconciler.rs` — `McpServerMeta` gains
  `url` + `allowed_tools`.
- `inference-router/src/mcp/registry.rs` — `DiscoveredMcpServerMeta`
  gains matching fields + `Default` derive.
- `inference-router/src/mcp/forwarder.rs` — new module.
- `inference-router/src/mcp/mod.rs` — wire module.
- `inference-router/src/mcp/oauth.rs` — 4 test fixtures updated for
  forward-compat with the new meta fields.
- `inference-router/src/routes/mcp.rs` — `McpRouteState::with_tools`
  builder; TODO comment for "future RouterToolDispatcher" deleted.
- `inference-router/src/main.rs` — `build_mcp_router` now async,
  discovers the forwarder catalog before mounting `/mcp`.

### Slice 4d.3 — multi-issuer OAuth verification (DoD #3 — OAuth half)

Closes the OAuth half of Slice 4 DoD #3 (*"each McpServer has its own
JWKS"*). Each McpServer now has its OAuth tokens validated against
*its own* JWKS, with a per-issuer `audience` and `scopes` override —
all driven by a `meta.json` file the controller writes alongside
`jwks.json` into the per-server ConfigMap mounted at
`/etc/kars/mcp/<name>/`.

What this PR adds:

- **Controller — `McpServerMeta` producer.**
  `mcp_server_reconciler.rs` now writes a second key, `meta.json`, into
  the `mcp-<name>-jwks` ConfigMap alongside `jwks.json`. The
  serialized shape carries `{ issuer, audience?, scopes[] }` —
  serialized in camelCase, with optional/empty fields skipped for
  forward-compat. The struct + helper `McpServerMeta::from_spec`
  centralise the wire contract.
- **Router — `DiscoveredMcpServerMeta`.** `mcp::registry` gains a
  matching deserialize-side struct and reads `meta.json` adjacent to
  each `jwks.json` during `scan()`. Missing files are silently
  back-compat (pre-4d.3 layouts → `meta = None`); malformed or
  empty-issuer files are *recorded in `skipped`* so operators see
  the gap honestly (principles §3 — no silent failure).
- **Router — multi-issuer `OAuthVerifierConfig`.**
  - `expected_audience` is now a per-issuer floor; new
    `per_issuer_audience: HashMap<String, String>` overrides on a
    per-token basis (keyed by the token's `iss` claim).
  - `required_scopes` is now a per-issuer floor; new
    `per_issuer_scopes: HashMap<String, Vec<String>>` overrides.
  - New `OAuthVerifierConfig::from_registry(&McpServerRegistry,
    default_audience, default_scopes, leeway) -> Result<Option<Self>>`
    materialises a multi-issuer config from a scanned registry.
    Returns `Ok(None)` when no servers carry meta — the caller
    (`build_mcp_router`) then falls back to the legacy single-JWKS
    `from_jwks_file` path. Conflicting JWKS for the same issuer
    across two servers surface as a hard error rather than silently
    overwriting.
- **Router — `build_mcp_router` wires the registry-first path.**
  When `MCP_PRODUCTION_MODE=true` and the registry is non-empty, the
  router prefers the multi-issuer path. Empty registry / no-meta
  fallback to the legacy `MCP_JWKS_PATH` path. Refusal to mount on
  hard error remains intact (operators see a clear startup-time
  error instead of an unauthenticated `/mcp`).

The per-issuer pin works because `verify_access_token` already keys
JWKS lookup off the token's claimed `iss` (which is then re-validated
by `Validation::set_issuer`). Slice 4d.3 simply lifts the audience and
scope checks onto the same per-issuer key — so a token from server-A
carrying server-B's audience fails closed even though both audiences
are listed in the same config.

Verified: 820 router lib tests pass (+10 new for multi-issuer aud,
multi-issuer scopes, `from_registry` happy/none/conflict paths, meta
load happy/skip paths), 559 controller tests pass, `cargo clippy
--all-targets -- -D warnings` clean across workspace, `cargo fmt
--check` clean.

Out of scope for 4d.3 (queued for 4d.4):

- Namespaced tool dispatch (`/mcp/<server>/...`) — needs a real
  upstream MCP forwarder backend; until one lands, dispatch
  namespacing would be scaffolding (principles §5).

### Slice 4d.2 — per-server McpServer mount scheme + router discovery (DoD #1 + #6)

Closes Slice 4 DoD #1 (*"≥ 3 plural McpServers reachable e2e"*) at the
mount-and-discovery layer, and DoD #6 (*"stale-file sweep on ref
removal"*) via reconciler-driven volume rebuild. Multi-JWKS OAuth
verification and namespaced tool dispatch (DoD #3) follow in **Slice
4d.3** — this slice ships the producer-side mount layout and the
router-side discovery surface that 4d.3 will consume.

What this PR adds:

- **Controller — per-server volume scheme.** `reconciler/mod.rs`
  McpServer mirror block now iterates the full
  `governance_config.effective_mcp_server_refs()` list instead of
  short-circuiting at length > 1. Each ref produces its own
  ConfigMap/Secret pair mounted at per-name subdirectories:
  - `/etc/kars/mcp/<name>/jwks.json` (from `mcp-<name>-jwks` CM)
  - `/etc/kars/mcp-signing/<name>/...` (from `mcp-<name>-signing` Secret)

  Volume names follow `mcp-jwks-<name>` / `mcp-signing-<name>`. The
  CRD's `maxItems: 8` on `mcpServerRefs` plus the DNS-1123 constraint
  on ref names keeps total volume names ≤ 63 chars.

- **Legacy env-var contract preserved.** The first entry (idx 0)
  continues to set `MCP_JWKS_PATH=/etc/kars/mcp/<name0>/jwks.json`
  and `MCP_SIGNING_KEY_DIR=/etc/kars/mcp-signing/<name0>` so the
  existing single-JWKS OAuth verifier in
  `inference-router/src/main.rs::build_mcp_router()` keeps working
  unchanged. New env `MCP_JWKS_DIR=/etc/kars/mcp` is set once
  per pod whenever any McpServer ref mirrored — the discovery hook
  consumes it.

- **`inject_container_env` helper** in
  `controller/src/reconciler/governance_mounts.rs:362` — idempotent
  env-var injection on a named container without requiring a volume
  mount. Used to land `MCP_JWKS_DIR` after per-server volumes have
  been added in a loop. 4 dedicated unit tests cover happy path,
  idempotence, missing-env-array creation, and absent-container
  no-op.

- **Router — startup discovery scan.** New `inference-router/src/mcp/registry.rs`
  with `scan(dir)` + `discover_from_env()`. At process start `main.rs`
  reads `MCP_JWKS_DIR`, enumerates immediate subdirectories that
  contain a parseable RFC-7517-shaped `jwks.json`, and emits:

  ```text
  Discovered 3 McpServer JWKS file(s)
    mcp_jwks_dir = "/etc/kars/mcp"
    count = 3
    servers = ["foundry-builtins", "github", "internal-knowledge"]
  ```

  Candidates that fail validation (missing `jwks.json`, malformed JSON,
  missing `keys` array) are surfaced via `tracing::warn!` with the
  exact rejection reason — never silently dropped (principles §3). 7
  unit tests cover empty dir, missing dir, three-server happy path,
  empty-subdir skip, malformed JSON skip, top-level file ignore, and
  path correctness.

- **Stale-file sweep (DoD #6) by reconcile.** Each reconciliation
  pass rebuilds the Deployment pod-spec from the *current*
  `effective_mcp_server_refs()`. Refs removed from the CR produce no
  volume/mount in the next SSA patch — kube-apiserver-side
  reconciliation naturally drops them. No explicit sweep code
  needed; in-process hot removal (without pod restart) is a 4d.3
  enrichment when the inotify watcher arrives.

- **Removed `PLURAL_MCP_SERVERS_UNSUPPORTED_YET`** condition reason
  constant — its single call site disappeared with the loop
  refactor. The 4d.1 placeholder did its job; the gap it described
  is closed.

- **CRD doc comment** on `mcp_server_refs` now describes the 4d.2
  mount layout and forward-references 4d.3 for multi-JWKS OAuth +
  namespaced tool dispatch.

What is explicitly **not** in this slice (deferred to Slice 4d.3):

- Multi-JWKS OAuth verification (`/mcp` route still validates against
  the first ref's `jwks.json` via the legacy `MCP_JWKS_PATH`).
- Namespaced tool dispatch (`{server}.{tool}` routing).
- In-process inotify-driven hot reload of the registry.
- Per-server signing-key selection for outbound tool calls.

The discovery log surface is the operator-facing closure of DoD #1:
operators apply a `KarsSandbox` with N `mcpServerRefs`, then verify
via `kubectl logs` that the inference router enumerates exactly N
server names. This is a real consumer (principles §5 — no
scaffolding) even though OAuth verification is single-JWKS today.

Verified: 559 controller + 804 router tests pass, clippy
`-D warnings` clean across workspace, `cargo fmt --check` clean.

### Slice 4d.1 — `mcpServerRefs` plural (DoD #2 deprecation)

Slice 4 DoD #2 says: *"`mcpServerRef` (singular) emits a Warning event
deprecating in favor of `mcpServerRefs`."* This slice ships the plural
CRD field + a backward-compat shim that keeps the singular working
as a length-1 alias, alongside admission-CEL guard rails for the
plural form. The router-side per-server file scheme (DoD #1, #3, #6)
lands in **Slice 4d.2**.

What this PR adds:

- `controller/src/crd.rs` — new `GovernanceConfig.mcp_server_refs:
  Vec<LocalObjectRef>` field with `#[serde(default,
  skip_serializing_if = "Vec::is_empty")]` so empty lists don't
  pollute serialized CRs. The legacy singular `mcp_server_ref`
  carries a deprecation doc-comment but remains honored.
- `controller/src/crd.rs::GovernanceConfig` — two new helpers:
  `effective_mcp_server_refs()` returns the unified list (plural
  wins; singular degrades to length-1; both empty → empty list),
  and `uses_singular_mcp_server_ref()` is true iff the deprecated
  path is being used. Every downstream consumer goes through this
  pair so the shim doesn't scatter.
- `controller/src/status/conditions.rs::reason` — two new constants:
  `McpSingularDeprecated` (Warning surface for singular use) and
  `PluralMcpServersUnsupportedYet` (Degraded reason emitted when
  `mcpServerRefs.len() > 1` until 4d.2 wires per-server addressing).
- `controller/src/reconciler/mod.rs` — refactored the
  McpServer mirror loop to iterate `effective_mcp_server_refs()`.
  When the singular field is in use, emits a `tracing::warn` with
  `reason = McpSingularDeprecated` every reconcile. When the list
  length exceeds 1, short-circuits via the existing `degrade!`
  macro with `reason=PluralMcpServersUnsupportedYet` — refusing to
  reconcile is the most honest surface until Slice 4d.2 lands
  (principles §3: typed contract with truthful
  "not-yet-enforced" signal; never silently drop entries 2..N).
- `deploy/helm/kars/templates/crd.yaml` — admission CEL:
  mutex between singular and plural (`!(has(self.mcpServerRef) &&
  size(self.mcpServerRefs) > 0)`), `maxItems: 8` (router-side
  scheme is sized for this; beyond that operators should use
  registry-mode federation), and per-name uniqueness
  (`all(r, exists_one(s, s.name == r.name))`) to catch
  copy-paste duplicates at admission instead of at mount-time.

Tests: 6 new unit tests on the helpers + serialization shape (omit-
when-empty, camelCase wire key, three precedence cases). Controller
suite: **555 passing** (549 prior + 6 new). `cargo clippy
--all-targets -- -D warnings` clean, `cargo fmt --check` clean.

Out of scope for 4d.1 (queued for 4d.2):

- Per-server `jwks-{name}.json` / `tools-{name}.json` file scheme.
- Router-side `McpServerRegistry` for namespaced tool dispatch.
- Stale-file sweep (DoD #6).
- e2e fixture with ≥ 3 servers (DoD #1).

### Slice 4c — Azure Monitor remote audit sink (DoD #5)

Slice 4a (PR #287) shipped the sandbox-local JSONL audit log. Slice 4b
(PR #289) shipped `kars audit tail`. Slice 4c closes Slice 4 DoD
#5 — *"audit rows reach a remote sink"* — by introducing an
`AuditSink` trait and a real Azure Monitor (Log Ingestion API) sink
that delivers rows asynchronously to a Data Collection Endpoint.

What this PR adds:

- New `inference-router/src/audit_sink.rs` (~430 lines):
  - `AuditSink` trait (sync `write(&entry)`) + `CompositeSink` fan-out.
  - `LocalJsonlSink` wraps the existing `JsonlAuditWriter` (Slice 4a).
  - `AzureMonitorSink` posts `[{...}]` batches to
    `{dce}/dataCollectionRules/{dcr_immutable_id}/streams/{stream}?api-version=2023-01-01`
    with a Bearer token from `WorkloadIdentityAuth::get_token("https://monitor.azure.com/")`.
    POSTs are `tokio::spawn`-ed per row so the audit chain stays
    non-blocking — request handling never waits on the network.
  - `build_sink_from_env(sandbox, auth)` composes the right sink set
    from `KARS_AUDIT_DIR` + `KARS_AUDIT_AZMON_{DCE,DCR_ID,STREAM}`.
  - 7 unit tests covering config parsing, composite fan-out, URL
    composition, and the `TimeGenerated` wire shape.
- `inference-router/src/governance/mod.rs` — swapped
  `audit_jsonl: Option<JsonlAuditWriter>` for
  `audit_sink: Option<Arc<dyn AuditSink>>`. `audit_log()` routes
  every chained entry through the composite sink. The legacy
  `open_jsonl_writer()` free function is gone — `audit_sink` owns
  configuration end-to-end.

Operator surface (env vars, all three required for AzMon to engage;
any missing → AzMon sink disabled silently, local JSONL still on):

| Var | Meaning |
|-----|---------|
| `KARS_AUDIT_AZMON_DCE` | Data Collection Endpoint URL (e.g. `https://my-dce.eastus-1.ingest.monitor.azure.com`) |
| `KARS_AUDIT_AZMON_DCR_ID` | Immutable ID of the Data Collection Rule (`dcr-…`) |
| `KARS_AUDIT_AZMON_STREAM` | Custom stream name on the DCR (e.g. `Custom-KarsAudit_CL`) |

The sandbox UAMI needs **Monitoring Metrics Publisher** on the DCR.

Wire shape (one JSON object per row in the array body):

```json
{
  "TimeGenerated": "2026-05-13T12:34:56.789Z",
  "sandbox": "demo",
  "seq": 42,
  "agent_id": "agent-1",
  "action": "tool.foundry.memory.search",
  "decision": "allow",
  "prev_hash": "…",
  "hash": "…"
}
```

The typed `McpServer.spec.auditSink` CRD field (replacing env-var
bootstrap) is deferred to **Slice 4d** alongside the plural McpServer
migration so the CRD shape and the plural namespacing land together.

### Slice 4b — `kars audit tail` CLI (DoD #7)

Slice 4a wrote a durable JSONL audit log to
`/var/log/kars/audit/{YYYY-MM-DD}.jsonl` inside the
`inference-router` container. Slice 4b gives operators a first-class
way to read it — no port-forward, no `kubectl exec` incantation
memorisation, no jq pipelines on a 50 KB-line file.

What this PR adds:

- New `cli/src/commands/audit.ts` — `kars audit tail <sandbox>`
  shells into the sandbox pod's `inference-router` container and
  `tail`s the day-keyed JSONL file. Supports `--follow` for live
  streams, `--lines N` (cap 10000), `--decision`, `--agent`,
  `--action` substring filters, `--date YYYY-MM-DD` for historical
  files, `--json` for machine-readable output, and `--dir` to
  override the in-pod audit directory when the operator has changed
  `KARS_AUDIT_DIR`.
- Pretty render colours by decision (`allowed`/`success` green,
  `denied`/`flagged`/`rejected` red, `sanitized` yellow); truncates
  long agent_ids and actions with `…`; aligns columns for grep.
- `--date` input is regex-validated (`^\d{4}-\d{2}-\d{2}$`) before
  the shell escape — shell-metacharacter attempts via `--date` are
  rejected at the CLI boundary.
- Wired into `cli.ts` under the Observability command group
  (`trace`, `eval`, `operator`, `audit`).
- 26 new vitest cases cover line parsing, filter combinations,
  date-key validation, lines bounds, pretty rendering, and graceful
  handling of malformed input lines (the tail keeps going).

**DoD coverage:** Slice 4 DoD #7 satisfied. Remaining 4b deferrals
(historical multi-day search, jq-friendly raw-row alias) tracked
under Slice 4c.

### Slice 4a — durable JSONL audit sink (DoD #4)

The router's audit chain has always been an in-memory `Vec<AuditEntry>`
(via `agentmesh::AuditLogger`). On router restart, every audit row was
lost — fine for the hash-chain receipt embedded in each response, but
unworkable for the operator-facing audit story Slice 4 demands
(`kars audit tail`, remote sinks). This slice closes DoD #4 by
mirroring every chain entry to a sandbox-local JSONL file as a
side-effect of the existing `audit.log()` call.

What this PR adds:

- `inference-router/src/audit_jsonl.rs` — `JsonlAuditWriter` with
  per-date file rotation (`{date_key}.jsonl`, date key derived from
  the entry's RFC 3339 timestamp), `O_APPEND` writes (atomic for
  lines ≤ `PIPE_BUF`), and graceful degrade when the directory is
  not writable. 8 unit tests.
- `Governance::audit_log(...)` helper — single chokepoint that
  records into the in-memory chain *and* mirrors to JSONL. All 9
  production callsites in `governance/mod.rs`,
  `governance/trust_ops.rs`, and `providers/audit_impl.rs` go
  through it. The handful of test-only `audit.log(...)` calls
  remain direct.
- New env var `KARS_AUDIT_DIR` (default
  `/var/log/kars/audit`, set to literal `"disabled"` to
  short-circuit in tests).
- JSONL failures degrade to warn-level logs — the audited request
  is never denied because the disk filled up.

Out of scope for 4a (queued for 4b / 4c):

- `kars audit tail` CLI subcommand → Slice 4b.
- Remote audit sinks (Azure Monitor, Loki, Storage) →
  Slice 4c.
- McpServer plural migration + per-server JWKS + namespaced
  tools → Slice 4d.

### Slice 2 DoD #6 — sub-agent parent-label inheritance

When a parent `KarsSandbox` spawns a sub-agent (via the router's
`/spawn` endpoint or via `handoff`), the spawned sub-agent now
inherits the parent's `metadata.labels` so operators can
`kubectl get karssandbox -l tier=prod` and see the parent and
every descendant in one shot — without walking the
`kars.azure.com/parent` annotation graph by hand. Closes
Slice 2 DoD #6.

What this PR adds:

- `inference-router/src/spawn/mod.rs`: new pure helper
  `inherit_parent_labels(&BTreeMap<String,String>) ->
  BTreeMap<String,String>` filters out kars-controlled label
  keys (`kars.azure.com/*` and `app.kubernetes.io/*`) before
  handing the parent's user labels through to the child. The
  filter is essential — re-stamping `kars.azure.com/parent`
  from the parent's own labels would lie about the child's
  lineage.
- New builder `build_sub_agent_crd_with_labels` takes
  `parent_labels: &BTreeMap<…>` and seeds the child's label map
  from `inherit_parent_labels(parent_labels)`. Spawn-tracking
  labels (`parent`, `spawned-by`, `predecessor`) are stamped
  *last*, so they always win on collision and the child's lineage
  cannot be spoofed by the parent's user labels.
- `create_sandbox()` now `api.get(parent_name).await`s the parent
  CR, extracts `metadata.labels`, and passes them to the new
  builder. Best-effort: if the fetch errors (RBAC, transient API
  hiccup), we log a warn and fall back to an empty map. Spawn
  always succeeds — inherited labels are operator quality-of-life,
  not a governance gate.
- 5 unit tests covering: filter behaviour (kars keys
  dropped), regular spawn inheritance, handoff-path inheritance
  (the alternate label-stamping branch in the same builder),
  collision precedence (spawn-tracking wins), and the
  empty-labels noop (pinning the exact label count so any future
  default label addition trips a test).

The old `build_sub_agent_crd` thin wrapper was removed entirely
— principles.md §5 forbids no-op scaffolding. Test call sites
now use `build_sub_agent_crd_with_labels(..., &BTreeMap::new())`
directly.

### Slice 2 DoD #7 — `inference_policy_digest` on every audit log emission

Every inference-path audit log emitted from the router now carries
`inference_policy_digest = <hex>` as a structured tracing field, so
forensics can map a denial / budget-reject / content-safety-floor
violation back to the exact `InferencePolicy` snapshot the router
was operating on at the time. Closes Slice 2 DoD #7.

What this PR adds:

- `routes/chat_completions.rs`: snapshot `InferencePolicy` moved
  above the AGT denial check (was below), so the AGT deny warn,
  the budget-exceeded warn, the perRequestTokens reject warn, the
  buffered `contentSafety` floor warn, the streaming `contentSafety`
  floor warn (digest cloned into the `move` closure), the
  post-response per-request-limit warn, and the output-policy deny
  warn all carry `inference_policy_digest` alongside `decision`
  and `gate` fields under `target: "inference.audit"`.
- `routes/inference.rs`: same treatment for `responses()`. Snapshot
  hoisted above the AGT denial branch; the new budget-exceeded
  audit warn (was previously silent — the handler returned 429
  without a tracing line) and the per-request "Responses API
  request" info line both carry the digest.
- No new dependency on `tracing-test`. The fields are emitted to
  every subscriber attached to the `inference.audit` target —
  asserted indirectly by the existing 784 router lib tests + 3
  failover walk integration tests staying green.

What this PR intentionally does not do:

- No change to the wire format of any handler response — only
  observability surface.
- No new structured-log subscriber config in the Helm chart. The
  `inference.audit` target is reachable from the default
  tracing-subscriber pipeline (env-filter `info,inference.audit=info`
  works out of the box); operators wanting to ship audit JSON to a
  separate sink can add a per-target layer in a follow-up slice.
- No change to the governance hash-chain `audit.log()` path —
  that's a separate audit surface (handoff routes only) and is
  already tamper-evident.

### Slice 3c.1 — Router-side auto-provision Foundry Memory Store on 404

When a `foundry.memory.{search,update}` MCP call hits a Foundry
Memory Store that does not exist yet, the router now auto-provisions
it transparently and retries the original call exactly once. This
closes Slice 3 DoD #2 ("Router auto-provisions on 404") and turns
the common "fresh KarsMemory CR, no store created yet" case from a
Degraded condition into a self-healing first request.

What this PR adds:

- `PlatformDispatcher::ensure_memory_store(&self, store_id) -> EnsureOutcome` —
  POSTs `/memory_stores` with the same body shape the openclaw runtime
  uses in `ensureMemoryStore` (kind `default`, chat_model from
  `OPENCLAW_MODEL` env default `gpt-4.1`, embedding_model
  `text-embedding-3-small`, full options block enabled).
- `EnsureOutcome { Ready, AuthFailed(u16), Failed }` — internal enum
  pinning the three observable provisioning outcomes.
- `memory()` 404 branch restructured: on `Some(404)`,
  - `Ready` (2xx or 409 idempotent-exists) → retry original call;
    on non-404 retry, return that envelope and do not record any
    error on `PolicyKind::Memory`.
  - `AuthFailed(401|403)` → record `AuthMisconfigured:` against the
    POST `/memory_stores` path (controller pre-scan elevates
    `Degraded=True / reason=AuthMisconfigured`).
  - `Failed` (transport, 5xx, other 4xx) → fall through to existing
    `MemoryStoreMissing:` record path so the operator still gets a
    signal.

Five new tests in `mcp/platform.rs::tests` cover: 404 → 201 → retry
success, 404 → 409 → retry success, 404 → 403 → AuthMisconfigured,
404 → 500 → MemoryStoreMissing fallthrough, and an initial 200
skipping the ensure path entirely. Total router lib tests: 784 (+5).

The wire contract back to the controller is unchanged: same prefix
strings (`AuthMisconfigured:`, `MemoryStoreMissing:`) on the same
`PolicyKind::Memory` entry. The `kars_memory_reconciler` pre-scan
keeps working without modification. The new path is **transparent**
— successful auto-provision leaves no trail on the CRD, which is
the correct surface (the store now exists; nothing for the operator
to fix).

### Slice 2-/3-hot-reload — InferencePolicy + KarsMemory loaders watch their mount dirs

Closes the long-running gap where the InferencePolicy
(`inference_policy_loader::load_and_install`) and KarsMemory
(`memory_binding_loader::load_and_install`) loaders were one-shot at
router startup. After the initial load, the file on disk could change
(operator `kubectl edit`s the CR, controller recompiles and rewrites
the ConfigMap, kubelet refreshes the projected mount) and the router
would happily keep echoing the **first** digest forever — the
controller-side `/internal/policy-status` echo loop would never close
`Compiled → Ready` for any change after the first reconcile.

What this PR adds:

- `inference_policy_loader::spawn_inference_policy_watcher(dir, registry, handle)` —
  background `tokio` task that polls `dir`'s max-mtime every
  `INFERENCE_POLICY_WATCH_INTERVAL` seconds (default 5s) and re-invokes
  `load_and_install` whenever a change is detected.
- `memory_binding_loader::spawn_memory_binding_watcher(dir, registry, handle)` —
  same shape; env knob `MEMORY_BINDING_WATCH_INTERVAL`. Closes
  **Slice 3 DoD #4** ("kubectl edit rotates the digest; router
  reloads within 5s") explicitly; **Slice 2 DoD #1** ("`Ready` after
  router echo") implicitly (the echo loop now actually closes on
  every change, not just the first).
- `load_and_install` semantics tightened in both loaders:
  - `Loaded` → handle overwritten with new value (unchanged).
  - `NoBinding` / `NoPolicy` → handle **cleared**. Removing
    `spec.memoryRef` / `spec.inferenceRef` from a `KarsSandbox` now
    actually unbinds the in-memory state on the next tick (instead
    of the router pretending the policy is still in effect until the
    pod restarts).
  - `Error` → handle **left intact**. A transient parse error during
    a partial mount update must not knock the data plane offline; the
    registry already captured the error so the echo loop notices the
    digest is stale.
- Both watchers wired in `main.rs` after `governance::spawn_policy_watcher`.
  Best-effort: missing directory is fine (mount may appear later when
  the operator adds the CR reference).
- 5 new memory_binding_loader unit tests (clear-on-NoBinding,
  preserve-prior-on-Error, two `dir_max_mtime` shape tests, and a
  full watcher integration test that crank-runs the watcher with a
  1s interval, mutates the file, and asserts the digest in the
  handle rolls forward).
- 779 router lib tests (+5 — the new mem-binding tests; the
  inference_policy_loader changes are exercised by the same
  watcher pattern and tested at integration level via the
  policy-status echo route).

No CR shape change. No new env vars required for production (5s
default ticks at exactly the Slice 3 DoD SLO). Other watchers
(`Governance::spawn_policy_watcher`) untouched.

### Slice 3b.5 — `MemoryStoreMissing` Degraded condition for KarsMemory

When the upstream Foundry Memory Store returns HTTP 404 on a
`foundry.memory.{search,update}` call — the bound store does not
exist on the Foundry account yet — the controller now elevates the
KarsMemory status to `Degraded=True / reason=MemoryStoreMissing /
Ready=False`. Today the openclaw runtime auto-creates stores lazily
on first sync via `ensureMemoryStore`, but until that fires any
direct router-side `foundry.memory.*` call against a fresh
KarsMemory will 404, and operators need to know. Slice 3c.1 will
ship router-side auto-provision at binding install, retiring this
surface.

- New reason constant `reason::MEMORY_STORE_MISSING` + shared wire
  prefix `MEMORY_STORE_MISSING_PREFIX = "MemoryStoreMissing:"` in
  `controller/src/status/conditions.rs`. Lives next to the Slice
  3b.4 `AuthMisconfigured` siblings.
- `kars_memory_reconciler` factors the auth-misconfigured detector
  and the new missing-store detector through a shared
  `first_prefixed_memory_error` helper. Both pre-scan
  `find_last_error("Memory")` for the prefix and emit a
  deterministic `"<sandbox>: <error>"` message with multi-hit tail.
- Precedence in the reconcile pre-scan: `AuthMisconfigured` first,
  `MemoryStoreMissing` second. RBAC dominates — if we can't read
  the store, a 404 is not trustworthy as a "missing" signal.
- Router-side producer in `inference-router/src/mcp/platform.rs::memory()`:
  on `Some(404)` from the upstream, records
  `MemoryStoreMissing:` prefixed `last_error` against
  `PolicyKind::Memory`. 5xx/429 remain unrecorded (transient).
  `record_error` preserves the prior digest as before.
- 6 new controller tests (5 detector + 1 build_conditions) and 3
  new router wiremock tests covering the 404 producer hook and the
  no-handle legacy path. Controller 549 (+6), router lib 774 (+3).

### Slice 3b.4-producer — router records `AuthMisconfigured:` on Foundry Memory Store 401/403

Closes the wire contract opened in Slice 3b.4. The inference router's
`foundry.memory.{search,update}` MCP tool now records an
`AuthMisconfigured:` prefixed `last_error` on the `Memory` policy
kind when the upstream Foundry Memory Store returns HTTP 401 or 403.
The controller's Slice 3b.4 consumer-side scan then elevates the
KarsMemory status to `Degraded=True / AuthMisconfigured`.

- `PlatformDispatcher` gains an optional
  `policy_status: Arc<PolicyStatusRegistry>` handle wired via a new
  `with_policy_status` builder. When absent (e.g. legacy unit tests),
  the producer hook is a silent no-op — additive only.
- `post_json` and `envelope` are now thin wrappers over new
  `*_with_status` variants that return `(Option<u16>, ToolCallOutput)`.
  `None` status means a transport error (DNS/TCP/TLS/serialise) that
  cannot be classified as auth.
- Only HTTP 401 and 403 trigger the recording. 5xx and 429 are
  transient and would over-promote a brief outage to a hard Degraded;
  they remain unrecorded.
- `PolicyStatusRegistry::record_error` already preserves the prior
  entry's `digest` (only `last_error` updates), so the producer hook
  does not wipe the `Memory` digest the controller is comparing
  against in `decide_enforcement_state`. The controller's pre-scan
  elevates `Degraded` before checking enforcement state, so a digest
  match (Confirmed) is correctly overridden.
- `McpRouteState::platform` now takes
  `(memory_binding, policy_status)` and `build_platform_mcp_router`
  threads the registry through from `main.rs`.
- 5 new wiremock tests in `mcp/platform.rs` cover the 403/401/500/200
  matrix and the legacy no-handle path. 771 router lib tests
  (was 766).

### Slice 3b.4 — `AuthMisconfigured` Degraded condition for KarsMemory

When a referencing sandbox's router reports an upstream authentication
failure on the compiled KarsMemory binding (today: Foundry Memory Store
returning 403 on `foundry.memory.{search,update}` because the
project MI is missing `Azure AI User` on the resource group — see the
`kars-deployment` skill notes), the controller now elevates the
status to `Degraded=True / reason=AuthMisconfigured / Ready=False`
instead of folding it into a generic
`Awaiting / AwaitingRouterEnforcement` message. Auth misconfigs are
not transient digest gaps; operators need a clear pointer at RBAC.

- New reason constant `reason::AUTH_MISCONFIGURED` and shared
  wire-prefix `conditions::AUTH_MISCONFIGURED_PREFIX = "AuthMisconfigured:"`
  in `controller/src/status/conditions.rs`. The prefix is the
  producer↔consumer wire contract: routers prepend it to
  `PolicyStatusRegistry::record_error` messages on the `Memory`
  policy kind, the controller scans for it on the
  `/internal/policy-status` echo.
- `kars_memory_reconciler::first_auth_misconfigured_message` is a
  pure helper over `&[(String, Result<PolicyStatusResponse,
  ConfirmError>)]` that scans **before** `decide_enforcement_state`
  collapses per-sandbox structure into the aggregated Awaiting
  message. Returns a deterministic `"<sandbox>: <error>"` (with a
  trailing `(+N more sandbox(es) affected)` when multiple). Skips
  unrelated `last_error` strings and other policy kinds.
- Pre-scan runs in `reconcile` after `poll_referencing_sandboxes`;
  on hit, `degraded = Some((reason::AUTH_MISCONFIGURED, msg))` and
  the enforcement state short-circuits to `NotApplicable`, which
  flows naturally through the existing `build_conditions` degraded
  branch (Ready=False, Degraded=True, Progressing=False/Failed).
- Controller-side only — the router-side producer (emitting the
  `AuthMisconfigured:` prefix from the Foundry 403 path in
  `mcp/platform.rs::post_json`) is a future slice. The contract is
  pinned now so both sides land additively when the producer ships.
- 5 new reconciler unit tests: detector returns `None` on clean polls,
  ignores non-prefixed errors, ignores other policy kinds, returns the
  first-match with multi-hit annotation, and skips failed polls. Plus
  a `build_conditions` test asserting the final condition shape.

Verified: 543 controller tests pass (+5 from 538 prior), clippy
`-D warnings` clean across workspace, fmt clean.

### Slice 3b.3 — `foundry.memory` MCP tool reads KarsMemory binding

The first **real consumer** of the Slice 3a KarsMemory binding: when
a sandbox attaches a `KarsMemory` via `spec.memoryRef`, the compiled
binding's `store_name` now wins over the chart-fed
`FOUNDRY_MEMORY_STORE_ID` env on every `foundry.memory.{search,update}`
call. CRD is the source of truth; env stays as the backward-compatible
fallback for sandboxes without `spec.memoryRef`.

- `PlatformDispatcher` gains an optional
  `memory_binding: LoadedMemoryBindingHandle` field +
  `with_memory_binding(handle)` builder +
  `effective_memory_store_id()` resolver. `foundry.memory` calls
  switched from `self.memory_store_id` direct to the resolver.
- Resolver precedence: binding loaded with non-empty `store_name` →
  use binding; otherwise (no handle, no binding loaded, empty/whitespace
  `store_name`) → fall back to env-fed `memory_store_id`. Other 8
  Foundry tools are unaffected.
- `McpRouteState::platform(memory_binding)` and the
  `build_platform_mcp_router` helper in `main.rs` now thread the
  handle from `AppState.memory_binding` (clone before `with_state`)
  into the dispatcher. The handle is the same `Arc<RwLock<…>>` the
  Slice 3a loader writes into, so a controller-driven re-mirror
  flips routing on the very next request without restarting the
  dispatcher.
- Three new dispatcher tests:
  `memory_binding_store_name_overrides_env_store_id`,
  `memory_empty_binding_store_name_falls_back_to_env`,
  `memory_without_binding_handle_uses_env_store_id`. All against
  `wiremock`. Lib tests now 766 (+3 above Slice 3b.2 baseline 763).

No CRD/Helm/controller change. Pure router-side consumer of the
binding contract Slice 3a published.

### Slice 3b.2 — KarsMemory no-inherit invariant for sub-agent spawn

Pins the design rule that KarsMemory bindings are scoped to the agent
that declared them: a parent's `spec.memoryRef` MUST NOT propagate
onto sub-agents created via `inference-router/src/spawn` (regular
spawn or handoff). Today this holds by construction — `SpawnRequest`
has no `memory_ref` field and `build_sub_agent_crd` writes no
`spec.memoryRef` key — but it was an implicit invariant. This slice
makes it explicit:

- Doc comment above `build_sub_agent_crd` calls out the no-inherit
  rule and points at the test that enforces it.
- New test `sub_agent_crd_never_inherits_memory_ref` exercises both
  the regular spawn path and the handoff path and asserts that
  `spec.memoryRef` and `spec.governance.memoryRef` are absent on the
  built CRD. A future field addition can't silently break the
  invariant.

No producer/consumer behaviour change. Pure invariant-pinning slice.

### Slice 3b.1 — KarsMemory operator UX (inspect CLI + Headlamp panel)

Operator-facing surface for the §3 echo loop closed in Slice 3a. The
producer-side facts (`compiledDigest`, `loadedDigest`, `Ready` reason)
now light up where operators already look:

* `kars inspect <sandbox>` — the `Memory` wire kind now maps to
  the user-facing display label `KarsMemory` (was the stale planning
  name `MemoryStore`). The tree groups Memory entries under their own
  header next to `ToolPolicy` and `InferencePolicy`.
* Headlamp plugin `RouterPolicyStatusPanel` — now renders for
  `karsmemories` (in addition to `toolpolicies` + `inferencepolicies`),
  surfacing the compiled/loaded digest pair and the `Ready` reason
  chip. Zero new API traffic — pure read of fields the controller
  already writes in Slice 3a.

### Slice 3a — KarsMemory router-echo

Closes principles.md §3 ("Ready ⇔ router echo") for the third CRD
(after ToolPolicy in 1c and InferencePolicy in 2a). Same shape: the
controller compiles the binding to a ConfigMap, mirrors it into each
referencing sandbox namespace, mounts it onto the inference-router at
`/etc/kars/memory/binding.json`, and only promotes
`phase=Compiled → Ready` once every router echoes the matching digest
via `GET /internal/policy-status`. Digest-echo only — Foundry Memory
Store auto-provision + AuthMisconfigured + no-inherit + signed
`bundleRef` are deferred to Slice 3b/3c.

**Controller (`kars-controller`)**

* `crd.rs` — new `spec.memoryRef: Option<LocalObjectRef>` on
  `KarsSandboxSpec`; sibling reference, same-namespace only.
* `kars_memory_compile.rs` — new `MEMORY_BINDING_FILENAME = "binding.json"`
  + `canonical_bytes_for_digest` + `kars_memory_digest` (length-prefixed
  sha256 matching the router byte-for-byte; cross-validated by golden
  vectors). The ConfigMap data key is `binding.json` and the bytes are
  exactly what the digest covers.
* `kars_memory.rs` — `KarsMemoryStatus` gains `compiledDigest` and
  `loadedDigest` (`Option<String>`). The former is the digest the
  controller published; the latter is what the router last echoed —
  populated only in the `Confirmed` branch.
* `kars_memory_reconciler.rs` — full rewrite around the
  `RouterEnforcementState` enum (`NotApplicable`, `NoSandboxesReferencing`,
  `Awaiting`, `Confirmed`). `decide_enforcement_state(&compiled, "Memory", &results)`
  drives phase + conditions; `Compiled→Ready` only fires on `Confirmed`.
  ConfigMap write stamps annotation `kars.azure.com/claw-memory-digest`.
  `PolicyNotEnforced` Warning event now fires only while truly awaiting
  (stops the moment confirmed — no more eternal noise; matches Slice 1c
  honesty bar). 8 new unit tests.
* `reconciler/mod.rs` — new KarsMemory mirror+mount block after the
  InferencePolicy block, gated by `spec.memoryRef`. Mirrors the compiled
  ConfigMap into the sandbox namespace, mounts onto the
  `inference-router` container at `paths::MEMORY_BINDING_DIR`, sets env
  `MEMORY_BINDING_DIR`. Fail-open at mount layer (mount is optional).
* `reconciler/governance_mounts.rs::paths` — new `MEMORY_BINDING_DIR = "/etc/kars/memory"`
  constant (matches router default).

**Router (`inference-router`)**

* `policy_status.rs` — new `PolicyKind::Memory` variant
  (`as_str() = "Memory"`).
* `memory_binding_loader.rs` (new, ~340 lines) — mirror of
  `inference_policy_loader.rs` stripped to digest-echo. Reads
  `/etc/kars/memory/binding.json`, parses optional `storeName` +
  `scope`, registers digest under `PolicyKind::Memory`. Hot-reload via
  the existing 5-second mtime poller. 11 unit tests (tempfile fixtures
  + golden-vector cross-validation against the controller's
  `kars_memory_digest`).
* `routes/mod.rs` — `AppState.memory_binding: LoadedMemoryBindingHandle`
  field; loader installed at startup right after the InferencePolicy
  loader.

**Helm**

* `crd-karsmemory.yaml` regenerated to include the new
  `compiledDigest` + `loadedDigest` status fields.
* `crd.yaml` (hand-maintained) — added `spec.memoryRef` schema with
  same-namespace CEL validation matching `spec.inferenceRef`.

**Tests**

* 8 new controller unit tests (build_conditions truth table, error
  classification, RFC3339, field manager).
* 11 new router unit tests (loader happy path, missing file, malformed
  JSON, byte-identical digest cross-validation with controller).
* 2 new integration tests in `tests/policy_status_endpoint.rs`
  exercising the `PolicyKind::Memory` variant end-to-end through the
  axum stack.
* 14 helm_drift tests green (including the new `compiledDigest` /
  `loadedDigest` shapes).

**Deferred to Slice 3b/3c** (per principles.md §5):

* Foundry Memory Store auto-provision on first reconcile.
* `AuthMisconfigured` condition for 403 from Memory Store (the
  project-MI vs AI-Services-MI dance documented in the repo skill).
* Sub-agent no-inherit rule (memory bindings must not flow through
  `handoff` spawn).
* Signed `bundleRef` path (needs the Slice 1c signing infra
  generalised).
* MCP `foundry.memory.*` tool rewire from env-fed
  `FOUNDRY_MEMORY_STORE_ID` to per-policy lookup.
* `kars inspect` panel + Headlamp UI panel for KarsMemory (mirrors
  Slice 1d / 1d.2 for ToolPolicy + InferencePolicy).

### Slice 2d.2 — health-aware `modelPreference.fallback[]` failover

Slice 2d.1 added the single-shot deployment override. Slice 2d.2 closes
the loop: when the primary deployment returns 5xx / 429, the router now
walks `policy.modelPreference.fallback[]` in order, skipping deployments
already marked unhealthy, and returns the first 2xx response. All
within the same Foundry/AOAI client at process start — same-provider,
deployment-swap only. Cross-provider failover is intentionally
deferred (one inference provider per process today).

**Router (`inference-router`)**

* `deployment_health.rs` (new) — `DeploymentHealthRegistry` with
  per-deployment atomic streak counters. 3-strike default with a 60s
  window: three consecutive failures within 60s mark a deployment
  unhealthy; a single success resets. Sticky `first_failure_at_ms`
  anchor + saturating `u8` increment keep the streak well-defined
  under sustained outages. `RwLock<HashMap>` read path + `Arc<DeploymentHealth>`
  with atomics — no `dashmap` dep.
* `failover.rs` (new) — `forward_with_failover` walker. Builds the
  candidate list (`primary, fallback[…], upstream-default`, dedup,
  empty-skip, always non-empty), tries each in order, calls
  `proxy::forward` per attempt, records success/failure into the
  registry. Returns the first non-retry-worthy result (2xx, 4xx
  non-429, or transport error after all candidates exhausted).
  When every candidate is currently marked unhealthy, the walker
  punches through with the first one anyway so the agent receives a
  real upstream response rather than a synthetic 503.
* `routes/inference.rs` (Responses handler) and
  `routes/chat_completions.rs` (buffered branch) — refactored to call
  `forward_with_failover` instead of the Slice 2d.1
  `apply_model_preference_override` + `proxy::forward` pair. Streaming
  + anthropic_messages + embeddings + images_generations remain on the
  single-shot override (failover for streaming requires status-gated
  retry before first SSE byte — deferred to Slice 2d.3).
* `routes/mod.rs` — new `AppState.deployment_health: Arc<DeploymentHealthRegistry>`
  field, single instance per process.
* `routes/internal.rs` — `GET /internal/policy-status` response gains
  an additive `deployment_health: Vec<DeploymentHealthSnapshot>` field
  (additive within `schema_version: 1`; clients ignoring it work
  unchanged). Lets the controller, `kars inspect`, and the
  Headlamp panel see fallback activity without scraping request logs.
* Audit logging: a single `tracing::warn!` per failover transition
  (`from`, `to`, `status`, `digest`, `sandbox`) keeps activity visible
  in router stdout without flooding on healthy hot paths.

**Tests**

* `deployment_health.rs` — 9 unit tests (unknown / below-threshold /
  threshold / recovery / window-expiry / isolation / saturation /
  anchor-stickiness / snapshot).
* `failover.rs` — 9 unit tests covering the 5xx/429 classifier and
  candidate-list construction (dedup, empty-skip, primary-first
  ordering, fallback safety net).
* `tests/failover_walk.rs` (new) — 3 integration tests with a branching
  axum upstream that dispatches on the `model` field per request:
  primary-503-falls-through-to-fallback-200; pre-unhealthy primary is
  skipped; all-unhealthy still punches through.
* `tests/policy_status_endpoint.rs` — 2 new tests assert the
  `deployment_health` field surfaces correctly (populated + empty).
* `tests/agt_governance_integration.rs`, `tests/egress_blocked_endpoint.rs`,
  `tests/policy_status_endpoint.rs` — `AppState` initializers gain the
  new `deployment_health` field.

**Producer→consumer wire (principles.md §3)**

Slice 2a's `InferencePolicy` digest already covers the
`modelPreference` block byte-for-byte, so the existing
Compiled → Ready echo gate remains the authoritative correctness
signal. Slice 2d.2 only *adds* runtime health snapshots to the response
envelope — the digest contract is untouched.

**Deferred (Slice 2d.3 candidate)**

* Streaming + anthropic_messages failover. Needs status-gated retry
  before the first SSE byte hits the wire; non-trivial in the current
  `forward_stream` shape.
* Cross-provider client registry (one Foundry + one AOAI client at
  process start today). Out of scope until a real consumer requests it.

---

### Slice 1e §2 — remove bundled `AGT_POLICY_PROFILE` env-var fallback

Phase 2 of Slice 1e closes the deprecation window opened in phase 1 and
makes `ToolPolicy.spec.agtProfile.inline` the *only* AGT policy source.
With no live deployments yet, no soft-fail window is needed — missing
inline now degrades the reconcile with `SpecInvalid`.

**Controller**

* `reconciler/mod.rs` — drop the bundled-profile fallback. If a
  resolved ToolPolicy lacks `spec.agtProfile.inline`, the sandbox is
  marked `Degraded / SpecInvalid` (was previously a soft warning that
  fell back to a profile bundled into the sandbox image).
* `reconciler/mod.rs` — stop pushing `AGT_POLICY_PROFILE` into the
  sandbox env at the two former mount points.
* `status/conditions.rs` — remove `TYPE_BUNDLED_PROFILE_IN_USE`
  condition type, `BUNDLED_PROFILE_FALLBACK` reason, and the two
  associated unit tests. The condition is no longer reachable.
* `mesh_peer/offload.rs` — embed the offload-tier profile at compile
  time via `include_str!("../../../cli/profiles/agt/kars-offload.yaml")`
  and inline it into the auto-minted ToolPolicy when honouring a
  cross-tenant offload request. One source of truth shared with the
  CLI; no duplication.
* `crd.rs`, `tool_policy.rs` — rustdoc refreshed: ConfigMap name suffix
  `toolpolicy-<name>-profile`, AGT reads only from the mount, legacy
  env-var path documented as removed.

**Sandbox image**

* `entrypoint.sh` — collapse the AGT_POLICY_DIR resolution block to the
  happy-path-only mount check at `/etc/agt/policies/agt-profile.yaml`;
  remove the `AGT_POLICY_PROFILE` elif branch entirely.
* `Dockerfile` (sandbox + controller) — drop the `COPY cli/policies/`
  step; bundled profiles are no longer baked into images.

**CLI**

* `cli/policies/` moved to `cli/profiles/agt/` to match the existing
  `cli/profiles/seccomp/` layout; covered by the existing
  `cp -r profiles dist/profiles` build step.
* `refs.ts` — new `loadAgtProfile(profile)` helper resolves
  `kars-<profile>.yaml` from either the `dist/` or `src/` profile
  directory (depending on how the CLI is invoked). Falls back to
  `default` on unknown profile names with a console warning; throws a
  clear error if the assets directory is missing entirely.
* `refs.ts::buildToolPolicy`, `commands/handoff.ts`, and
  `migrate/from_kagent.ts` — every CLI-minted ToolPolicy now populates
  `spec.agtProfile.inline` via `loadAgtProfile()`. The
  `kars.azure.com/profile` annotation is written unconditionally.
* `tests/e2e-manual/scenarios/cross_runtime_mesh.sh` and
  `tests/e2e-manual/scenarios/agt_mesh.sh` — ToolPolicy heredocs gained
  a minimal allow-all `agtProfile.inline` so they remain reconcilable
  post-phase-2 (those scenarios exercise mesh wire-up, not per-tool
  governance).

**Helm**

* `crd-toolpolicy.yaml` regenerated from the updated rustdoc via the
  `DUMP_TOOLPOLICY_CRD_YAML=1` workflow documented at the top of the
  file. `helm_drift::tests::helm_toolpolicy_crd_matches_rust_schema`
  is back to green.
* `crd.yaml` (KarsSandbox — hand-maintained, no drift check) prose
  updated for `toolPolicyRef` to drop the stale `AGT_POLICY_PROFILE`
  mention.

**Behavioural surface**

* No live deployments → no soft-fail / `Compiled-but-not-Ready` window
  was needed. Hard-fail on missing inline keeps the policy-point story
  honest: every sandbox either has an explicit policy or doesn't run.
* Sub-agent spawn is unaffected — `inference-router/src/spawn/mod.rs`
  references the parent's ToolPolicy by name (`{parent}-toolpolicy`)
  rather than minting a new CR, so children inherit the parent's
  profile automatically.

### Slice 5 §7 — docs reframe: router is the policy point, NetworkPolicy + egress-guard are safety nets

Closes one of the eight Slice 5 sub-items (the only one in that slice
that can ship as a no-code-change PR). Reframes user-facing
documentation so the conceptual model matches what the code actually
does:

* **Policy point** = `inference-router` — every byte that leaves the
  pod is matched against the egress allowlist by the router.
* **Safety nets** = the K8s `NetworkPolicy` generated per sandbox
  and the `egress-guard` iptables init container. They limit blast
  radius if the router process is bypassed or compromised. They do
  not *decide* what is allowed.

Files reframed:

* `README.md` — ASCII diagram caption, "no network of its own"
  paragraph, dev-vs-prod isolation table row.
* `docs/architecture.md` — prod-mode bullet list under
  "Pod shape" + "Isolation"; the data-path-of-one-external-call
  numbered list.
* `docs/egress-proxy.md` — "two enforcement points" → "one
  enforcement point + one safety net"; "Layer 1 (kernel)" and
  "Layer 2 (application)" relabelled "Layer 1 (safety net)" and
  "Layer 2 (the policy point)" with admonitions.

Aligns with the framing already locked in
`docs/internal/crd-well-oiled-machine/principles.md` §7 (the rest of
Slice 5 — `EgressApproval` CRD, `BlockedBuffer` surfacing CLI/plugin,
mode unification — remains queued; each needs its own producer→
consumer loop and doesn't fit a single overnight PR).

### Slice 1e (phase 1) — `BundledProfileInUse` deprecation condition

Surfaces the deprecated bundled `AGT_POLICY_PROFILE` env-var
fallback as a Kubernetes status condition on `KarsSandbox` CRs, so
operators see it in `kubectl describe` / Headlamp / dashboards
rather than only as a one-line warning buried in entrypoint logs.

**Detection logic** (controller): `governance.enabled=true`,
`toolPolicyRef` resolves, but the referenced `ToolPolicy` has no
`spec.agtProfile.inline` (or it's whitespace-only). That sandbox
runs off `/opt/kars-plugin/policies/kars-<profile>.yaml`
baked into the image — exactly the path Slice 1e phase 2 will
remove.

**Wire contract:**

* `Type: BundledProfileInUse`
* `Status: True`
* `Reason: BundledProfileFallback`
* `Message: ToolPolicy lacks spec.agtProfile.inline; sandbox is
  using the deprecated bundled AGT profile path (…). Migrate to
  ToolPolicy.spec.agtProfile.inline before the bundled path is
  removed.`

When the operator adds `agtProfile.inline` to the ToolPolicy, the
condition is **dropped** on the next reconcile rather than stamped
`False` — dashboards don't accumulate stale-but-resolved
deprecation noise (mirrors the §3 "only stamp Suspended=False if
ever suspended" pattern).

Phase 2 (actual fallback removal) is deferred: existing sandboxes
without `agtProfile.inline` still function. This phase only adds
the visibility surface so operators can drive migration on their
own schedule.

### Slice 1d.2 — Headlamp "Router enforcement" panel

Companion to Slice 1d's CLI. Every ToolPolicy / InferencePolicy
detail page in the Headlamp dashboard now carries a **Router
enforcement (data-plane echo)** SectionBox that surfaces, in one
glance, whether the policy is live in the data plane or merely
compiled:

* **Compiled digest** — the bytes the controller wrote.
* **Loaded digest** — the bytes the router echoed back (only present
  once §3 echo confirms).
* **Echo** — `✓ matches` / `≠ mismatched` / `(awaiting)`.
* **Confirmation** — the `Ready` condition's reason rendered as a
  colored chip: `RouterEnforcing` (green), `NoSandboxesReferencing`
  (neutral), `AwaitingRouterEnforcement` (amber), anything else
  (red).

Pure read of `status.compiledDigest` / `status.agtProfileDigest` /
`status.loadedDigest` / `status.conditions` — fields the controller
already writes. **Zero new API traffic, no kube-apiserver service
proxy, no admin-token plumbing in the operator browser.** Mirrors
the data the `kars inspect <sandbox>` CLI surfaces, but on the
producer side rather than the consumer side, so an operator can
diagnose a Compiled-stuck-at-amber CR without leaving the dashboard.

Defensive defaults: unknown phase or condition reason renders as
amber/warning rather than success. Unknown digest format passes
through unchanged (no slicing crash on non-sha256 algorithms).

### Slice 1d — `kars inspect <sandbox>` CLI

Operator-facing data-plane view of the policy CRDs a sandbox's
router is actually enforcing. Hits the router's
`/internal/policy-status` endpoint (Slice 1a) over a `kubectl exec`
in-pod curl tunnel — **no `kubectl port-forward` lifecycle**, so the
command never collides with another agent already bound to 18789
or any other local port.

Three operator pain points solved at once:

* **No port collisions.** Single-shot `kubectl exec` to the
  `openclaw` container, curls `127.0.0.1:8443` over loopback, exits.
  No background tunnel, no port-forward retries.
* **Admin token never crosses argv.** The token is resolved either
  from the `router-admin-token` Secret (fast path, same pattern as
  `kars handoff`'s `getAksAdminToken`) or — when RBAC blocks
  the secret read — from the `/etc/kars/secrets/admin-token`
  file inside the pod. It then flows to the in-pod curl on **stdin**
  (`read -r KARS_ADMIN_TOKEN <&0`), never `ps`-visible.
* **Latency-free.** Zero new server-side work — every byte the
  command renders was already produced by the router's
  `PolicyStatusRegistry` snapshot. The CLI is a pure consumer.

Default render is a grouped tree: one section per policy kind
(`AGT profile`, `InferencePolicy`, `ToolPolicy`, …), each row showing
the source file basename, the 12-hex truncated sha256 digest, and
the relative load age (`5m ago`, `3h ago`, never-loaded marker for
the loader's `UNIX_EPOCH` sentinel). `--json` emits the raw
schema-version-1 envelope for scripting + JQ.

The Headlamp plugin panel — the second deliverable in the Slice 1d
spec — is deferred to Slice 1d.2; the CLI alone is independently
shippable and the panel can land against the same wire contract
without a second round-trip.

### Slice 2d.1 — InferencePolicy `modelPreference.primary.deployment` deployment override

First wire of `modelPreference` end-to-end. When an `InferencePolicy`
sets `modelPreference.primary.deployment`, every chat-completions /
responses / anthropic-messages forwarder now overrides the
env-driven default deployment with the policy-declared deployment
before reaching out to the upstream. Operators can pin a sandbox to
e.g. `gpt-5.4-eu` purely through the CR without touching helm
values.

Latency: the override is applied off the same `InferencePolicySnapshot`
the Slice 2c handlers already take once per request — zero extra
lock acquisitions, single-byte `String` clone when (and only when)
the deployment actually changes.

**Slice 2d.1 deliberately ignores `primary.provider`.** Cross-provider
routing (`azure-openai` → `anthropic` → `bedrock` failover) requires
a per-provider client registry the router doesn't carry today;
Slice 2d.2 will pick it up. Until then `primary.provider` is
informational-only — the override always flows through the existing
Foundry / Azure-OpenAI / Copilot endpoint resolved at process start.

**`fallback[]` is captured but not yet consumed.** Slice 2d.2 will
add health-aware primary → fallback failover (60s TTL health cache,
mark unhealthy after 3 consecutive 5xx/429); 2d.1 only honours the
primary so we ship a real bytes-move slice without dragging in
multi-week infrastructure.

Defence-in-depth:

* Empty-string `primary.deployment` ⇒ no-op (even though the
  controller schema rejects it).
* Same-deployment override ⇒ no-op + no audit-log spam.
* Embeddings (body-driven model) and images-generations (path-driven
  deployment) deliberately skip the override — the caller already
  chose a concrete model in those flows.
* Audit log: `tracing::info!(... from = ..., to = ..., provider, digest, "InferencePolicy modelPreference: overriding deployment")`
  fires exactly once per effective override per request.

Controller untouched — Slice 2a's digest already hashed the
`modelPreference` bytes byte-for-byte, so the §3 echo loop
(Compiled → Ready on router-confirmed digest) is already
authoritative; no schema or reconciler change required.

### Slice 2c — InferencePolicy `contentSafety` floors + `requirePromptShields` fail-closed

Third axis of `InferencePolicy` now actually enforced. The router
now compares every Foundry-reported severity (`hate`, `selfHarm`,
`sexual`, `violence`) against the per-policy ceiling and returns
`403 content_policy_violation` with the distinct code
`inference_policy_content_safety_exceeded` when **any** category
exceeds its floor. When `requirePromptShields: true` is set, the
router **fail-closes** with code `inference_policy_prompt_shields_required`
on any response that ships without prompt-filter annotations —
catching deployments that have silently lost their shield config.

Both the buffered (non-streaming) and streaming branches of
`chat/completions` enforce identical decisions: a streamed first
chunk containing a violating `prompt_filter_results` block is
rewritten into a single SSE `error` frame followed by `data: [DONE]`,
and every subsequent chunk is swallowed. That parity prevents
attackers from probing `stream=true` vs `stream=false` to pick the
laxer evaluation path.

**Latency optimisation** (carried out alongside the new axis):
the chat / inference / anthropic handlers previously took up to
**three** `RwLock::read().await`s per request to pull
daily/monthly limits, `perRequestTokens`, and the content-safety
floor independently. Slice 2c consolidates those into a single
`InferencePolicySnapshot` taken once at the top of each handler;
all downstream branches (budget gate, perRequest gate, streaming
floor closure, post-response floor enforcement) read from the
local struct. The snapshot is `<200` bytes (4 × `Option<u64>` +
4 × `Option<SeverityLevel>` + `bool` + small `String` digest) and
all-`Copy` / trivially-`Clone`, so handler-internal use is
allocation-free.

**Router:**
- `inference-router/src/safety.rs` — new types + enforcement
  (~270 LOC + 11 unit tests + 1 proptest):
  - `SeverityLevel { Safe, Low, Medium, High }` with strict
    ordering (`Safe < Low < Medium < High`) and case-insensitive
    parsing (controller emits PascalCase `"Medium"`, Foundry emits
    lowercase `"medium"` — both accepted; unknown strings drop to
    `None` for defence-in-depth as Azure extends the ladder).
  - `ContentSafetyFloor { hate, self_harm, sexual, violence:
    Option<SeverityLevel>, require_prompt_shields: bool }` parsed
    from compiled JSON via `from_compiled_json`; `is_active()`
    short-circuits the hot path when no ceilings are configured.
  - `FloorViolation::{ SeverityExceeded { category, observed, floor },
    PromptShieldsMissing }` with stable `code()` strings.
  - `enforce_floor(body_json, &floor) -> Option<FloorViolation>`
    walks both the 200-shape (`prompt_filter_results[].
    content_filter_results.<category>.severity`) and the 400-shape
    (`error.innererror.content_filter_result.<category>.severity`)
    in a single pass with deterministic category order
    `hate → self_harm → sexual → violence`. Identical 400/200
    handling means attackers cannot trigger 400s to bypass the
    floor.
  - `first_data_line_violation(chunk_text, &floor)` — streaming
    counterpart that strips `data: ` prefixes, skips `[DONE]`,
    parses each line as JSON, and delegates to `enforce_floor`.
    Cross-validated with `enforce_floor_parity` test so streaming
    and buffered branches always agree.
- `inference-router/src/inference_policy_loader.rs`:
  - `LoadedInferencePolicy` gains `content_safety: ContentSafetyFloor`
    parsed from `spec.contentSafety`. Digest layout unchanged — the
    controller already hashed the whole compiled policy in Slice 2a,
    so existing digests stay byte-stable.
  - New `InferencePolicySnapshot` struct + `current_snapshot(handle)`
    helper that returns every enforcement axis under **one** read
    lock. Replaces the per-axis `current_daily_monthly_limits` /
    `current_content_safety_floor` helpers removed in this slice.
- `routes/chat_completions.rs`:
  - Both the non-streaming and streaming branches take **one**
    snapshot at the top of the handler and reuse it for every gate.
  - Non-streaming post-response branch calls `enforce_floor`
    after the existing Foundry `content_filter` check; returns 403
    with the new `inference_policy_*` codes on violation.
  - Streaming branch resolves the floor before wrapping the upstream
    `Stream` (the `Bytes -> Result<Bytes, _>` map closure must stay
    sync). A per-stream `Arc<AtomicBool>` short-circuits all bytes
    after a violation; the first violating chunk is replaced with a
    single SSE `error` frame so clients see a structured failure
    rather than a silently-truncated stream.
- `routes/inference.rs` + `routes/anthropic_messages.rs`:
  - Switched to the same single-snapshot pattern (one
    `current_snapshot()` call per request) for parity. Neither
    handler parses content-safety annotations today; floor
    enforcement on the Responses-API and Anthropic-Messages paths
    is queued for a follow-up slice.

**Controller:** untouched. The Slice 2a digest already covered the
`contentSafety` bytes byte-for-byte — the `Compiled → Ready`
echo-confirmation loop from Slice 2a remains the authoritative
gate. The router started honouring those bytes in Slice 2c; no
schema, no reconciler, no status-condition changes were needed.

**Tests:** 730 router lib tests (+22 from Slice 2b's 708),
all 3 integration suites green, clippy `-D warnings` clean on
both crates, fmt + helm_drift green. Controller test count
unchanged at 531.

### Slice 2b — InferencePolicy `tokenBudget.dailyTokens` / `monthlyTokens` enforcement + UTC-calendar persistence

Second axis of `InferencePolicy` now actually enforced. Combined with
Slice 2a's `perRequestTokens` gate, the router now rejects inference
calls pre-forward when **either** the requested `max_tokens` overshoots
the per-request cap, **or** the running sandbox-keyed daily / monthly
counter has reached its policy-defined limit. Counters reset on
**UTC-calendar** boundaries (daily at UTC midnight, monthly on the 1st
of the month UTC) and survive router restarts via on-disk JSON
persistence.

**Router:**
- `inference-router/src/budget.rs` rewritten (~300 LOC + 16 tests):
  - `TokenBudgetTracker::check_budget(sandbox, daily, monthly)` now
    takes the limits per-call so callers can source them from the
    loaded `InferencePolicy` and policy hot-reload takes effect on
    the next request without the tracker holding stale config.
  - Daily / monthly counters keyed by `(day_key, month_key)` where
    `day_key` is unix-days-since-CE and `month_key` is
    `year*12 + month0` — both strictly monotonic, both roll over
    cleanly across year boundaries (test
    `year_boundary_rolls_both_counters` proves it).
  - Injectable `Clock` trait (`SystemClock` in prod, `FixedClock` in
    tests) drives all UTC-boundary tests deterministically.
  - `with_persistence(daily_default, per_request, path)` ctor loads
    counters on construction and writes atomically (write tmp → fsync
    → rename) on every `record_usage`. Corrupt / missing file = empty
    start (logged WARN; over-counting safer than under-counting).
  - Legacy `check_budget(sandbox)` removed; `check_budget_legacy` kept
    as a back-compat shim for tests / future-removed paths.
- `inference-router/src/inference_policy_loader.rs`:
  - `LoadedInferencePolicy` gains `daily_tokens` + `monthly_tokens`
    fields (parsed from `tokenBudget.{dailyTokens,monthlyTokens}`).
    Digest layout unchanged — the controller already hashed the whole
    `tokenBudget` block, so existing Slice 2a digests stay byte-stable.
  - New `current_daily_monthly_limits(handle) -> (Option<u64>,
    Option<u64>)` helper called by all three inference handlers (chat,
    inference, anthropic) so the budget-tracker lookup is one line at
    each call site.
- `routes/{chat_completions,inference,anthropic_messages}.rs` updated
  to derive daily/monthly limits from the loaded policy before each
  budget check. Env-driven `TOKEN_BUDGET_DAILY` stays as a fallback
  default (back-compat) — applied only when no policy is loaded.
- `routes/mod.rs` AppState init now uses `with_persistence` by default,
  pointed at `/var/lib/kars/token-budgets.json` (override via
  `TOKEN_BUDGET_PERSIST_PATH=`; empty string disables persistence for
  tests). `mkdir -p` is best-effort; falls back to in-memory if the
  dir cannot be created.

**Controller:**
- No changes — the digest layout already covered daily/monthly bytes
  because the canonical JSON serialises the full `tokenBudget` block.
  Slice 2a's reconciler closure (echo poll → `Compiled → Ready`)
  remains the authoritative §3 gate.

**Tests + lint:**
- 708 router lib tests (was 696; +12 budget tests covering UTC
  rollover, monthly rollover, year boundary, per-sandbox isolation,
  policy override semantics, persistence roundtrip, corrupt-file
  recovery, legacy shim).
- 531 controller tests (unchanged).
- clippy `-D warnings` clean on both crates. fmt, helm_drift green.

Closes Slice 2b of `docs/internal/crd-well-oiled-machine/slice-2-inference-policy.md`.
Open follow-ups: Slice 2c (contentSafety floors + requirePromptShields)
and Slice 2d (modelPreference failover + CLI inspect + Headlamp panel).

### Slice 2a — InferencePolicy `tokenBudget.perRequestTokens` enforcement + router-echo

First end-to-end closure of principles.md §3 ("Ready ⇔ router echo")
for `InferencePolicy`. The `tokenBudget.perRequestTokens` axis is now
**actually enforced**: the controller compiles, the router loads + 429s
on over-request, and the controller only promotes
`phase=Compiled → Ready` once every referencing sandbox router echoes
the matching digest on `GET /internal/policy-status`. Other
InferencePolicy axes (`contentSafety`, `modelPreference`, daily/monthly
budgets) remain compile-only and stay honest with `Ready=False /
AwaitingRouterEnforcement` — they land in Slices 2b/2c/2d.

**Router (new wire-contract consumer):**
- `inference-router/src/inference_policy_loader.rs` (new, ~340 LOC):
  reads `inference-policy.json` from the mount dir, parses
  `tokenBudget.perRequestTokens`, computes a `sha256:<full hex>` over
  length-prefixed canonical bytes
  (`u64-BE(filename.len()) || filename || u64-BE(body.len()) || body`),
  registers the digest into `PolicyStatusRegistry`, exposes
  `Arc<RwLock<Option<LoadedInferencePolicy>>>` to handler code. 8 unit
  tests.
- `PolicyKind::InferencePolicy` variant added (closed-set enum — doc
  notes that adding a variant is a public-API change requiring
  controller-side wiring in the same PR; Slice 2a satisfies that).
- `AppState.inference_policy` field; loaded at startup from
  `INFERENCE_POLICY_DIR` env (default `/etc/kars/inference`).
- `chat_completions` preflight gate: pure `decide_per_request_gate(cap,
  requested) -> PerRequestGate` + `extract_requested_max_tokens(body)`
  (prefers `max_completion_tokens` over legacy `max_tokens`). 9 unit
  tests. Over-cap requests return HTTP 429 with body
  `{"code":"per_request_tokens_exceeded", ...}`. Defence-in-depth
  fast-fail only — does not estimate prompt tokens; the post-response
  warn-only check remains for the `max_tokens=null` path.
- Three integration-test fixtures updated to populate the new
  AppState field via `empty_handle()`.
- 696 lib tests pass (was 679; +17 new). clippy `-D warnings` clean.

**Controller (producer + echo poller):**
- `inference_policy_compile`: new `INFERENCE_POLICY_FILENAME`,
  `canonical_bytes_for_digest`, `inference_policy_digest` (full
  `sha256:<hex>`). Kept the legacy 16-byte `version_hash` for
  `PolicyEntry.version` change-detection back-compat. 5 new unit tests
  (golden-vector cross-validates the router-side layout byte-for-byte).
- `InferencePolicyStatus`: new `compiledDigest` + `loadedDigest` fields
  with doc comments tying back to §3.
- `inference_policy_reconciler`: now lists `KarsSandbox`es by
  `spec.inferenceRef.name == name`, polls each router's
  `/internal/policy-status`, runs the shared
  `decide_enforcement_state(&digest, "InferencePolicy", &results)`
  aggregator, and only stamps `phase=Ready / reason=RouterEnforcing`
  when every router echoes the digest. While awaiting, stays at
  `phase=Compiled / Ready=False / AwaitingRouterEnforcement` and emits
  a `PolicyNotEnforced` Warning event each pass — the warn stops the
  moment Confirmed fires, mirroring Slice 1c.
- Compiled ConfigMap now uses canonical key `inference-policy.json`
  (was: pretty-printed `profile.json`). Annotation
  `kars.azure.com/inference-policy-digest` on the CM stamps the
  digest for human inspection. The bytes written are **exactly** what
  the digest covers — any reformatting silently breaks the §3 echo
  contract.
- Requeue cadence: 15s while Awaiting, 300s once Ready.
- New `build_conditions` truth-table tests cover all four
  `RouterEnforcementState` branches (Confirmed → Ready=True, Awaiting
  → Ready=False with awaiting reason, NoSandboxesReferencing →
  Ready=False with that reason, degraded → unchanged).
- Helm CRD `crd-inferencepolicy.yaml` regenerated with the two new
  status fields.

**Sandbox pod-spec assembly:**
- `reconciler::mod.rs` mirrors the `inferencepolicy-{name}-profile`
  ConfigMap from the user namespace into the sandbox namespace and
  injects an `inject_configmap_mount` against the inference-router
  container at `/etc/kars/inference` with env
  `INFERENCE_POLICY_DIR`. Mount path constant added to
  `governance_mounts::paths`.
- Failure mode is fail-open at the mount layer (router boots without
  the loader populated, gate becomes a no-op, env-driven warn-only
  `TOKEN_BUDGET_PER_REQUEST` stays as a safety net) — mirrors how
  ToolPolicy degrades when its mirror skips.

All clean: 531 controller tests (was 524; +7), 696 router lib tests,
clippy `-D warnings` both crates, fmt, helm_drift.

### Slice 2a prep — lift `RouterEnforcementState` + `decide_enforcement_state` shared

Second pure refactor in the Slice 2a runway. Slice 1c put the
"aggregate per-sandbox poll outcomes → phase decision" pure
function (`decide_enforcement_state`) inline in
`tool_policy_reconciler.rs`, hard-coded to the `AgtProfile`
PolicyKind. Now lifted into `controller/src/status/router_confirmation.rs`
and generalized over `kind: &str`, so the upcoming
`InferencePolicy` reconciler can call the same aggregator with
`"InferencePolicy"` instead of duplicating ~110 LOC of
state machine + message formatting.

- `RouterEnforcementState` enum moved verbatim into
  `router_confirmation` module; doc-rewritten to describe the
  generic contract rather than ToolPolicy specifics.
- `decide_enforcement_state(expected_digest, kind, results)`
  now takes the `PolicyKind` string explicitly and routes
  through `PolicyStatusResponse::find_digest(kind)` /
  `find_last_error(kind)` (already generalized in the
  preceding refactor). The "router has not yet loaded …"
  Awaiting message now carries the kind so operators can
  tell which bundle a router is missing.
- `tool_policy_reconciler.rs` loses ~110 LOC of inline enum
  + function. Sole production call site passes `"AgtProfile"`.
- The dead `agt_profile_digest()` / `agt_profile_last_error()`
  one-line wrappers on `PolicyStatusResponse` (kept as
  back-compat in the previous PR) are now genuinely unused;
  removed per principles.md §5. All callsites use
  `find_digest("AgtProfile")` directly.
- Three new generic-kind tests in `router_confirmation::tests`
  prove the aggregator confirms only when kind matches, that
  the kind appears in the "not yet loaded" message, and that
  the empty-results branch is kind-agnostic.

Net effect: one call site swap, zero behavior change for
ToolPolicy. 524 controller tests pass (was 522; +3 generic
tests, -1 deleted wrapper test). clippy `-D warnings` clean.

### Slice 2 prep — shared router-confirmation helper extracted

Pre-refactor to unblock Slice 2 (InferencePolicy) and later
consumers (KarsMemory, McpServer fleet). The k8s I/O helpers
that drive the "Ready ⇔ router echo" loop were inlined in
`controller/src/tool_policy_reconciler.rs` after Slice 1c; they
now live in a shared module so the next reconciler doesn't
have to duplicate them.

- New `controller/src/status/router_confirmation_io.rs` module:
  - `list_sandboxes_matching(client, ns, |cs| …)` — generic
    discovery helper; the caller supplies the
    `FnMut(&KarsSandbox) -> bool` predicate so each CRD can
    bind to its own ref field (`spec.governance.toolPolicyRef`,
    `spec.inferenceRef`, etc.) without baking a CRD-kind enum
    into the helper. Replaces the ToolPolicy-only
    `list_referencing_sandboxes` from Slice 1c.
  - `read_admin_token(client, sandbox)` — verbatim move; reads
    `Secret kars-<sandbox>/router-admin-token` key
    `token`. Now reusable from any reconciler.
  - `poll_referencing_sandboxes(client, http, sandboxes)` —
    verbatim move; same `Err(ConfirmError::HttpStatus(0))`
    sentinel for "token Secret not yet present".
- `PolicyStatusResponse` gains generic
  `find_digest(&self, kind: &str)` and
  `find_last_error(&self, kind: &str)` methods. The existing
  `agt_profile_digest()` / `agt_profile_last_error()` are now
  one-line wrappers — back-compat preserved, but new
  reconcilers (InferencePolicy etc.) call `find_digest("…")`
  with their own `PolicyKind` string. Cross-checked with a
  belt-and-braces "wrappers must agree with generic method"
  test so a future refactor that touches one branch but not
  the other is caught immediately.
- `tool_policy_reconciler.rs` now imports from the shared
  module; the three inline functions (~80 LOC) are deleted,
  not duplicated.
- Net effect: one production callsite swap, four net-new
  unit tests, zero behavior change. 522 controller tests
  pass (+4 from the previous 518), clippy `-D warnings`
  clean, helm_drift green.

### Slice 1c — ToolPolicy router-confirmation poller (closes the loop)

Closes the consumer half of the principles.md §3 invariant for
ToolPolicy: the controller now polls every referencing
`KarsSandbox`'s inference-router on `GET /internal/policy-status`
(the endpoint Slice 1a shipped), compares the echoed digest to
the one the controller published (Slice 1b), and only promotes
`phase=Compiled → Ready` when every referencing router echoes
the exact bytes. This is the first complete end-to-end closure
of "Ready ⇔ router echo" for any kars CRD.

- New `controller/src/status/router_confirmation.rs` module:
  `PolicyStatusResponse` / `PolicyStatusEntry` mirror the
  router's wire contract; `fetch_router_policy_status` performs
  the HTTP GET with `Authorization: Bearer <admin-token>` and a
  5s default timeout; `router_admin_url` derives the in-cluster
  DNS name. Schema-version aware — refuses unknown versions
  with `ConfirmError::UnknownSchemaVersion` (fail-closed). 11
  unit + wiremock tests cover happy path, 401/503, malformed
  body, trailing-slash base URL, unknown schema, missing entry,
  and null-digest with `last_error` plumbing.
- New `RouterEnforcementState` enum in
  `tool_policy_reconciler`:
  - `NotApplicable` (no `agtProfile`) → back-compat `Ready`.
  - `NoSandboxesReferencing` (agtProfile set but no sandbox
    refs it) → `Compiled` + new reason `NoSandboxesReferencing`.
  - `Awaiting { total, matched, message }` (partial /
    unreachable / mismatch) → `Compiled` + reason
    `AwaitingRouterEnforcement`. Message surfaces the
    `matched/total` count and up to three failing sandboxes'
    reasons.
  - `Confirmed { total }` (every referencing router echoes the
    expected digest) → `Ready` + new reason `RouterEnforcing`.
- New pure `decide_enforcement_state(expected_digest, results)`
  function factors out the aggregation logic. 6 unit tests
  cover all four state transitions, multi-sandbox mismatch,
  unreachable sandbox, and `last_error` propagation.
- `list_referencing_sandboxes` lists all `KarsSandbox`es in the
  ToolPolicy's namespace and filters by
  `spec.governance.toolPolicyRef.name`.
- `read_admin_token` reads `Secret
  kars-<sandbox>/router-admin-token` key `token`; a
  missing Secret counts as a transient awaiting-router
  condition (the per-sandbox reconciler may not yet have
  completed).
- `poll_referencing_sandboxes` aggregates per-sandbox poll
  outcomes for the pure decision function.
- New reason constants in
  `controller/src/status/conditions.rs::reason`:
  `ROUTER_ENFORCING`, `NO_SANDBOXES_REFERENCING`.
- `Ctx` gains a shared `reqwest::Client` built with the
  poller's default timeout, constructed once at reconciler
  bootstrap.
- `build_conditions` now takes a `&RouterEnforcementState`
  instead of the previous `awaiting_router: bool`. The
  `Confirmed` branch emits the new `RouterEnforcing` reason
  with the sandbox count in the message;
  `NoSandboxesReferencing` emits a dedicated reason so
  operators can distinguish "nothing to enforce" from
  "router not responding".
- `PolicyNotEnforced` Warning event now fires only while the
  state is actually `Awaiting` or `NoSandboxesReferencing` —
  the moment a router confirms, the event stops being emitted
  (instead of forever, as in Slice 1b).
- Requeue cadence: 15s while Awaiting / NoSandboxesReferencing,
  default `REQUEUE_OK` once Confirmed.
- No CRD schema changes — the new behaviour is entirely
  controller-side. Slice 1b's `status.agtProfileDigest` field
  is the wire contract; Slice 1c reads it back from the router
  and matches.

### Slice 1b — `ToolPolicy.spec.agtProfile.inline` (producer side)

Closes the producer half of the principles.md §3 invariant for
ToolPolicy: the controller now writes a customer-supplied AGT
policy YAML into the compiled ConfigMap under the wire-contract
filename `agt-profile.yaml`, computes the matching length-prefixed
sha256 digest that Slice 1a's router endpoint will echo, and
honestly stamps `phase=Compiled` + `Ready=False /
reason=AwaitingRouterEnforcement` until the Slice 1c
router-confirmation poller lands. ToolPolicies without
`agtProfile` retain the existing `phase=Ready` back-compat path
(their enforcement surface is the in-process AGT runtime plugin
consuming `profile.json` already).

- New `ToolPolicySpec.agtProfile.inline` field (`AgtProfileSource`
  struct). Inline only; `bundleRef` (signed OCI artifact) lands
  in Slice 1c with the CLI signing generalization.
- New `ToolPolicyStatus.agtProfileDigest` field — populated only
  when `spec.agtProfile.inline` is set; contains the
  `sha256:<64-hex>` digest of the published bytes computed via
  the Slice 1a length-prefixed canonical aggregate format so
  controller and router compute the **same** value.
- New `tool_policy_compile::agt_profile_digest` pure function +
  `AGT_PROFILE_FILENAME` constant. 5 unit tests including a
  golden-vector cross-check against the router's canonical
  algorithm in `inference-router/src/governance/mod.rs`.
- `tool_policy_reconciler` now branches the phase decision
  three ways: `Degraded` on ConfigMap write failure;
  `Compiled` + `Ready=False / AwaitingRouterEnforcement` +
  `PolicyNotEnforced` Warning event when `agtProfile` is set;
  `Ready` for the back-compat (no-agtProfile) path. Requeue
  cadence shortens to 15s while awaiting router-side echo. 2
  new unit tests pin the awaiting-router branch and the
  degraded-overrides-awaiting-router precedence.
- `ensure_profile_configmap` now writes `agt-profile.yaml` (raw
  inline bytes) alongside the existing `profile.json` key and
  stamps the ConfigMap annotation
  `kars.azure.com/agt-profile-digest` so any observer (the
  Slice 1c poller, Headlamp, `kubectl describe`) can verify
  what the controller intended to publish without re-reading the
  CR.
- Sandbox `entrypoint.sh` now prefers the controller-mounted
  `/etc/agt/policies/agt-profile.yaml` over the bundled
  `AGT_POLICY_PROFILE` fallback. The deprecated bundled path
  emits a `WARN` line and remains supported through one release
  window; it is removed in Slice 1e.
- Helm CRD template `crd-toolpolicy.yaml` regenerated from the
  Rust schema (caught by the existing `helm_drift` test).

### Slice 1a — router `PolicyStatusRegistry` + `GET /internal/policy-status`

Foundation for the principles.md §3 invariant ("Ready ⇔ router echoes the
exact published digest"). The controller-side digest-confirmation poller
ships in Slice 1b; this PR delivers the data-plane half of the contract
together with its first real producer (AGT).

- New module `inference-router/src/policy_status.rs` exposes
  `PolicyStatusRegistry` — an in-memory map keyed by `PolicyKind`
  (only `AgtProfile` today) storing `digest`, `source_path`,
  `loaded_at`, `last_error`. `record_success` / `record_error`
  preserve the prior digest on error so transient reload failures
  don't fake a "no policy loaded" state. 8 unit tests pin the
  registry behavior including UTF-8-safe error truncation at
  char boundaries.
- New route `GET /internal/policy-status` (handler in
  `inference-router/src/routes/internal.rs`) returns
  `{schema_version: 1, count, entries: [...]}` with RFC 3339
  `loaded_at`. Mounted on the `protected` axum router so it
  inherits admin-token + `ADMIN_ALLOW_IPS` middleware alongside
  the existing `egress_routes()` / `spawn_routes()`. 5 unit tests
  cover the response envelope and the hand-rolled RFC 3339
  formatter (no chrono dep). 4 integration tests in
  `tests/policy_status_endpoint.rs` exercise the full axum stack
  including an end-to-end producer→consumer test that loads a real
  AGT policy file through `Governance::load_policies_from_dir` and
  asserts the digest surfaces on the route.
- `Governance::load_policies_from_dir` now records into the
  registry as a side effect of every reload cycle. Aggregate
  canonical digest is **length-prefixed**:
  `u64-BE-len(name) || name || u64-BE-len(bytes) || bytes`
  concatenated per file, files sorted by path. The length prefix
  prevents `("ab","c") vs ("a","bc")` collisions; the sort makes
  the digest deterministic across `read_dir` ordering. The
  controller poller (Slice 1b) MUST replicate this exact
  serialization on the publish side.
- `Governance::new_with_status()` constructor accepts a shared
  `Arc<PolicyStatusRegistry>`; the existing `new()` continues to
  work for callers that don't need digest echo (constructs a
  private registry). `AppState` carries one registry per process,
  shared with `Governance` so every reload echoes to the route.
- Empty policy directory → `record_success` with the digest of
  zero bytes (a real "loaded nothing on purpose" state, distinct
  from "couldn't read the directory" which records an error with
  null digest).

### Slice 0 — honesty events

- **`status.phase=Compiled` introduced** as the load-bearing distinction
  between "controller wrote the artifact" and "data plane is enforcing the
  artifact". `InferencePolicy` and `KarsMemory` now stamp `Compiled` on the
  success path (instead of `Ready`) and the `Ready` condition is `False` with
  reason `AwaitingRouterEnforcement`. Each reconciler also emits a `Warning`
  Event (`reason=PolicyNotEnforced`) so operators see the gap in
  `kubectl describe` and `kubectl get events`. `kubectl wait
  --for=condition=Ready` no longer returns immediately for policies that the
  router is not yet consuming.
- **`McpServer` emits a `LimitedSupport` Warning Event** on every successful
  reconcile pointing at the upcoming Slice 4 plural-MCP migration. The
  singular `spec.mcp` binding continues to work; the event is purely
  informational.
- **`ToolPolicy`** keeps `phase=Ready` (its enforcement is runtime-side, not
  router-side) but now uses the shared `PHASE_READY`/`PHASE_DEGRADED`
  constants from `controller/src/status/phase.rs` instead of string literals.
- New module `controller/src/status/phase.rs` carries the closed phase
  vocabulary (`Pending`/`Compiled`/`Ready`/`Degraded`/`Failed`) and a
  `PhaseEventReporter` wrapping `kube::runtime::events::Recorder` for
  `Warning` Event publishing. 7 unit tests pin the vocabulary, reason
  constants, and `ObjectReference` shape.
- New condition reason `AwaitingRouterEnforcement` registered in
  `controller/src/status/conditions.rs::reason`.
- Headlamp plugin `phaseToStatus()` now branches explicitly on `Compiled` →
  amber/warning (previously fell through to the default warning branch).
- New phase vocabulary table in `docs/api/lifecycle.md`.

## [Unreleased] — Phase 5 (AGT default + local-k8s mesh)

### Changed

- **Phase 5.2 completed the AGT-only mesh migration.** kars now runs
  Microsoft AGT AgentMesh exclusively: the historical vendored AgentMesh SDK
  and relay/registry forks were removed after upstream AGT PR #2090 merged
  all 18 kars gap-closing patches.
- The OpenClaw runtime and `mesh-plugin` no longer depend on `@agentmesh/sdk`;
  identity, signing, and verification use Node.js native `crypto` helpers
  re-exported by `@kars/mesh`, while transport uses
  `@microsoft/agent-governance-sdk`.
- The controller and inference-router dropped the `Provider::Vendored` branch.
  Helm `mesh.provider` is AGT-only and no longer documents or renders a
  vendored provider path.

### Added

- `kars dev --target local-k8s` now deploys the mesh stack into the
  kind cluster. Previously the controller would start expecting
  `agentmesh-relay:8765` in namespace `agentmesh` but the namespace
  didn't exist locally. The new flow builds the AGT (or vendored) relay
  and registry images, loads them into kind, rewrites the manifest's
  ACR image refs to local tags + `imagePullPolicy=Never`, applies, and
  waits for both rollouts before reporting the cluster ready.
- `kars dev --no-mesh` opt-out for pure controller smoke tests on
  hardware without enough RAM for the full stack.

## [1.0.0-rc.1] — Release candidate (release engineering pass)

First release candidate cut for the v1.0.0 line. No new feature surface beyond what shipped in `[Unreleased] — Phase 2`; this entry tracks the release-engineering, documentation, and hygiene work performed on `dev` before promoting to `main`.

### Highlights

- All six first-class agent runtimes shipped and exercised: OpenClaw, OpenAI Agents (Python), Microsoft Agent Framework (Python), Anthropic Claude Agent SDK, LangGraph (Python + TypeScript), Pydantic-AI.
- BYO runtime path with strict-mode admission gating documented end-to-end.
- AgentMesh first-class tool wrappers (`mesh_inbox` + `mesh_send`) shipped across all five Python runtime adapters.
- Documentation tree consolidated: `docs/README.md` index covers getting-started, security, agent capabilities, architecture deep-dives, operations, roadmap, demos, migration.

### Added

- `runtimes/{anthropic,langgraph,maf-python,openai-agents,pydantic-ai}/src/.../mesh_tools.py` — first-class AgentMesh tool wrappers per adapter.
- `runtimes/langgraph-ts/` — full TypeScript LangGraph adapter (mirrors Python adapter).
- `sandbox-images/langgraph-ts/` — Dockerfile + entrypoint for the TS adapter.
- `examples/byo-quickstart/k8s/karssandbox-strict-demo.yaml` — strict-mode demo CR.
- Makefile targets: per-runtime image build/push (`image-langgraph`, `image-anthropic`, `image-maf-python`, `image-pydantic-ai`, `image-langgraph-ts`) plus aggregators (`image-runtimes`, `push-runtimes`).
- `docs/operations/image-versioning.md` — tag policy, runtime image overrides, dual-tag immutability rule.
- `docs/architecture/crd-versioning.md` — `v1alpha1` freeze policy + `v1alpha2` + conversion-webhook plan.
- `docs/architecture/agt-boundary.md` — responsibility split between AGT and kars, four provider contracts, outage modes.
- `docs/operations/secret-rotation.md` — runbook for sandbox credentials, TLS, AgentMesh identities, Azure creds, cosign keys.
- `docs/security/stride.md` — STRIDE × trust-boundary matrix (T1–T4).
- `docs/security/red-team.md` — internal red-team findings log.
- `docs/api/backwards-compatibility.md` — SemVer commitment for CRD / CLI / Helm / router routes.
- `docs/roadmap.md` — v1.0 / v1.1 / v1.2 / backlog.
- INBOX-FIRST nudge in `mesh_inbox` tool description (mesh-plugin and OpenClaw agt-tools).

### Changed

- `docs/README.md` rewritten as the canonical index for the public-facing tree.
- `CRD `KarsSandbox.spec.runtime.maf.language` enum narrowed: `Dotnet` removed (no `AgentMeshClient` in `Microsoft.AgentGovernance` 3.3.0). `[GAP-V1]` recorded.
- `deploy/helm/kars/Chart.yaml` — `version` and `appVersion` bumped to `1.0.0-rc.1`.
- New `make helm-package` target wraps `bash deploy/helm/package.sh` (lint + package + sha256). Output goes to gitignored `dist/charts/`.
- New manually-runnable E2E suite at `tests/e2e-manual/` (PR #189). The CI Kind suite at `tests/e2e/run.sh` is unchanged.
- `docs/site/` — mdbook configuration for rendering the canonical `docs/` tree as a browsable static site. `make docs-site` builds to `./target/book/`; `make docs-site-serve` previews live. The site uses the existing markdown as-is — no content duplication.

### Fixed

- `controller/src/reconciler/runtime.rs` — env-var-mutating tests now serialise on a module-local `ENV_LOCK: Mutex<()>` so the multi-threaded harness no longer races across `*_RUNTIME_IMAGE` overrides. Closes a flaky-test failure that bit early CI passes (e.g. PR #184 first run).

### Internal / docs

- `docs/backlog.md`, `docs/phase-0-1-capabilities.md`, `docs/security-reviewers.md` moved to `docs/internal/`. Stale link in `README.md` to a gitignored `implementation-plan.md` removed; lingering reference in `docs/security.md` reworded.
- A2A gateway architectural picture aligned with reality: `a2a-gateway/src/lib.rs`, `a2a-gateway/src/verify.rs`, and `docs/architecture/a2a-gateway.md` no longer claim the gateway binary runs the JWS verifier in its hot path. The verifier remains complete and tested at the `kars-a2a-core` library level; in-binary wiring is documented as a v1.1 follow-up. `docs/roadmap.md` reflects the same.

### `[GAP-V1]` markers (accepted for v1.0)

- Cosign-on-admission gating (read surface shipped; admission enforcement is v1.1).
- TrustGraph live updates (projection captured at sandbox creation; v1.1).
- Microsoft Agent Framework **.NET** adapter (returns when AGT lands `AgentMeshClient` for .NET).
- A2A gateway in-binary JWS verifier (`kars_a2a_core::verify_inbound_card` is library-complete & tested; the gateway binary today consumes the verified-caller subject from the upstream Gateway-API mTLS handshake. Wiring the verifier as an opt-in axum layer inside the gateway is a v1.1 task).

---

## [Unreleased] — Phase 2

### S17 `phase2-cncf-conformance` — K8s AI conformance + permanent supply-chain rows

CNCF Kubernetes AI Conformance (v1.35+) gap-fix and supply-chain CI hardening.

**Conformance gap-fixes (controller + helm):**
- `KarsPairing` now ships a `status.conditions[]` array (Rust + helm CRD)
  with the standard k8s condition shape (`type`/`status`/`lastTransitionTime`/
  `reason`/`message`/`observedGeneration`) and a new `Ready` printer column
  driven by `.status.conditions[?(@.type=="Ready")].status`.
- `KarsPairing` schema gains two `x-kubernetes-validations` CEL rules
  (`spec.slotsMax >= 1`, `spec.tokenBudget >= 0`).
- All six split-file CRDs (`a2aagent`, `karseval`, `karsmemory`,
  `inferencepolicy`, `mcpserver`, `toolpolicy`) carry the recommended
  `app.kubernetes.io/name: kars` and `app.kubernetes.io/component: crd`
  labels. Helm-drift comparison strips labels, so no Rust schema change.
- New `operator-default-deny-networkpolicy.yaml` template installs an
  empty-podSelector default-deny policy in `kars-system` (Ingress +
  Egress in `policyTypes`), with allow-list exceptions for kube-DNS,
  kube-apiserver, and Prometheus scrapes of `:9091`.

**New CI rows (permanent, required):**
- `cargo-deny` — runs `cargo deny check` against `deny.toml`. Two
  documented advisory exceptions in the ignore list (RUSTSEC-2024-0370
  proc-macro-error transitive via sigstore, RUSTSEC-2023-0071 rsa Marvin
  attack via jsonwebtoken/sigstore — neither call site does
  attacker-observable RSA decryption).
- `cosign-verify` — keyless GitHub OIDC verification command pinned in
  CI; PR runs are dry-run (verification command is recorded in the run
  summary). The full verification recipe is documented in
  `docs/operations/supply-chain.md`.

**Conformance suite:**
- New `tests/cncf-conformance` workspace crate. 15 conformance criteria
  (C1–C15) and 17 `cargo test` cases gate every PR. The criteria are:
  CRD versions/served/storage, additional printer columns, conditions[]
  array, structural schema, CEL validation rule presence, status
  subresource, deployment liveness+readiness probes, default-deny
  NetworkPolicy in the operator namespace, explicit image tag/digest
  (no implicit `:latest`), recommended labels, valid scope, status-state
  printer column, pod security baseline (non-root + seccompProfile),
  ci.yml supply-chain rows, deny.toml shape.
- Binary `cncf-conformance` writes `tests/cncf-conformance/CONFORMANCE-REPORT.md`
  and exits non-zero on any failure.
- Suite renders the helm chart with `helm template ac deploy/helm/kars
  --namespace kars-system` to avoid in-process Helm-token stripping
  (serde_yaml 0.9 hangs on action blocks like `{{ if }}"0"{{ else }}"1"{{ end }}`
  that strip to `value: "0""1"`).

**Status:** 15 / 15 criteria pass. Run `cargo run -p kars-cncf-conformance
--bin cncf-conformance` to regenerate the report.



### S16 — Chaos tier (fault injection + perf baselines)

Phase-2 close-out gate. Adds a feature-gated chaos / fault-injection tier
under `tests/chaos/` plus criterion + k6 perf baselines. **No production
code paths are modified.**

What landed:

- **`tests/chaos/` Rust crate** (`kars-chaos-tests`, `publish = false`)
  with 22 fault-injection tests across four reliability categories:
  - `tests/chaos/tests/k8s_api_flakes.rs` (8 cases) — 500/503 storms,
    429 + Retry-After, stale resourceVersion 410 GONE, truncated watch
    JSON, premature EOF, persistent 500 (bounded retry), concurrent
    watchers (no deadlock).
  - `tests/chaos/tests/foundry_storms.rs` (6 cases) — 80 / 100 429
    storm with Retry-After, 429 propagation (not synthesized 500),
    mid-stream 503 SSE clean close, slow-backend caller timeout,
    blocked-attempt metric increments, mixed-storm convergence.
  - `tests/chaos/tests/entra_rotation.rs` (4 cases) — token refresh
    mid-flight, single-flight invariant (16 concurrent → 1 network
    call), JWKS Kid rotation re-fetch, SA token file rotation.
  - `tests/chaos/tests/agt_relay.rs` (4 cases) — WS upstream
    disconnect, handshake timeout (504-class vs 502), slow registry
    deadline, repeated churn (no task leak).

- **`chaos = []` feature** declared in `controller/Cargo.toml`,
  `inference-router/Cargo.toml`, and `tests/chaos/Cargo.toml`. Default
  `cargo test --all` does **not** compile or run chaos tests; CI runs
  them in a parallel job via `cargo test --workspace --tests --features
  chaos`.

- **Criterion benches + committed baselines:**
  - `controller/benches/reconciler_bench.rs` — reconcile-decision
    latency at n=0 / 100 / 1000. Baseline:
    `controller/benches/baselines.json`.
  - `inference-router/benches/proxy_bench.rs` — proxy hot path
    (route lookup + auth-header attach + safety quick-check). Baseline:
    `inference-router/benches/baselines.json`. Hard ceiling: 5 ms p99.

- **`tests/k6/router_smoke.js`** — 50 VUs / 30 s against `/healthz`.
  Thresholds: p95 < 100 ms, error-rate < 0.1 %.

- **CI wiring:**
  - New job `Chaos Tier` in `.github/workflows/ci.yml` runs the chaos
    tier on every PR / push to `dev` / `main`.
  - New job `Bench Regression` runs both criterion benches and gates the
    PR on > 25 % median drift via `ci/bench_regression.py`.
  - New workflow `.github/workflows/perf-nightly.yml` runs the k6 smoke
    nightly at 04:00 UTC (intentionally **not** a PR check — k6 +
    hosted-runner network behaviour is too noisy).

- **Docs:** `docs/operations/chaos-tier.md` (operations guide, when each
  job runs, how to add new cases) and `docs/internal/security-audits/2026-04-30-
  phase2-chaos-tier.md` (Phase-2 §15 success-gate close).

Default `cargo test --all` still passes 1096 tests; `cargo test
--workspace --tests --features chaos` adds the 22 chaos cases.

### S3.5 — A2A public-ingress gateway component (closes ADR-0001 #4)

The largest slice in Phase 2. Introduces the public-edge component
that terminates external A2A 1.0.0 traffic and forwards over mTLS
to the router on a dedicated port (8445). Off by default;
opt-in via `a2aGateway.enabled=true` + `A2A_MTLS_ENABLED=1` on the
router. Existing :8443 mesh path is byte-for-byte unchanged.

Workspace restructure:

- New library-only crate `kars-a2a-core` (workspace member).
  Lifted `signature.rs`, `agent_card.rs`, `card_signing.rs`,
  `card_verifier.rs`, and `error.rs` from `inference-router/src/a2a/`.
  The router re-exports them under their original module paths so
  every existing call site keeps compiling unchanged. Both the
  router and the new gateway now share the same byte-for-byte JWS
  verifier — no second implementation introduced (§0.2 #8).

New crate `kars-a2a-gateway` (binary):

- `tls` — server TLS for the public listener (rustls + ring),
  hot reload via `notify::Watcher` on cert rotation.
- `mtls` — client TLS toward the router (CA-pinned).
- `verify` — `ReplayCache` (TTL + cap, oldest-expiry eviction)
  wrapping `kars_a2a_core::verify_inbound_card`.
- `proxy` — single-upstream URL builder; preserves
  `X-A2A-Agent-Subject` header with the verified JWS subject.
- `rate_limit` — per-subject token bucket; `SharedRedisLimiter`
  reserved (`unimplemented!()`) for cross-replica sync — feature-
  flagged off behind Helm value `a2aGateway.rateLimits.sharedRedisUrl`.
- `metrics` — Prometheus exposition on `/metrics` (requests,
  rejections by reason, active connections).
- `health` — `/healthz` + `/readyz` on port 9090.

Router-side mTLS port (additive):

- New module `inference-router/src/a2a_mtls.rs`. Reads
  `A2A_MTLS_ENABLED`, `A2A_MTLS_PORT` (default 8445),
  `A2A_MTLS_CERT_PATH`, `A2A_MTLS_KEY_PATH`, `A2A_MTLS_CA_PATH`.
  Default-disabled — when off, the router behaves exactly as before.

Helm:

- New template `templates/a2a-gateway-deployment.yaml` (Deployment
  + ServiceAccount + Service). Conditional on `a2aGateway.enabled`.
- New value block `a2aGateway.*` (default `enabled: false`),
  including `tls.secretName`, `mtls.secretName`, `replicas`,
  `rateLimits.{perSubjectBurst, perSubjectRefillPerSec, maxSubjects,
  sharedRedisUrl}`, `image`, `resources`.
- The existing `cilium-a2a-gateway-to-router` CCNP
  (port 8445 → router, gateway-SA only) was already in the chart;
  no change required.

Image build:

- New `a2a-gateway/Dockerfile` — two-stage, distroless static
  base, musl target. Single binary `kars-a2a-gateway`.
- New matrix entry in `.github/workflows/image-cache-publish.yml`;
  trigger paths extended to `a2a-gateway/**` and
  `kars-a2a-core/**`.

Test deltas:

- `kars-a2a-core`: 73 (lifted from router; round-trip,
  replay, expired-token, wrong-issuer coverage retained).
- `kars-a2a-gateway`: 31 (TLS load, mTLS load, replay cache,
  rate limiter, metrics, health, proxy URL builder).
- `kars-inference-router`: +1 (`a2a_mtls` config).
- Workspace total 1022 → 1127.

Docs:

- `docs/architecture/a2a-gateway.md` — data flow + threat model.
- `docs/operations/a2a-gateway.md` — enable, cert rotation,
  rate-limit tuning, observability.
- `docs/internal/security-audits/2026-04-30-phase2-a2a-gateway.md` — audit
  with the surveyed-existing-implementation extraction map.

### S12.g — Sign-by-default + emit-manifest GitOps mode (S12 close-out)

- **BREAKING (CLI default flip).** `kars egress … --enforce`
  and `kars egress … --approve <domain>` now sign the resulting
  allowlist by default. The `--sign` flag is no longer required —
  pass `--no-sign` to opt out (with a loud yellow warning that
  the controller will emit
  `AllowlistVerified=False/SignerPolicyMissing` and refuse the
  artifact in authoritative mode). Operators relying on the
  unsigned `--enforce` flow must add `--no-sign` explicitly or
  install a `SignerPolicy` (see S12.d).
- **New `--emit-manifest <path>` flag (GitOps mode).** When set, the
  CLI pushes + signs the artifact as before but **does not** call
  `kubectl patch`; instead it writes a byte-stable `KarsSandbox`
  patch YAML to `<path>` for the operator to commit to their GitOps
  repo. The file's leading comment surfaces the artifact digest +
  signer identity for human review. The marker annotation
  `kars.io/applied-via-gitops=true` is set on the resource so
  cluster-side audit can distinguish GitOps-applied allowlists.
- **`--force` flag.** With `--emit-manifest`, refuses to overwrite
  existing files unless `--force` is set (typical in CI re-runs).
- **`--emit-manifest` + `--no-sign` is rejected.** GitOps mode
  promotes off-cluster; an unsigned artifact would fail
  authoritative-mode verify with no operator present to retry.
  Fail-fast at flag-parse time.
- **`kars migrate from-kagent` integration.** When the
  translated bundle includes an egress allowlist, the runner emits a
  "Next step (S12.g)" hint to stderr with the exact
  `kars egress … --emit-manifest …` command to run.
- **Byte-stable manifest emitter.** Hand-rolled (no `yaml`/`js-yaml`)
  with fixed key order, LF line endings, single trailing newline, no
  trailing whitespace, no timestamps. `git diff` between two emit
  runs against the same allowlist is empty unless the digest
  changes.
- New audit doc:
  `docs/internal/security-audits/2026-04-30-phase2-s12-g-gitops.md`.
- New operator walkthrough: `docs/operations/gitops.md` (workflow
  diagram + GitHub Actions snippet + failure-mode table).
- `docs/internal/policy-canonical-format.md` Producer section updated to call
  out sign-by-default.
- +17 CLI unit tests (CLI total 434 → 451 passing).
- **Migration**: operators running `--enforce` / `--approve` in CI
  without `--sign` will start producing signed artifacts. If your
  cluster has no `SignerPolicy` installed, add one (S12.d) before
  rolling this CLI version, or pass `--no-sign` to keep the
  pre-S12.g behavior. With this slice S12 is **complete**.

### S12.e — Authoritative-ref mode (fail-closed)

- **`KARS_FEATURE_SIGNED_ALLOWLIST` env gate lifted.** Signed
  allowlist verification is now always-on. When
  `spec.networkPolicy.allowlistRef` is set, the verified canonical
  artifact is **authoritative** for NetworkPolicy egress — the
  controller derives the user-defined egress rules from the artifact,
  not from inline `allowedEndpoints`. When the ref is unset, the legacy
  inline path is unchanged.
- **Fail-closed semantics with last-known-good (LKG) cache.**
  `controller/src/policy_fetcher.rs` gains an in-process
  per-`(namespace, sandbox)` LKG cache. On verify failure: if an LKG
  endpoint set is present, the controller programs it (status:
  `AllowlistAuthoritative=False/StaleLKG`); if there is no LKG, the
  sandbox is **refused** — no user-defined egress rules are added,
  the pod is not deployed, and the CR is stamped Degraded with
  `FailedClosed`. The LKG is in-memory only; controller restart
  drops it deliberately so the first post-restart reconcile of a
  verify-failing sandbox cannot ride a stale allowlist across an
  operator-visible event.
- **Three new status conditions**, surfaced for every reconcile of a
  sandbox that has either an `allowlistRef` or non-empty inline
  `allowedEndpoints`:
  - `AllowlistVerified` — same wire shape as S12.b (only emitted when
    `allowlistRef` is set).
  - `AllowlistAuthoritative` (new) — `True/Verified` |
    `False/StaleLKG` | `False/FailedClosed` | `False/Inline`. Tells
    operators which source the controller actually used.
  - `AllowlistDrift` (new) — `True/InlineDiffersFromArtifact` when
    inline `allowedEndpoints` is non-empty and disagrees with the
    verified artifact (artifact wins; inline is ignored). Cleared via
    a 2-reconcile `False/InlineCleared` debounce so operators see the
    transition before the condition drops out of status.
- **Transient errors preserve prior conditions and re-use prior LKG.**
  A network blip cannot collapse a working sandbox.
- **New printer column** `Allowlist` (`priority: 1`) — surfaces the
  `AllowlistAuthoritative` status at the column level (`-o wide`).
- New audit doc: `docs/internal/security-audits/2026-04-30-phase2-s12-e-authoritative.md`.
- ~16 new resolver / LKG / drift unit tests in
  `controller/src/policy_fetcher.rs` (controller suite: 401 → 412
  passing — net +11 after dropping 5 feature-gate-specific tests
  whose code path no longer exists).
- **Migration**: none. There is no installed base; the prior gate
  (`KARS_FEATURE_SIGNED_ALLOWLIST`) defaulted off so no production
  cluster relied on it. Operators with an `allowlistRef` set on a
  `KarsSandbox` will see verify run on the next reconcile; either
  publish a SignerPolicy (cluster ConfigMap or env fallback) or unset
  the ref to keep using inline endpoints.

### S14 — Operator TUI redesign (modular panels per CRD)

- New `cli/src/commands/operator/panels/` directory: `Panel` interface,
  `ClusterDataSource` abstraction (`KubectlDataSource` + `FixtureDataSource`),
  registry + layout, and one panel per Phase-2 CRD.
  - `karssandbox`, `karspairing` — refactored from existing operator
    surface into the panel shape.
  - `mcpserver` (S1) — list + Conditions + JWKS Secret presence (`<present>`/`<missing>`/`<unknown>`).
  - `toolpolicy` (S2) — list + appliesTo + commerce / approval / rate-limit summary.
  - `inferencepolicy` (S4) — list + budgets + guardrail floor + ordered model preference.
  - `a2aagent` (S3) — list + Conditions + AgentCard publication status.
  - `karsmemory` (S5) — list + Foundry binding + RBAC scope summary.
  - `karseval` (S6) — list + lastRunAt + lastScore + nextScheduledAt.
  - `provider_status` — Foundry, AGT, ACR pull-through, AGC ingress,
    Identity (WI). Probes that can't observe the truth surface as
    `unknown` with a verbatim reason — never invented data
    (plan §0.2 #10 "verify, don't guess").
- New `kars operator` flags: `--panels <a,b,c>` (filter), `--per-sandbox`
  (group panels vertically per sandbox-name), `--snapshot` (one-shot
  stdout render, no TUI). Live TUI gains a Shift-P overlay for the
  modular-panels view.
- Secret-redaction guard (`panels/redact.ts`): every value whose key
  matches `KEY|TOKEN|SECRET|PASSWORD|CREDENTIAL|JWKS|PRIVATE` collapses
  to `<present>`/`<missing>`. No raw secret bytes are rendered.
- 39 new vitest cases — one empty-cluster test per panel, layout flag
  wiring, provider-`unknown` reason rendering, redaction. CLI test
  total: 395 → 434 (+39).
- Docs: `docs/operator-tui.md`, security audit
  `docs/internal/security-audits/2026-04-30-phase2-tui-redesign.md` (closes the
  §15 success-gate item "Operator TUI renders all five CRDs + provider
  status per sandbox").

### S13 `phase2-config-authority-refs` — sandbox config moves to refs

**BREAKING (in-place v1alpha1 schema edit; pre-release, no conversion webhook).**

The `KarsSandbox` spec no longer carries inline inference or tool-policy
configuration. Instead, the sandbox holds same-namespace references to
sibling `InferencePolicy` and `ToolPolicy` CRDs which become the single
source of truth.

Schema changes (`controller/src/crd.rs`,
`deploy/helm/kars/templates/crd.yaml`):

- `spec.inference: InferenceConfig` → **removed**.
- `spec.inferenceRef: { name: string }` → **new, required**. References
  a sibling `InferencePolicy` CR. Cross-namespace refs are not supported
  (same-namespace only — security invariant).
- `spec.governance.toolPolicy: string` (profile name) → **removed**.
- `spec.governance.toolPolicyRef: { name: string }` → **new**. Required
  when `governance.enabled=true` (CEL-enforced). References a sibling
  `ToolPolicy` CR; the resolved CR's `metadata.name` doubles as the AGT
  policy profile carried into the sandbox via `AGT_POLICY_PROFILE`.
- New status reasons `InferencePolicyNotFound`, `ToolPolicyNotFound` —
  emitted on `Degraded` when a referenced CR is missing.

CLI updates (`cli/src/commands/{up/sandbox_bringup,add,attest}.ts`,
`cli/src/migrate/from_kagent.ts`, new `cli/src/refs.ts`): the `kars
up` and `kars add` commands now emit a multi-doc bundle
(`InferencePolicy` + optional `ToolPolicy` + `KarsSandbox`) and apply
all three in one shot. Naming convention: `<sandbox>-inference` and
`<sandbox>-toolpolicy`, DNS-1123 truncated to 63 chars. The
`from-kagent` migrator now always emits an `<sandbox>-inference`
InferencePolicy (preserving any kagent `modelConfig` provenance) and
adds an aggregator `<sandbox>-toolpolicy` whenever governance is on.

Examples (`examples/basic-agent/`, `examples/confidential-agent/`,
`examples/telegram-agent/`, `examples/demo-clawshield/*-agent.yaml`)
and e2e fixtures (`tests/e2e/run.sh`,
`tests/compat/fixtures/null-provider-*.yaml`) updated to the
two-doc-per-sandbox shape.

### S12.d — SignerPolicy ConfigMap (Fulcio issuer + SAN allowlist)

- New `controller/src/signer_policy.rs` — cluster-scoped
  `kars-signer-policy` ConfigMap watcher (filtered by name +
  controller-namespace). Parses `data.fulcioIssuers` /
  `data.sanPatterns` (newline-separated, `#` comments stripped) into a
  `SharedSignerPolicy` handle that the policy fetcher consults on every
  reconcile. Atomic rebuild on watch-restart; absent → env-fallback,
  malformed → fail-closed surface.
- New `FetchError::SignerPolicyMalformed(String)` variant in
  `controller/src/policy_fetcher.rs`; `reason_for_error` maps to
  `"SignerPolicyMalformed"`. Reconciler now emits
  `AllowlistVerified=False/SignerPolicyMalformed` on affected
  `KarsSandbox` resources when the cluster ConfigMap fails to parse —
  distinct from `SignerPolicyMissing` so operators can disambiguate
  "I never installed one" from "the one I installed is broken".
- `policy_fetcher::maybe_verify_allowlist` rewired to consult a
  process-global `SharedSignerPolicy` handle; a new
  `maybe_verify_allowlist_with_handle` variant takes an injected
  handle for unit-test cleanliness. Resolution order:
  ConfigMap-configured → use it; ConfigMap-malformed →
  `SignerPolicyMalformed` (no env fallback); ConfigMap-absent →
  fall back to env (`KARS_SIGNER_FULCIO_ISSUERS` /
  `KARS_SIGNER_SAN_PATTERNS` — emergency-override path).
- New Helm template `deploy/helm/kars/templates/signer-policy-configmap.yaml`
  with `signerPolicy.enabled` (default `true`), `signerPolicy.fulcioIssuers`
  (defaults: GitHub Actions OIDC + Entra workload-identity placeholder),
  `signerPolicy.sanPatterns` (default: repo-scoped CI workflow SAN).
  Set `enabled: false` to opt into the env-var emergency-override path.
- Controller Deployment now wires `POD_NAMESPACE` + `POD_NAME` via the
  downward API (previously only relied on by leader-election with a
  hard-coded fallback; now the authoritative source for both
  consumers).
- RBAC unchanged: the controller `ClusterRole` already grants
  `get/list/watch` on `configmaps`. The new watcher fits within the
  existing rule; no broadening introduced. (A future least-privilege
  pass could narrow this to a namespace-scoped Role on
  `kars-system`.)
- 18 new unit tests; controller test count 383 → 401. Workspace green;
  clippy clean; `cargo fmt` clean; `helm lint` clean.

### S12.f — router blocked-attempt visibility

- New `inference-router/src/egress_blocked.rs` — bounded, rate-limited,
  deduplicated ring buffer of blocked egress attempts surfaced via
  `GET /egress/learned/blocked`.
- Wired into the forward-proxy deny branches (`handle_connect`,
  `handle_http`, `handle_tls_redirect` — including the SNI-blocked,
  ECH-rejected, and DNS-rebind-blocked paths); emits
  `(source_sandbox, host, port)` on every block.
- Defaults: capacity 1024 entries, rate limit 100 events / 60 s sliding
  window per source. Hostname-only (no paths, no headers, no payload data).
  IPs rejected. Empty hosts rejected. Trailing dots stripped, lowercased.
- Sibling of the existing `/egress/learned` allowed-observations buffer;
  mirrors its admin-token RBAC via the existing `protected` router layer
  in `main.rs` — no new auth path introduced.
- 14 new unit tests (`src/egress_blocked.rs`) + 2 endpoint integration
  tests (`tests/egress_blocked_endpoint.rs`).

### S12.b `phase2-s12-bd-policy-fetcher` — controller policy fetcher (status-only, feature-gated)

- New `controller/src/policy_fetcher.rs` — pulls signed OCI egress-allowlist
  artifacts via `oci-client`, verifies cosign signature + signer identity via
  `sigstore-rs`, re-validates canonical-form rules from
  `docs/internal/policy-canonical-format.md`. Result cached by digest with 1h TTL.
- `AllowlistVerified` condition surfaced on `KarsSandbox` status when
  `spec.networkPolicy.allowlistRef` is set and
  `KARS_FEATURE_SIGNED_ALLOWLIST=1`. Reasons: `Verified`,
  `SignerPolicyMissing`, `SignatureVerifyFailed`, `IdentityMismatch`,
  `CanonicalFormViolation`, `DigestMismatch`, `Unauthorized`, `NotFound`,
  `InvalidRef`. `Transient` errors preserve the prior condition (no flap).
- Status-only: `NetworkPolicy` continues to derive from inline
  `allowedEndpoints`. Authoritative-mode flip ships in S12.e.
- SignerPolicy still configured via env in S12.b
  (`KARS_SIGNER_FULCIO_ISSUERS`, `KARS_SIGNER_SAN_PATTERNS`);
  ConfigMap watcher ships in S12.d. With no SignerPolicy configured, the
  fetcher returns `SignerPolicyMissing` (intended fail-closed behavior).
- ACR auth via Workload Identity → ACR token-exchange flow implemented
  end-to-end in `acr_token_for_pull` (federated token → AAD → ACR refresh
  → ACR access). Falls back to `Anonymous` for non-ACR registries.
- New deps in `controller/Cargo.toml`: `sigstore = "0.13"` (cosign+verify+
  rustls-tls), `oci-client = "0.16"`, `idna = "1"`.
- New status helpers `build_running_status_patch_with_extras` /
  `running_status_matches_with_extras` lift the existing patch builder
  to accept additive Conditions while preserving idempotency.
- 29 new unit tests in `controller/src/policy_fetcher.rs`; controller
  test count 354 → 383. Workspace green; clippy clean; `cargo fmt` clean.

### S12.c — CLI `--sign` flag (egress allowlist artifact producer)

- New `cli/src/commands/egress/sign.ts` — canonical YAML serializer (matches `docs/internal/policy-canonical-format.md` byte-for-byte), `oras push` artifact uploader, `cosign sign` orchestrator (keyless / identity-token / keyed), `kubectl patch` of `KarsSandbox.spec.networkPolicy.allowlistRef`.
- New flags on `kars egress`: `--sign`, `--sign-mode <keyless|identity-token|keyed>`, `--sign-key <ref>`, `--registry`, `--repository`, `--no-sign`.
- Status: **non-authoritative** — inline `allowedEndpoints` remains the source of truth in this slice. The controller-side fetcher (S12.b) verifies the artifact and surfaces `AllowlistVerified`. The flip to authoritative ships in S12.e.
- Auto-mode-detection: keyless when TTY + no token; identity-token when `SIGSTORE_ID_TOKEN`/`OIDC_TOKEN` env present; keyed when `--sign-mode keyed`+`--sign-key` set.
- Fail-closed: signature push failure aborts the flow before patching the CR — no orphan refs on `KarsSandbox` resources.
- Requires `oras` and `cosign` in `$PATH`; clear actionable errors if missing.
- 41 new vitest tests across `cli/src/commands/egress/sign.test.ts` and `cli/src/commands/egress.test.ts`; CLI test count 354 → 395 (passing). Lint clean; typecheck clean; `npm run build` green.

### S12.a `phase2-s12-a-policyref-schema` — supply-chain policy foundations

**Pure schema PR.** Foundation for the S12 signed-egress-allowlist work. No
runtime/CLI/controller behavior change yet; existing CRs round-trip unchanged.

#### Added

- New `OciArtifactRef` struct in `controller/src/crd.rs` (`camelCase`,
  `JsonSchema`-derived, `PartialEq + Eq`) — generic shape for referencing a
  signed, content-addressed OCI artifact: `{ registry, repository, digest,
  artifactType }`. Sized to be reusable by future supply-chain-grade
  references (not just egress allowlists).
- New optional `KarsSandbox.spec.networkPolicy.allowlistRef: OciArtifactRef`
  field. Audit-only in S12.a — no consumer reads it yet. Becomes
  status-surfaced in S12.b behind `KARS_FEATURE_SIGNED_ALLOWLIST`,
  authoritative in S12.e.
- `docs/internal/policy-canonical-format.md` — byte-stable canonicalization rules
  for the v1 egress allowlist artifact (artifactType
  `application/vnd.kars.egress-allowlist.v1+yaml`). Locks down: IDNA
  2008 host normalization, explicit ports, `(host, port)` deduplication,
  lexicographic sort, `metadata.generation` for replay protection,
  forward-compat path for v2.
- Helm CRD schema for `allowlistRef` with required-field validation +
  digest regex (`^sha(256|384|512):[a-f0-9]+$`).

#### Tests

- `allowlist_ref_round_trips_through_camel_case_json` — locks in
  `artifactType` camelCase wire format.
- `allowlist_ref_omitted_when_none` — confirms backwards-compat: default
  `NetworkPolicyConfig` does not emit `allowlistRef`.

#### Decomposition note

S12 was re-scoped 2026-04-30 after rubber-duck critique. The original
single-slice plan is now S12.a–S12.g; this is slice (a). See plan.md §S12.

### S19.c `phase2-dockerfile-lint-fix` — restore Dockerfile Lint job to green

#### Fixed

- `sandbox-images/openclaw/Dockerfile.base`: the `set -o pipefail` shell
  builtin used to surface `openclaw doctor … | tail -40` failures is not
  POSIX (only bash/ksh), and Docker's default `RUN` shell is `/bin/sh`.
  hadolint's SC3040 fired on the previous S19.b commit. Replaced with a
  scoped `SHELL ["/bin/bash", "-o", "pipefail", "-c"]` directive around
  the doctor RUN, then restored `SHELL ["/bin/sh", "-c"]` so subsequent
  RUNs in the builder stage keep the default shell.
- `.github/workflows/ci.yml` Dockerfile Lint job: added `DL3062` to the
  hadolint ignore list. The Go builder stage installs blu/eightctl/gifgrep
  via `go install …@latest` intentionally (per inline comment — small
  static binaries that we want fresh on every base rebuild). The DL3062
  warning is new in the latest hadolint release; matches the team's
  existing convention of ignoring "pin versions" warnings for the
  intentionally-unpinned tools.

### S19.b `phase2-ci-image-cache-router-controller` — extend GHCR cache to router + controller

#### Refactored

- `.github/workflows/sandbox-base-publish.yml` → `.github/workflows/image-cache-publish.yml`.
  Generalised from a single-image publish to a 3-image matrix covering
  `sandbox-base`, `inference-router`, and `controller`. Each matrix branch
  conditionally runs only when its own paths changed (sandbox-base on
  `Dockerfile.base` + `vendor/sandbox-wheels/`; inference-router on
  `inference-router/` + `Cargo.{toml,lock}`; controller on `controller/` +
  `Cargo.{toml,lock}`). Workflow-dispatch ignores the path filter.

#### Fixed

- `container-scan` job in `.github/workflows/ci.yml` now also pulls the
  inference router image from GHCR when `inference-router/` and
  `Cargo.{toml,lock}` are unchanged, falling back to local build only as
  last resort. Matches the pattern already in place for the sandbox base
  image. Cuts PR-time Rust rebuild waste significantly (router compile is
  the longest individual step in the job).
- `sandbox-images/openclaw/Dockerfile.base` channel-dep sanity check
  removed. The previous attempt to assert that
  `/usr/local/lib/node_modules/openclaw/node_modules/{grammy,@discordjs/opus,
  @slack/bolt,@larksuiteoapi/node-sdk}` exists was incorrect: in OpenClaw
  2026.4.26 channel deps are *not* hoisted into the global tree at install
  time — they live under per-extension `dist/extensions/<channel>/node_modules/`
  and are surfaced via the `link_pkg` symlink block earlier in the same
  Dockerfile. The build-time assertion produced false negatives. Replaced
  with a simpler "trust openclaw doctor's exit code" approach: run
  `set -o pipefail`, run `openclaw doctor --fix` without `|| true` mask,
  log staging stats. Doctor's own success is the source of truth.

### S15.g.3 `phase2-cli-rename` — `@azure/kars` → `@kars/cli`

#### Refactored

- `cli/package.json` `name` field: `@azure/kars` → `@kars/cli`.
  Aligns with the existing `@kars/{runtime-openclaw,mesh,tests-compat,
  tests-conformance}` packages — the entire workspace now lives under one
  scope.
- Removed three stale entries from `cli/package.json` left behind by S15.g.1:
  `main: dist/plugin.js`, `types: dist/plugin.d.ts`, and
  `openclaw.extensions: ["./dist/plugin.js"]`. The CLI is a pure binary
  package (only `bin` is needed); the OpenClaw plugin entrypoint moved to
  the `@kars/runtime-openclaw` package in S15.g.1 and `cli/dist/plugin.js`
  has not been emitted since.
- Updated `.github/copilot-instructions.md` package-name reference.
- `cli/package-lock.json` regenerated with the new package name.
### S15.g.2 `phase2-skills-move` — OpenClaw skills relocated under runtime adapter

#### Refactored

- `cli/skills/` → `runtimes/openclaw/skills/`. SKILL.md is an OpenClaw-specific
  concept (each agent runtime adapter ships its own skill set), so the skills
  directory belongs alongside the OpenClaw runtime adapter package, not under
  the operator CLI. No content changes.

  Updated references:
  - `sandbox-images/openclaw/Dockerfile` (COPY src path)
  - `CONTRIBUTING.md` (top-level layout table)

### S19 `phase2-container-image-scan-fix` — sandbox base image build/pull resilience

#### Fixed

- **Container Image Scan** CI job (and any local rebuild of `sandbox-images/openclaw/Dockerfile.base`)
  no longer fails on `ERROR: openclaw doctor did not stage any node_modules under /opt/openclaw-stage`.

  Root cause: `openclaw` 2026.4.26+ now resolves all bundled-plugin runtime deps
  (telegram → grammy, discord → @discordjs/opus, slack → @slack/bolt, feishu →
  @larksuiteoapi/node-sdk, etc.) directly under `/usr/local/lib/node_modules/openclaw/node_modules/`
  via the global `npm install -g openclaw` step. As a consequence,
  `openclaw doctor --fix` reports `missing.length === 0` and exits successfully
  without creating a `<OPENCLAW_PLUGIN_STAGE_DIR>/openclaw-<version>-<hash>/`
  version directory. The previous strict count check (≥1 staged version dir)
  treated this success path as a failure.

  Fix in `sandbox-images/openclaw/Dockerfile.base`:
  - drop the `|| true` mask on `openclaw doctor` so real failures surface;
  - replace the "≥1 staged version dir" check with a positive sanity check
    that the four channel deps we ship resolve in the global openclaw tree;
  - treat 0 staged dirs as a non-failure (logged informationally).

#### CI

- New workflow `.github/workflows/sandbox-base-publish.yml` publishes the
  sandbox base image to GHCR (`ghcr.io/<owner>/<repo>-sandbox-base:latest`,
  `:<branch>`, `:sha-<short>`) on every push to `dev`/`main` that touches
  `sandbox-images/openclaw/Dockerfile.base` or `vendor/sandbox-wheels/`.
  Uses the auto-provided `GITHUB_TOKEN`; package should be marked **private**
  in GHCR settings to preserve current exposure surface.
- `container-scan` in `.github/workflows/ci.yml` now logs into GHCR with
  `GITHUB_TOKEN` and pulls the cached base image from there first, falling
  back to ACR, then to a local rebuild only as last resort. PRs no longer
  rebuild the entire base image from scratch (which transitively depended on
  upstream npm/network availability).

### S15.g.1 `phase2-runtime-package-split` — runtime adapter moved out of `cli/`

#### Refactored

- New top-level package `runtimes/openclaw/` (`@kars/runtime-openclaw`).
  The OpenClaw runtime adapter (formerly intermingled with the operator CLI
  under `cli/src/`) now lives in its own package, sibling to the future
  `runtimes/openai-agents/` and `runtimes/maf/` adapters that S10.A3+S10.A4
  will land. No code change inside the moved files.

  | Old path | New path |
  |---|---|
  | `cli/src/plugin.ts` | `runtimes/openclaw/src/index.ts` |
  | `cli/src/core/` | `runtimes/openclaw/src/core/` |
  | `cli/src/plugin.test.ts` | `runtimes/openclaw/src/index.test.ts` |
  | `cli/src/redact.test.ts` | `runtimes/openclaw/src/redact.test.ts` |
  | `cli/src/router-url.test.ts` | `runtimes/openclaw/src/router-url.test.ts` |
  | `cli/openclaw.plugin.json` | `runtimes/openclaw/openclaw.plugin.json` |

- New `runtimes/openclaw/package.json` (`@kars/runtime-openclaw`)
  + `tsconfig.json` mirroring the cli's compiler options. `main` /
  `openclaw.extensions` point at `dist/index.js` (was
  `dist/plugin.js`). Runtime deps narrowed to the actual surface
  (`@agentmesh/sdk`, `commander`); the operator-CLI-only deps
  (`@azure/identity`, `blessed`, `inquirer`, `node-pty`, `execa`,
  …) stay in `cli/package.json` only.
- `sandbox-images/openclaw/Dockerfile` updated to build from
  `runtimes/openclaw/` instead of `cli/`. The `cli-builder` stage
  now `COPY runtimes/openclaw/{package.json,package-lock.json,
  tsconfig.json,src/}` and runs `npm ci && npm run build` there;
  the runtime stage copies `runtimes/openclaw/dist/` →
  `/opt/kars-plugin/`. `cli/skills/` and `cli/policies/` are
  still copied at the same destination (S15.g.2 will move skills).
  The `policy-engine/profiles/` copy was removed from the
  `cli-builder` stage because it was only needed by cli's own build
  script (host-side `kars dev` seccomp staging) — the
  in-sandbox runtime adapter has no use for those profile JSONs.
- The misleadingly-named top-level `policy-engine/` directory has
  been renamed to `cli/profiles/`. It only ever contained a single
  seccomp JSON (no engine), and its only consumer is now
  `cli/src/commands/dev.ts` (host-side `kars dev`). cli's
  `build` script becomes `cp -r profiles dist/profiles`. CI scope
  regexes (`security-audit-required.sh`, `no-stubs.sh`,
  `no-custom-crypto.sh`) and docs (`README.md`,
  `docs/blueprints/06-sovereign-airgapped.md`,
  `docs/security-reviewers.md`, `docs/internal/security-audits/README.md`,
  `docs/competitive.md`, `docs/implementation-plan.md`,
  `docs/security.md`, `tests/conformance/specs/sandbox-isolation.spec.ts`,
  `tests/conformance/fixtures/README.md`) updated accordingly.
- `ci/loc-budget.yaml` repointed: the `plugin.ts` 7455 → 800
  budget entry now tracks `runtimes/openclaw/src/index.ts`.
- `.github/workflows/ci.yml` adds a new `Runtime OpenClaw Build &
  Test` job that runs `typecheck / lint / build / test / npm
  audit` for `runtimes/openclaw/` at parity with the existing
  `cli-build` and `mesh-plugin-build` jobs.

#### Verification

- `cd runtimes/openclaw && npx tsc --noEmit` clean; `npm run lint`
  23 warnings, 0 errors; `npm test -- --run` 100 passed (3 files);
  `npm run build` clean.
- `cd cli && npx tsc --noEmit` clean; `npm run lint` 16 warnings,
  0 errors; `npm test -- --run` 354 passed / 2 skipped (was 454 —
  100 plugin/redact/router-url tests followed the source files);
  `npm run build` clean.
- Sandbox image build path: `cli-builder` stage now operates on
  `/build/runtimes/openclaw/` and emits `dist/` at the same
  position the runtime stage's `COPY --from=cli-builder` reads.
  Skills + policies + vendored SDK overlay paths unchanged —
  S15.g.2 will move skills next.

#### §14.6 / §15 impact

- Pure architectural hygiene. No protocol surface change. Improves
  OSS-readiness — first-time readers can see at a glance that
  `cli/` is the operator tool and `runtimes/<adapter>/` is the
  in-sandbox plumbing. Unblocks S10.A3 (OpenAI Agents Python
  adapter) and S10.A4 (Microsoft Agent Framework adapter) to land
  cleanly under `runtimes/`.



#### Refactored

- `inference-router/src/routes/handoff/mod.rs` 870 → **658 LOC**
  (−212; under §4.2 cap of 800). The 209-LOC
  `handoff_succession` route handler — the `POST /agt/handoff/
  succession` body that signs the canonical succession message with
  the router's Ed25519 key and forwards it to the registry — extracted
  to sibling `inference-router/src/routes/handoff/succession.rs`
  (~232 LOC including imports + docstring). Function body
  byte-identical to the previous inline version; only `pub(super)`
  visibility added so the routes table in `mod.rs` can still reference
  it.

#### Verification

- `cargo build -p kars-inference-router` clean.
- `cargo clippy -p kars-inference-router --all-targets -- -D warnings` clean.
- `cargo test -p kars-inference-router --lib` 608 passed / 0 failed.



#### Refactored

- `cli/src/plugin.ts` 3233 → **2463 LOC** (−770, cumulative S15.f
  −4676). **§4.2 Phase 2 cap of 3000 LOC achieved** — plugin.ts is
  now 537 LOC under cap.
- The final closure-bound block inside `register()` — the Foundry
  `api.registerProvider` call, the `api.registerCli` registrar
  emitting `openclaw kars {status,connect,dev,logs}`, and the
  ~12 `api.registerCommand` slash-command (`/kars …`)
  definitions — extracted to `cli/src/core/commands/openclaw.ts`
  (~833 LOC). Command/tool bodies are byte-identical; closure
  capture is replaced with explicit `OpenClawCommandsDeps` threading
  (log, config, getFoundryProject, meshClient, identity, policy,
  trustStore, auditLogger, memorySyncBuffer, syncToFoundryMemory).
- All references to the module-level `foundryProject`,
  `agtMeshClient`, `agtIdentity`, `agtPolicy`, `agtTrustStore`,
  and `agtAuditLogger` mutables that this block read are replaced
  with late-bound accessor calls so that command handlers observe
  the current value at execution time, matching the pattern
  established in S15.f.8 / S15.f.9.

#### Verification

- `npx tsc --noEmit` clean; `npm run lint` 33 warnings (was 32 —
  one new pre-existing-style "import unused" warning for an
  identifier whose only consumer was the extracted block);
  `npm test -- --run` 454 passed / 2 skipped; `npm run build`
  clean.



#### Refactored

- `cli/src/plugin.ts` 4323 → **3233 LOC** (−1090, cumulative S15.f
  −3906, **§4.2 cap of 3000 only 233 LOC away**). The cluster of 11
  stateful AGT `api.registerTool` blocks (spawn lifecycle, mesh
  send/inbox/transfer, agent discovery, and live handoff) extracted
  to `cli/src/core/agt-tools/agt.ts` (~1130 LOC). Tool bodies are
  byte-identical; only closure capture is replaced.
- The `handoffProgress` mutable was promoted from a `let` declaration
  in `plugin.ts` to a shared holder object
  (`const handoffState: { current: HandoffProgress | null }`) so that
  the new module mutates it through a stable reference. Three
  former call sites in `plugin.ts` (the declaration and the
  `_runHandoffOrchestration` wrapper) updated accordingly.
- The local `safeJson` (already lifted to `core/safe-json.ts` in
  S15.f.8), `POD_DEAD_PHASES` constant, and `probeSubAgentAlive`
  helper that lived inside `register()` are now defined inside
  `core/agt-tools/agt.ts`. They were unreferenced anywhere else.
- The duplicate `interface HandoffProgress` block in `plugin.ts`
  was removed; the type is now imported once from
  `core/agt-handoff.ts`.

#### Tools moved (registered via `registerAgtTools(api, deps)`)

- `kars_spawn` / `kars_spawn_status` /
  `kars_spawn_destroy` / `kars_spawn_list`
- `kars_mesh_send` / `kars_mesh_inbox` /
  `kars_mesh_transfer_file` / `kars_discover`
- `kars_handoff_status` (always registered)
- `kars_handoff_request` / `kars_handoff_confirm`
  (gated on `AGT_REGISTRY_MODE === "global"`, same as before)

#### Deps surface (`AgtToolsDeps`)

`{ log, bannerAlreadyPrinted, inbox, meshClient, identity,
sandboxName, meshSend, handoffState, runHandoffOrchestration,
recordMeshSession }`. The three accessor callbacks (`meshClient`,
`identity`, `sandboxName`) are late-bound so tool execution always
observes the current value of `agtMeshClient` / `agtIdentity` /
`agtSandboxName` (these may rotate over the lifetime of a
session — e.g. on re-init or reconnect).

#### Operational invariants

- Tool surface unchanged (names, descriptions, parameter schemas,
  execute return shapes byte-identical).
- Sandbox image build path unchanged — `sandbox-images/openclaw/Dockerfile`
  COPYs `cli/src/` and `cli/dist/` as whole trees, so the new
  `core/agt-tools/agt.ts` ships into the sandbox automatically.
- AGT mesh wire format, KNOCK protocol, X3DH session establishment,
  trust scoring, audit logging — all unchanged.

#### Tests

- 454 pass / 2 skipped (unchanged); 32 lint warnings (was 30; +2 for
  the new module's `any` annotations, in line with previous slice
  growth). `tsc --noEmit`, `npm run lint`, `npm test`, `npm run build`
  all green on `dev` and on the new branch.

#### Audit

- `docs/internal/security-audits/2026-04-29-phase2-hotspot-plugin-cli-f9.md`
  documents the tool-by-tool extraction, the holder-object pattern
  for `handoffProgress`, and confirms zero attack surface change.



#### Refactored

- `cli/src/plugin.ts` 5071 → **4323 LOC** (−748, cumulative S15.f
  −2816, **78% to §4.2 cap of 3000**). Ten `api.registerTool` blocks
  (the nine `foundry_*` Foundry-shim tools + `http_fetch`) extracted
  to a new `cli/src/core/agt-tools/` directory:
  - `core/agt-tools/foundry.ts` — `registerFoundryTools(api, deps)`.
    Nine tools: `foundry_code_execute`, `foundry_image_generation`,
    `foundry_web_search`, `foundry_file_search`, `foundry_memory`,
    `foundry_conversations`, `foundry_evaluations`,
    `foundry_deployments`, `foundry_agents`. The bodies are
    byte-identical to the previous inline registrations; only the
    closure capture is replaced. `FoundryToolsDeps` threads `log`,
    `config` (for `config.model`), and a late-bound
    `getFoundryProject()` accessor — late binding is required because
    `initFoundry()` runs concurrently with `register()` and may
    complete after tool registration.
  - `core/agt-tools/http-fetch.ts` —
    `registerHttpFetchTool(api)`. The single `http_fetch` tool that
    routes outbound HTTP through the inference router's egress
    proxy.
  - `core/safe-json.ts` — the small `safeJson(obj, maxLen)` helper
    previously defined inline in `register()` lifted to a
    module-level utility so cluster modules import it directly.
- The cluster of 10 tools (~750 LOC) now appears in `plugin.ts` as
  two function calls: `registerHttpFetchTool(api)` +
  `registerFoundryTools(api, { log, config, getFoundryProject: () => foundryProject })`.

#### Operational invariants

- Tool names, parameters, descriptions, and execute-body semantics
  are unchanged — vendored extension manifest in
  `~/.openclaw-data/extensions/kars/` keeps surfacing the
  identical 10-tool list. Backward-compatible.
- No new mesh / spawn / handoff / OpenClaw-specific surface
  changes — those clusters remain in `plugin.ts` for S15.f.9.

#### Tests

- 454 pass / 2 skipped (unchanged); 30 lint warnings (unchanged).
  `tsc --noEmit`, `npm run lint`, `npm test`, `npm run build` all
  green on `dev` and on the new branch.
- Foundry tool integration paths exercised by existing
  `plugin.test.ts` suites; the extraction is a closure restructuring
  with no observable behaviour change.

#### Audit

- `docs/internal/security-audits/2026-04-29-phase2-hotspot-plugin-cli-f8.md`
  documents the tool-by-tool extraction and confirms zero attack
  surface change (same router endpoints, same parameters, same
  egress posture).



#### Refactored

- `cli/src/plugin.ts` 5598 → **5071 LOC** (−527, cumulative S15.f
  −2068, **69% to §4.2 cap**). The 531-LOC `_runHandoffOrchestration`
  background routine + its 7-LOC `_hp` progress-tracker helper
  extracted to `cli/src/core/agt-handoff.ts` (609 LOC).
- `HandoffDeps` bag threads the four pieces of plugin.ts state the
  function touches (`handoffProgress`, `agtInbox`, mesh client +
  identity accessors, the `meshSend` wrapper). `progress` and
  `inbox` pass by reference so mutations propagate identically to
  the original closure-captured behaviour.
- `_hp` becomes a closure inside `runHandoffOrchestration` that
  captures `progress` + `log` from `deps`; plugin.ts no longer needs
  its own `_hp`.
- No behavior change. Function body byte-identical apart from
  `agtMeshClient`/`agtIdentity` accessor calls and direct
  `nameToAmid`/`amidToName` imports from `core/amid-cache.ts`.

### S15.f.6 `phase2-hotspot-plugin-cli-f6` — plugin.ts in-process tool-loop extraction

#### Refactored

- `cli/src/plugin.ts` 6104 → **5598 LOC** (−506, cumulative S15.f
  −1541). The 521-LOC `processTaskWithTools` — the AGT sub-agent's
  in-process tool-calling loop — extracted to
  `cli/src/core/agt-task-loop.ts` (540 LOC).
- `TaskLoopDeps` bag threads the two pieces of plugin.ts state the
  loop reads / mutates (mesh client, handoff-interrupt flags); pure
  imports (`TASK_TOOLS`, `routerUrl`, `resolveAmidByName`,
  `sanitizeLog`) bind directly in the module.
- No behavior change. Single semantic shift: `resolveAmidByName`
  now called with the canonical 2-arg form `(name, routerUrl, opts?)`
  inside the new module since the plugin-scope wrapper is no longer
  reachable from `core/`.

### S15.f.5 `phase2-hotspot-plugin-cli-f5` — plugin.ts heartbeat + offload extraction

#### Refactored

- `cli/src/plugin.ts` 6488 → **6104 LOC** (−384, cumulative S15.f
  −1035). Two functional clusters extracted in one bundled PR
  (per the OSS-prep no-micro-PR mandate):
  - `core/agt-heartbeat.ts` — `recordMeshSession`, `agtReconnect`,
    `notifyInboxToMemory` (~156 LOC).
  - `core/agt-offload.ts` — `runOffloadTask`,
    `startProactiveOffloadIfNeeded` plus `OffloadDeps`/`RunOffloadOpts`
    interfaces (~339 LOC).
- plugin.ts keeps thin wrappers that capture the AGT singleton state
  via closure (`_offloadDeps()`); ~310 read/write sites elsewhere
  in plugin.ts are unchanged. Same dep-injection pattern as
  S15.f.3 mesh transport.
- No behavior change. `agtReconnect` mutates `agtConnected` via a
  `setConnected` callback (ES module live-binding constraint).

### S15.f.4 `phase2-hotspot-plugin-cli-f4` — plugin.ts task-tools array extraction

#### Refactored

- `cli/src/plugin.ts` 6648 → **6488 LOC** (−160, cumulative S15.f
  −651). The 11-tool OpenAI function-call descriptor array consumed
  by `processTaskWithTools` (offload / sub-agent LLM loop) extracted
  to `core/agt-task-tools.ts` as `TASK_TOOLS`. Pure data move; no
  closures, no captured variables.
- No behavior change.

### S15.f.3 `phase2-hotspot-plugin-cli-f3` — plugin.ts chunked mesh transport extraction

#### Refactored

- `cli/src/plugin.ts` 6890 → **6648 LOC** (−242, cumulative S15.f
  −491). The chunked-transport layer (`meshSend` +
  `meshHandleTransportMessage` + `pendingTransfers` Map + TTL
  cleanup + `MESH_*` constants + `PendingMeshTransfer` interface,
  ~265 LOC) extracted to `core/mesh-transport.ts`. Signal Protocol
  crypto stays in plugin.ts; this is purely the JSON-splitting wire
  layer.
- `meshSend` keeps a thin wrapper that captures `agtIdentity` so all
  14+ call sites stay byte-identical.
- No behavior change.

### S15.f.2 `phase2-hotspot-plugin-cli-f2` — plugin.ts native-agent delegate extraction

#### Refactored

- `cli/src/plugin.ts` 6974 → **6890 LOC** (−84, cumulative S15.f
  −249). `delegateToNativeAgent` (the AGT task-request → native
  OpenClaw agent dispatcher) extracted to
  `core/agt-task-delegate.ts`. Pure stdlib helper; zero plugin-internal
  dependencies.
- No behavior change.

### S15.f.1 `phase2-hotspot-plugin-cli-f1` — plugin.ts redact + AMID-cache extraction

#### Refactored

- `cli/src/plugin.ts` 7139 → **6974 LOC** (−165, 2.3% of pre).
  First slice of the S15.f plugin.ts decomposition train. Lifts the
  shared utility primitives — log-redaction helpers and the AMID
  resolver/cache — into `core/log-redact.ts` (40 LOC) and
  `core/amid-cache.ts` (213 LOC). `redactSecrets` re-exported from
  plugin.ts to preserve the legacy import surface. Resolvers take
  `routerUrl` as a parameter to avoid a circular dep.
- No behavior change.

### S15.e.7 `phase2-hotspot-operator-cli-e7` — operator.ts delete + connect dialog extraction (closes S15.e)

#### Refactored

- `cli/src/commands/operator.ts` 1027 → **859 LOC** (cumulative
  S15.e: 2894 → 859, **−2035**, 70.3% reduction). The `x`-key
  destroy-confirm dialog and the `Enter`-key connect-to-agent PTY
  session extracted to `operator/dialogs/{delete,connect}.ts`
  (~104 + ~158 LOC). Closes the S15.e operator.ts decomposition
  train.
- §4.2 800-LOC cap accepted at 859 (59 over) — the residual is the
  dashboard shell (state decls, widget construction, refresh poll
  loop, render orchestrator, keymap bindings), each component being
  inherently coupled to the surrounding closure.
- No behavior change.

### S15.e.6 `phase2-hotspot-operator-cli-e6` — operator.ts spawn-dialog extraction

#### Refactored

- `cli/src/commands/operator.ts` 1279 → **1027 LOC** (cumulative
  S15.e: 2894 → 1027, **−1867**). The `n`-key spawn-agent dialog
  (`draw`/`close`/`startEdit`/`launch`/`onKey`) extracted to
  `operator/dialogs/spawn.ts` (~295 LOC) via `SpawnDialogContext`.
  Modal flag passes through a `setDialogOpen(open)` callback.
- No behavior change.

### S15.e.5c `phase2-hotspot-operator-cli-e5c` — operator.ts header render extraction

#### Refactored

- `cli/src/commands/operator.ts` 1318 → **1279 LOC** (cumulative
  S15.e: 2894 → 1279, **−1615**). `renderHeader` + `healthSummary`
  extracted to `operator/render/header.ts` (~98 LOC) via
  `HeaderRenderContext`.
- No behavior change.

### S15.e.5b `phase2-hotspot-operator-cli-e5b` — operator.ts security + AGT render extraction

#### Refactored

- `cli/src/commands/operator.ts` 1586 → **1318 LOC** (cumulative
  S15.e: 2894 → 1318, **−1576**). `renderSecurity`, `renderAGTFull`,
  `renderAGT` and the `ok(v)` color-dot helper extracted to
  `operator/render/security.ts` (~287 LOC) via `SecurityRenderContext`.
- `renderAGTFull` is pure (no widget side-effects) so it takes
  positional args rather than a context.
- No behavior change.

### S15.e.5 `phase2-hotspot-operator-cli-e5` — operator.ts cluster + topology render extraction

#### Refactored

- `cli/src/commands/operator.ts` 1880 → **1586 LOC** (cumulative
  S15.e: 2894 → 1586, **−1308**). `renderTopology` (with nested
  `makeBox`/`fitVis`/`visualLen`/`statusIcon`) → `operator/render/topology.ts`
  (~199 LOC); `renderCluster` + `makeBar` → `operator/render/cluster.ts`
  (~143 LOC).
- Closure-captured `sandboxes`, `securityStates`, `topologyBox`,
  `clusterData`, `clusterNodeBox`, `clusterInfoBox` now injected via
  `RenderContext` interfaces. Two thin wrappers in operator.ts keep
  call-sites unchanged.
- Removed now-unused imports `NodeInfo`, `sumPrometheusCounter`.
- No behavior change. Lint 21 → 20.

### S15.e.4 `phase2-hotspot-operator-cli-e4` — operator.ts action helpers extraction

#### Refactored

- `cli/src/commands/operator.ts` 1960 → **1880 LOC** (cumulative
  S15.e: 2894 → 1880, **−1014**). Four egress action helpers extracted:
  `approveDomain`, `denyDomain`, `enforceEgress`, `learnEgress` →
  `cli/src/commands/operator/actions.ts` (116 LOC) via
  `createActions(ctx)` factory.
- Closure-captured `sandboxes` (reassigned per refresh) is now
  injected as a `getSandboxes()` getter; `activityLog` and
  `kubeContext` are passed by reference. No behavior change; bodies
  byte-identical.

### S15.e.3 `phase2-hotspot-operator-cli-e3` — operator.ts security + cluster fetcher extraction

#### Refactored

- `cli/src/commands/operator.ts` 2483 → **1960 LOC** (cumulative
  S15.e: 2894 → 1960, **−934**). Five remaining fetchers extracted:
  `fetchEgressDomains`, `fetchSecurityState`, `fetchAgtQuick` →
  `cli/src/commands/operator/fetchers/security.ts` (351 LOC);
  `fetchMeshHealth`, `fetchClusterHealth` →
  `cli/src/commands/operator/fetchers/cluster.ts` (188 LOC).
- Closure-captured `kubeContext`, `devMode`, and (for `fetchAgtQuick`)
  the cached `SecurityState` are now explicit parameters; call sites
  in `refresh()` updated. Mutation semantics preserved.
- No behavior change.
- Lint warnings dropped from 27 → 21.

#### Tests

- All 454 CLI tests pass; tsc / lint / build clean.

#### Audit

- `docs/internal/security-audits/2026-04-29-phase2-hotspot-operator-cli-e3.md`

### S15.e.2 `phase2-hotspot-operator-cli-e2` — operator.ts sandbox-list fetcher extraction

#### Refactored

- `cli/src/commands/operator.ts` 2739 → **2483 LOC** (cumulative
  S15.e: 2894 → 2483, −411). Sandbox-list fetchers
  (`fetchSandboxes`, `fetchSandboxesAKS`, `fetchSandboxesDocker`)
  extracted to `cli/src/commands/operator/fetchers/sandboxes.ts`
  (287 LOC). Also moved `kctl(args, context?)` helper to
  `operator/helpers.ts` so the new fetcher module can reuse it.
- Closure-captured `kubeContext` now passed as explicit parameter
  to AKS variant; semantics identical.
- No behavior change; bodies byte-identical.

#### Tests

- All 454 CLI tests pass; tsc / lint (27 baseline) / build clean.

#### Audit

- `docs/internal/security-audits/2026-04-29-phase2-hotspot-operator-cli-e2.md`

### S15.e.1 `phase2-hotspot-operator-cli-e1` — operator.ts type + helper extraction

#### Refactored

- `cli/src/commands/operator.ts` 2894 → **2739 LOC** — first
  sub-slice of the S15.e operator.ts decomposition train.
  Module-level types (`HealthState`, `SandboxInfo`, `EgressDomain`,
  `SecurityState`, `NodeInfo`, `ClusterHealth`, `MeshHealth`)
  extracted to `cli/src/commands/operator/types.ts` (128 LOC);
  module-level pure helpers (`timeSince`, `sumPrometheusCounter`)
  extracted to `cli/src/commands/operator/helpers.ts` (65 LOC).
- No behavior change; all declarations are byte-identical to the
  originals. §4.2 cap (800) not yet met — multi-PR sub-train.

#### Tests

- All 454 CLI tests pass; tsc / lint (27 baseline) / build clean.

#### Audit

- `docs/internal/security-audits/2026-04-29-phase2-hotspot-operator-cli-e1.md`

### S15.d.4 `phase2-hotspot-up-cli-d4` — up.ts sandbox bring-up extraction (caps S15.d at 766 ✅)

#### Refactored

- `cli/src/commands/up.ts` 1182 → **766 LOC** — final sub-slice of
  the S15.d up.ts multi-PR sub-train. Sandbox bring-up phase
  (federated credentials + Foundry RBAC + KarsSandbox CR + wait
  for Running + WebUI port-forward + deployment summary +
  `saveContext()`) extracted to
  `cli/src/commands/up/sandbox_bringup.ts` (482 LOC). Caller is a
  9-line dispatch.
- **§4.2 cap achieved for `up.ts`** (1849 → 766 over d.1-d.4;
  cap = 800).

#### Tests

- All 454 CLI tests pass; 2 skipped pre-existing. `tsc --noEmit`,
  `lint` (27 warnings, baseline-matched), `build` clean. No
  behavioral change — body moved verbatim.

#### Audit

- `docs/internal/security-audits/2026-04-29-phase2-hotspot-up-cli-d4.md`
  (sign-offs: Core ✅, Security ✅).

### S15.d.3 `phase2-hotspot-up-cli-d3` — up.ts AgentMesh deploy extraction

#### Refactored

- `cli/src/commands/up.ts` 1296 → 1182 LOC (sub-slice d.3 of the
  S15.d up.ts multi-PR sub-train; d.4 to follow). AgentMesh
  infrastructure deploy phase (Inspektor Gadget eBPF, relay +
  registry deployment, external-registry shortcut, optional AGIC
  ingress) extracted to `cli/src/commands/up/agentmesh_deploy.ts`
  (174 LOC). The result triple `{ registryMode,
  globalRegistryUrl, globalRelayUrl }` flows forward unchanged to
  the KarsSandbox CR creation step and `saveContext()`.

#### Tests

- All 454 CLI tests pass; 2 skipped pre-existing. `tsc --noEmit`,
  `lint` (27 warnings, baseline-matched), `build` clean. No
  behavioral change — body moved verbatim.

#### Audit

- `docs/internal/security-audits/2026-04-29-phase2-hotspot-up-cli-d3.md`
  (sign-offs: Core ✅, Security ✅).

### S15.d.2 `phase2-hotspot-up-cli-d2` — up.ts preflight extraction

#### Refactored

- `cli/src/commands/up.ts` 1660 → 1296 LOC (sub-slice d.2 of the
  S15.d up.ts multi-PR sub-train; d.3 + d.4 to follow). Preflight
  phase (auto-detect dev mode, cached-context prefill, banner +
  tool checks, Azure auth + subscription, interactive prompts,
  RBAC + provider preflight, SKU availability check, dry-run plan
  print) extracted to `cli/src/commands/up/preflight.ts` (392 LOC).
  Caller is a 4-line dispatch returning `{ rg }` or `null`
  (dry-run). Helper `isValidAzureHost` moved to the new module
  and re-exported for the deploy section.

#### Tests

- All 454 CLI tests pass; 2 skipped pre-existing. `tsc --noEmit`,
  `lint` (27 warnings, baseline-matched), `build` clean. No
  behavioral change — body moved verbatim.

#### Audit

- `docs/internal/security-audits/2026-04-29-phase2-hotspot-up-cli-d2.md`
  (sign-offs: Core ✅, Security ✅).

### S15.d.1 `phase2-hotspot-up-cli` — up.ts fast-upgrade extraction

#### Refactored

- `cli/src/commands/up.ts` 1849 → 1660 LOC (sub-slice d.1 of the
  S15.d up.ts multi-PR sub-train; further sub-slices d.2-d.4 will
  continue toward the §15 800-LOC cap). Self-contained
  `--upgrade` fast-path (cached-context Helm rerun + sandbox
  fed-cred sync) extracted to `cli/src/commands/up/fast_upgrade.ts`.
  Caller invokes via `await import("./up/fast_upgrade.js")` and
  returns immediately afterwards.

#### Tests

- All 454 existing CLI tests pass; 2 skipped. `tsc --noEmit`,
  `lint` (27 warnings, baseline-matched), `build` clean. No
  behavioral change — body moved verbatim.

#### Audit

- `docs/internal/security-audits/2026-04-29-phase2-hotspot-up-cli.md`
  (sign-offs: Core ✅, Security ✅).

### S15.c `phase2-hotspot-inference-router-routes` — inference.rs hotspot decomposition

#### Refactored

- `inference-router/src/routes/inference.rs` 1359 → 776 LOC (under
  §15 800-LOC cap). The 582-line `chat_completions` handler body
  (`POST /v1/chat/completions`) extracted to a new sibling module
  `inference-router/src/routes/chat_completions.rs` (604 LOC),
  registered as a private `mod` under `routes/mod.rs`. Retained
  in `inference.rs`: route-builders (`inference_routes`,
  `foundry_agent_routes`, `foundry_standalone_routes`) plus the
  smaller handlers (`completions`, `responses`, `embeddings`,
  `images_generations`, `images_generations_v1`, `list_models`,
  `list_deployments`, `foundry_proxy`).

#### Tests

- `cargo test --package kars-inference-router --lib`: **608
  passed; 0 failed**. `cargo build`, `cargo clippy --all-targets
  -- -D warnings`, `cargo fmt --all -- --check` all clean. No
  behavioral change — handler body moved verbatim, visibility
  raised from `async fn` to `pub(super) async fn`.

#### Audit

- `docs/internal/security-audits/2026-04-29-phase2-hotspot-inference-router-routes.md`
  (sign-offs: Core ✅, Security ✅).

### S15.b `phase2-hotspot-mesh-cli` — mesh CLI hotspot decomposition

#### Refactored

- `cli/src/commands/mesh.ts` 1583 → 667 LOC (under §15 800-LOC
  cap). Decomposed along natural seams into a fresh
  `cli/src/commands/mesh/` directory:
  - `mesh/identity.ts` (137 LOC) — `MeshIdentity` interface, AES-256-GCM
    at-rest key encryption, Ed25519 keypair + AMID derivation,
    base58 encode, identity file load/save (0o700 dir / 0o600 file).
  - `mesh/oauth.ts` (94 LOC) — OAuth callback HTTP server bound to
    `127.0.0.1`, `OAuthResult` shape, `escapeHtml` (CWE-79) and
    `sanitizeForLog` (CWE-117) helpers.
  - `mesh/health.ts` (127 LOC) — `killProcessesOnPorts`,
    `killStaleListeners`, `findDuplicateListeners`,
    `checkRegistryHealth`, `checkRelayHealth`.
  - `mesh/auth.ts` (221 LOC) — `mesh auth` subcommand body
    (`attachAuthSubcommand`).
  - `mesh/promote.ts` (409 LOC) — `mesh promote` subcommand body
    (`attachPromoteSubcommand`).
- Public re-export surface preserved; `mesh.test.ts` (28 tests)
  continues to pass without modification.

#### Tests

- All 454 existing CLI tests still pass; 2 skipped. `tsc --noEmit`,
  `npm run lint`, `npm run build` all clean. No behavioral change —
  every helper and subcommand action body moved verbatim.

#### Audit

- `docs/internal/security-audits/2026-04-29-phase2-hotspot-mesh-cli.md`
  (sign-offs: Core ✅, Security ✅).

### S15.a `phase2-hotspot-handoff-cli` — handoff CLI hotspot decomposition

#### Refactored

- `cli/src/commands/handoff.ts` 1119 → 798 LOC (under §15 800-LOC
  cap). Closure-captured helper bundle (router exec, AKS
  port-forward, admin-token resolution, Docker wake, CRD-read,
  credential rehydrate) and the `--status` / `--abort` branches
  extracted to `cli/src/commands/handoff/helpers.ts`. No
  behavioral change; closure captures simply migrate from
  action-scope to factory-scope.

#### Tests

- All 454 existing CLI tests still pass; 2 skipped. Build + lint
  clean. New module has no public test surface (its functions
  wrap shell side effects exercised by the existing handoff
  integration story).

#### Audit

- `docs/internal/security-audits/2026-04-29-phase2-hotspot-handoff-cli.md`.

### S7.E.2 `phase2-reconcile-duration-histograms` — reconcile latency + outcome counter

#### Added

- `kars_controller_reconcile_duration_seconds{crd_kind, outcome}`
  Histogram and `kars_controller_reconcile_total{crd_kind,
  outcome}` IntCounterVec on the controller's `:9091/metrics`
  surface. Closes the second half of S7.E (operator-craftsmanship
  observability per `docs/implementation-plan.md` §9 P0).
- `controller/src/metrics.rs::observe_reconcile(crd_kind, fut)` —
  thin generic wrapper threaded through every `Controller::run(...)`
  call site to record duration + outcome on completion. Generic
  over the reconciler's `Result<T, E>` so each crate keeps its own
  `ReconcileError` type unchanged.

#### Wired

- All 8 reconcilers — `reconciler/mod.rs` (KarsSandbox),
  `a2a_agent_reconciler.rs`, `kars_eval_reconciler.rs`,
  `kars_memory_reconciler.rs`, `inference_policy_reconciler.rs`,
  `mcp_server_reconciler.rs`, `pairing_reconciler.rs` (KarsPairing),
  `tool_policy_reconciler.rs`. Reconcile-fn bodies are untouched.

#### Tests

- 3 new unit tests in `metrics.rs`: success-outcome wiring,
  error-outcome wiring + non-pollution of the success row,
  Prometheus text-format render. Controller suite 349 → 352.

#### Audit

- `docs/internal/security-audits/2026-04-29-phase2-reconcile-duration-histograms.md`.

### S17.A `phase2-sca-permanent-rows` — npm audit as permanent CI gate

#### Added

- `.github/workflows/ci.yml` `cli-build` and `mesh-plugin-build`
  jobs now append `npm audit --audit-level=high` after the test
  step. JavaScript-side SCA now matches the Rust side's existing
  `cargo audit --deny warnings` posture.

#### Tests

- Pre-commit verification: both `cd cli && npm audit
  --audit-level=high` and `cd mesh-plugin && npm audit
  --audit-level=high` reported `found 0 vulnerabilities` against
  the current `package-lock.json` files.

#### Audit

- `docs/internal/security-audits/2026-04-29-phase2-sca-permanent-rows.md` —
  partial closure of §11.1 ("trivy + cosign-verify + SCA →
  permanent CI rows"). Cosign-verify deferred to S17.B once a
  direct dep starts publishing Sigstore signatures.

### S7.F `phase2-content-safety-floor` — Content-Safety floor admission

#### Added

- **`deploy/helm/kars/templates/admission-content-safety-floor.yaml`** —
  ValidatingAdmissionPolicy + Binding rejecting `InferencePolicy.spec.contentSafety.{hate,selfHarm,sexual,violence}` values that are *more permissive* than the cluster minimum (Azure Content Safety ordering: Safe < Low < Medium < High; lower ordinal = stricter floor).
- **`admission.contentSafetyFloor`** Helm values:
  `enabled` (default `true`), `minimum` (default `"Medium"`,
  validated at chart-render time against `Safe|Low|Medium|High`).
- Per-CR opt-out via `kars.azure.com/dev-only: "true"` label,
  consistent with the null-provider-block VAP convention.

#### Tests

- `helm lint` clean. `helm template` renders both the policy and
  the binding. Invalid `minimum` value fast-fails at template time
  with a clear message. No code-side test count change (controller
  349; CLI / router unchanged).

#### Audit

- `docs/internal/security-audits/2026-04-29-phase2-content-safety-floor.md`.

### S7.E `phase2-controller-metrics` — controller workqueue metrics

#### Added

- **`controller/src/metrics.rs`** — Prometheus counter registration:
  `kars_controller_reconcile_errors_total{crd_kind, error_class}`
  and `kars_controller_reconcile_retries_total{crd_kind}`. Helper
  `record_reconcile_error(...)` increments both. Bounded-cardinality
  labels (no CR names / namespaces in labels).
- **`controller/src/metrics_server.rs`** — minimal axum HTTP server
  exposing `/metrics` (Prometheus text format) and `/healthz`. Bind
  address overridable via `CONTROLLER_METRICS_ADDR` (default
  `0.0.0.0:9091`); opt out with empty string or `disabled`.
- Helm `controller-deployment.yaml` declares
  `containerPort: 9091, name: metrics`.

#### Changed

- All eight `error_policy` functions call
  `metrics::record_reconcile_error(...)` so a single Prometheus
  query can answer "are any reconcilers in failure loops right
  now?" without scraping logs.
- Controller `Cargo.toml` adds `axum = "0.8"`.

#### Tests

- 4 new unit tests; controller bin 345 → 349. Clippy + fmt + helm
  lint clean.

#### Audit

- `docs/internal/security-audits/2026-04-29-phase2-controller-metrics.md`.

### S7.D `phase2-requeue-jitter` — bounded jitter on reconcile-error requeues

#### Added

- **`controller/src/backoff.rs`** — pure jitter math
  `apply_jitter_factor(base, factor, sample) -> Duration` plus
  `with_jitter(Duration)` and `requeue_secs_with_jitter(u64)` helpers
  using `rand::rng()`. Default ±20% factor matches the
  `k8s.io/apimachinery/pkg/util/wait` convention. 9 unit tests.

#### Changed

- All seven controller `error_policy` functions now route requeue
  durations through `backoff::requeue_secs_with_jitter(...)` so two
  hundred CRs that hit the same transient API error don't retry on
  the same 30-second tick. Touched: `reconciler/mod.rs`,
  `pairing_reconciler.rs`, `mcp_server_reconciler.rs`,
  `tool_policy_reconciler.rs`, `a2a_agent_reconciler.rs`,
  `inference_policy_reconciler.rs`, `kars_memory_reconciler.rs`,
  `kars_eval_reconciler.rs`. Sandbox's
  `error_requeue_duration(error)` keeps its kind-based base (30s for
  `Kube`, 300s for `SerdeJson`); jitter applies after.

#### Tests

- Controller bin tests 336 → 345 (+9). Clippy `-D warnings` clean.

#### Audit

- `docs/internal/security-audits/2026-04-29-phase2-requeue-jitter.md` — single
  sub-slice in S7 craftsmanship train.

### S7.C `phase2-leader-election` — controller-wide leader election

#### Added

- **`controller/src/leader_election.rs`** — Kubernetes Lease
  (`coordination.k8s.io/v1`) gate so exactly one of the controller
  Deployment's `replicas: 2` pods reconciles at a time. Closes the
  doubled-write / doubled-event / doubled-Foundry-agent-create gap that
  the SSA `fieldManager` registry from S7.A left open. New module
  exposes the pure decision function `evaluate_lease(spec, identity,
  now) -> {Acquire, Renew, Yield(holder)}` plus the async I/O loop
  `acquire_and_hold(client, cfg, ready_tx)` that creates / patches the
  Lease and signals readiness on first acquisition. On renew failure
  the function returns an error so `main.rs` exits — standard
  fail-stop pattern; the pod restarts and a healthy replica re-elects.
- **Default-on, opt-out via `LEADER_ELECTION_ENABLED=false`** so dev /
  kind clusters running a single replica can skip the lease overhead.
  RBAC already in place from Phase 1 (mesh-peer's existing lease) so
  no manifest changes are required.

#### Changed

- `controller/src/main.rs` blocks reconciler spawn on a
  `oneshot::channel` until the lease is acquired; if the leader task
  exits before signalling readiness its `ready_tx` drops and the await
  observes `RecvError`, propagating the underlying error. The leader
  handle is added to the final `tokio::select!` so leadership loss
  terminates the process.

#### Tests

- 7 new unit tests on `evaluate_lease` covering all branches: missing
  spec, we-hold (fresh & expired), other-holder (fresh & expired),
  missing `renewTime`, defensive empty-holder.
- Controller bin tests: 329 → 336 (+7).

#### Audit

- `docs/internal/security-audits/2026-04-29-phase2-leader-election.md`.

### S7.B `phase2-conditions-ssa-leader-b` — Conditions matrix `Progressing` emission

#### Added

- **`Progressing` Condition** now emitted on every `KarsSandbox` status
  patch path: `build_running_status_patch` (`Progressing=False / Reconciled`),
  `build_degraded_status_patch` (`Progressing=False / <degraded-reason>`),
  and `build_runtime_unsupported_status_patch`
  (`Progressing=False / AdapterMissing`). The overlay path already
  emitted the full matrix in S8; this brings the other three paths to
  parity so `kubectl wait --for=condition=Progressing=False` resolves
  consistently across success / overlay / degraded / adapter-missing.
- **Upgrade-time back-fill regression test**
  `running_status_matches_returns_false_when_progressing_missing`: a
  pre-S7.B status carrying only `[Ready=True, RuntimeReady=True]` is
  now treated as stale by the idempotency guard so the new
  `Progressing` field is written on the first reconcile after
  controller upgrade, instead of being short-circuited as a no-op.

#### Changed

- `running_status_matches` and `runtime_unsupported_status_matches`
  extended to verify `Progressing=False` is present with the expected
  reason, mirroring the existing `Ready` / `RuntimeReady` checks.

#### Tests

- Controller bin tests: 328 → 329 (+1).

#### Audit

- `docs/internal/security-audits/2026-04-29-phase2-conditions-progressing.md`.

### S7.A `phase2-conditions-ssa-leader` — stable SSA field managers (first sub-slice)

#### Added

- **`controller/src/field_managers.rs`** — central registry of every
  Server-Side Apply `fieldManager` the controller emits. Each per-CRD
  reconciler (MCP / ToolPolicy / A2A / InferencePolicy / KarsMemory /
  KarsEval) and each subsystem (KarsSandbox / pairing / mesh-peer /
  provider-bridge) now sources its manager string from this single
  module. Eliminates the five bare `"kars-controller"` /
  `"kars-mesh-peer"` literals scattered across `reconciler/mod.rs`,
  `pairing.rs`, `pairing_reconciler.rs`, `mesh_peer/offload.rs`,
  `mesh_peer/pair.rs`.
- **`ALL_FIELD_MANAGERS`** registry slice + uniqueness invariant:
  `all_field_managers_are_unique`, `field_managers_use_namespaced_format`,
  `no_bare_kars_controller_string`, `legacy_provider_constants_match`
  tests (4 new — controller test count 324 → 328).
- **`providers::field_managers`** preserved as a backwards-compat
  re-export so legacy import paths keep working.

#### Changed

- `controller/src/reconciler/mod.rs` (13 SSA call sites) now uses
  `crate::field_managers::CLAWSANDBOX` (`kars-controller/karssandbox`).
- `controller/src/pairing.rs` + `pairing_reconciler.rs` (3 sites)
  use `crate::field_managers::PAIRING`.
- `controller/src/mesh_peer/offload.rs` + `pair.rs` (3 sites) use
  `crate::field_managers::MESH_PEER` (legacy string verbatim — no
  ownership migration on existing clusters).
- Per-CRD reconcilers (`mcp_server_reconciler`, `tool_policy_reconciler`,
  `a2a_agent_reconciler`, `inference_policy_reconciler`,
  `kars_memory_reconciler`, `kars_eval_reconciler`) now declare their
  `FIELD_MANAGER` const as a re-export of the central constant.

#### Out of scope (subsequent S7 sub-slices)

- S7.B Conditions matrix (Progressing step-wise emission)
- S7.C Leader election + predicated informers
- S7.D Backoff with jitter + reconcile-DAG cold-start
- S7.E Workqueue metrics + reconcile spans on `/metrics`
- S7.F VAP/MAP expansion (Content-Safety floor, posture-downgrade)

#### Audit

`docs/internal/security-audits/2026-04-28-phase2-conditions-ssa-leader.md`

---

### S10.A5 `phase2-runtime-cli` — operator-facing CLI surface for multi-runtime hosting

#### Added

- **`cli/src/runtime.ts`** — single source of truth for runtime
  helpers, mirroring the controller's `RuntimeKind` enum and
  `is_openclaw` polarity. Exports `flagToKind` (kebab-case →
  PascalCase wire format), `assertRuntimeWired` (rejects Tier-2 +
  unwired MAF .NET at the CLI boundary), `agentContainerName`
  (OpenClaw → `openclaw`, everything else → `agent`),
  `runtimeKindFromCr` (live-CR reader with safe `OpenClaw` fallback
  for legacy/unknown values), and `buildRuntimeBlock` (emits the
  variant-correct `spec.runtime` block).
- **`kars add --runtime <kind>`** — accepts `openclaw` (default),
  `openai-agents`, `microsoft-agent-framework`, `byo`. Tier-2 kinds
  rejected with discoverable error listing the wired set. BYO
  requires `--byo-image`; `--byo-contract-version` defaults to `v1`.
  MAF defaults `--maf-language python`; `dotnet` rejected client-side
  with explicit Phase 3 / upstream-blocker message.
- **`kars connect <name>`** — fetches the live KarsSandbox CR
  and addresses the correct container with `kubectl exec -c` based
  on `spec.runtime.kind`. Backward-compatible: legacy CRs without
  `spec.runtime` fall back to `openclaw`.
- **`kars list`** — adds a `RUNTIME` column showing each
  sandbox's `spec.runtime.kind` (defaults to `OpenClaw` for legacy
  CRs).
- **`cli/src/runtime.test.ts`** — 19 vitest unit tests covering
  flag mapping, wired/unwired gates, container-name polarity, CR
  reader fallbacks, and per-variant block shapes.

#### Tests

- CLI vitest: 435 → 454 passing (+19), 2 skipped (unchanged).
- `npx tsc --noEmit` clean; `npm run build` clean.
- No new lint diagnostics (26 pre-existing `plugin.ts` warnings unchanged).

#### Closes

- §14.6 column 11 (Multi-runtime hosting) **operator-accessible** —
  the value prop now reachable via `kars add --runtime <kind>`
  rather than hand-edited CRs.

---

### S10.A4 `phase2-runtime-microsoft-agent-framework` — second native runtime, flips column 11 fully ✓

#### Added

- **`plan_microsoft_agent_framework` producer** in
  `controller::reconciler::runtime` — replaces the
  `AdapterMissing("MicrosoftAgentFramework")` short-circuit landed in
  S10.A2. First producer to return `Result` (not `Ok` direct):
  language gate refuses `language: dotnet` via
  `RuntimePlanError::ShapeInvalid` with an upstream-blocker citation
  (AgentMesh.Sdk .NET, Phase 3). Reconciler dispatch surfaces this as
  the existing `Degraded / SpecInvalid` Conditions path.
- **`DEFAULT_MAF_PYTHON_IMAGE` constant** + `maf_python_default_image()`
  helper reading `MAF_RUNTIME_IMAGE` env override (whitespace-as-unset,
  same convention as S10.A3).
- **`RUNTIME_MAF_LANGUAGE` controller-default env** (non-reserved
  prefix — survives the deployment builder's reserved-prefix filter).
- **`sandbox-images/maf-python/`** — Dockerfile (Python 3.12 +
  `agent-framework>=0.1,<0.2` + `azure-identity` for the eventual AAD
  shim) + `entrypoint.sh` exporting `OPENAI_BASE_URL`,
  `AZURE_OPENAI_ENDPOINT`, `KARS_PLATFORM_MCP_URL` — all pointed
  at the router sidecar. Image declares
  `LABEL org.kars.runtime.contract="v1"` and
  `LABEL org.kars.runtime.kind="MicrosoftAgentFramework"`.
- 9 new controller tests (315 → 324, all green): default Python
  image, explicit Python success, dotnet → ShapeInvalid (with msg
  assertions for upstream-blocker + Phase 3), entrypoint propagation,
  controller-default + user `extra_env` merge, user-extra-wins on
  conflict, env-override image (set + whitespace-as-unset), dispatcher
  arm wiring (Python success + dotnet rejection).

#### Changed

- **`plan_returns_adapter_missing_for_each_unwired_non_openclaw_kind`**
  — drops the `MicrosoftAgentFramework` case (now wired); only 3
  Tier-2 placeholders remain (`SemanticKernel`, `LangGraph`,
  `Anthropic`).

#### §14.6 column 11 — Multi-runtime hosting → fully ✓

S10.A4 closes the column-11 bar:

- ✓ OpenAI Agents Python adapter (S10.A3)
- ✓ MAF Python adapter (this slice)
- ✓ BYO end-to-end (S10.A2.b)
- ✓ OverlayMode for sigs/agent-sandbox (S8)
- ✓ kagent migration via `kars migrate from-kagent` (S9.3)

#### Deferred

- **In-pod adapter Python package** (`kars-runtime-maf-python`
  PyPI) — AAD shim (`DefaultAzureCredential` → bearer-on-router),
  `AZURE_OPENAI_ENDPOINT` rewriting, AGT-init compat, MAF-specific
  MCP client glue, OTel SDK wiring. Immediate follow-up.
- **MAF .NET path** — Phase 3, blocked on AgentMesh.Sdk .NET upstream
  availability. Refused at producer time with `ShapeInvalid` rather
  than mis-imaged.
- **Class B mesh / spawn / handoff** — upstream-blocked
  (AgentMesh-Python). Foundry-shim access via S10.B platform MCP
  unaffected.

#### Audit doc

- `docs/internal/security-audits/2026-04-28-phase2-runtime-microsoft-agent-framework.md` —
  scope, threat model, hard-rule checklist, column-11 closure proof,
  AGT upstream-dependency note, two sign-off slots.

### S10.A3 `phase2-runtime-openai-agents` — first non-OpenClaw native runtime

#### Added

- **`plan_openai_agents` producer** in
  `controller::reconciler::runtime` — replaces the `AdapterMissing`
  short-circuit landed in S10.A2 with a real
  `RuntimeDeploymentPlan` for `RuntimeKind::OpenAIAgents`. Resolves
  the adapter image via `DEFAULT_OPENAI_AGENTS_IMAGE` (default
  `karsacr.azurecr.io/kars-runtime-openai-agents:latest`)
  with `OPENAI_AGENTS_RUNTIME_IMAGE` env override (whitespace
  treated as unset). Propagates `python_version` →
  `RUNTIME_PYTHON_VERSION` env (non-reserved prefix so it survives
  the deployment builder's reserved-prefix filter), merges user
  `extra_env` on top, passes `entrypoint` through as the container
  command, round-trips `agent_code` for the eventual
  `oci`/`git` mount path.
- **`sandbox-images/openai-agents/` scaffolding** — Dockerfile (Python
  3.12 + `openai-agents>=0.1,<0.2`) + `entrypoint.sh` exporting
  `OPENAI_BASE_URL=http://127.0.0.1:8443/openai/v1` (router sidecar
  is the only LLM endpoint allowed by NetworkPolicy + egress-guard)
  and `KARS_PLATFORM_MCP_URL=http://127.0.0.1:8443/platform/mcp`
  (S10.B platform MCP server: every runtime gets the 9 Foundry shim
  tools for free). Image declares
  `LABEL org.kars.runtime.contract="v1"` so the existing BYO
  contract verifier recognises it.
- 8 new controller tests (315/315 green): default image, env-override
  image (set / unset / whitespace-as-unset), `python_version` →
  `RUNTIME_PYTHON_VERSION`, `extra_env` merge, user-extra-wins on
  conflict, `entrypoint` → command propagation, `agent_code`
  round-trip, dispatcher arm wiring.

#### Changed

- **Reconciler `is_byo` flag generalised to `is_openclaw`** (positive
  polarity). `RuntimeKind::OpenAIAgents` now flows through the same
  generic-runtime container shape as BYO: container name `agent`
  (not `openclaw`), no OpenClaw-specific env (`OPENCLAW_MODEL`,
  `OPENCLAW_GATEWAY_TOKEN`, `FOUNDRY_DEPLOYMENTS`, `FOUNDRY_AGENT_ID`,
  `FOUNDRY_AGENT_TOOLS`), no admin-token mount. The OpenClaw vs
  generic split established for BYO in S10.A2.b is the single
  branching point; adding OpenAIAgents required no parallel flag.
- **`AdapterMissing` log message updated** — track now reads
  `BYO=S10.A2.b, OpenAIAgents=S10.A3 (wired), MAF=S10.A4`.
- **`plan_returns_adapter_missing_for_each_unwired_non_openclaw_kind`**
  — drops the `OpenAIAgents` case (now wired); four cases remain
  (`MicrosoftAgentFramework`, `SemanticKernel`, `LangGraph`,
  `Anthropic`).

#### Deferred

- **In-pod adapter Python package** (`kars-runtime-openai-agents`
  PyPI) — AAD shim for Azure OpenAI, `AZURE_OPENAI_ENDPOINT`
  rewriting based on `InferencePolicy`, AGT-init compat, OTel SDK
  wiring. The Dockerfile + entrypoint scaffolding is contract-labelled
  but does not yet consume the adapter; immediate follow-up before
  the slice closes.
- **Class B mesh / spawn / handoff tools** — blocked on
  AgentMesh-Python upstream availability
  (`docs/internal/agt-upstream-asks.md` §3). S10.A3 ships
  Foundry-shim access only via S10.B; mesh tools deliberately absent
  rather than reimplemented.
- **Reference example app + e2e Kind test + negative-egress
  assertion** — fold into S10.A4 (MAF) where ≥2 native runtimes
  share the e2e harness investment.

#### Audit doc

- `docs/internal/security-audits/2026-04-28-phase2-runtime-openai-agents.md` —
  scope, threat model, hard-rule checklist, AGT upstream dependency
  note, two sign-off slots.

### S10.B `phase2-platform-mcp-server` — runtime-agnostic Foundry-shim discovery surface

#### Added

- **New `POST /platform/mcp` endpoint** — runtime-agnostic Foundry-shim
  discovery surface, mounted unconditionally on the inference router.
  MCP 2025-03-26 Streamable HTTP envelope, same JSON-RPC pipeline as
  `/mcp`. Loopback-only by virtue of the router's `127.0.0.1:8443`
  bind; single-tenant by construction (one agent per pod); no OAuth
  layer (rationale in the audit doc §5).
- **`mcp::PlatformDispatcher`** — implementation of `ToolDispatcher`
  publishing the canonical 9-tool Foundry catalog: `foundry.web_search`,
  `foundry.code_execute`, `foundry.file_search`, `foundry.memory`,
  `foundry.image_generation`, `foundry.conversations`,
  `foundry.evaluations`, `foundry.deployments`, `foundry.agents`.
  Schemas mirror `cli/src/plugin.ts` lines 662–735 + 6104–6347 verbatim
  so OpenClaw plugin authors migrating to platform MCP keep the same
  input shapes.
- **`McpRouteState::platform()`** + **`platform_mcp_route()`** —
  associated constructor and route function alongside the existing
  `standard()` + `mcp_route()` pair. Reuses the same handler, same
  pipeline, same session-id minter; only the path and the injected
  dispatcher differ.
- **`build_platform_mcp_router()`** in `main.rs` — mounts
  `/platform/mcp` next to `build_mcp_router()` in the axum tree.

#### Changed

- `inference-router/src/mcp/mod.rs` — re-exports `PlatformDispatcher`
  and `foundry_tool_catalog`.
- `inference-router/src/routes/mod.rs` — re-exports `platform_mcp_route`
  alongside `mcp_route` and `protected_mcp_route`.

#### Status: discovery surface only

This slice ships the **catalog + dispatch seam**. Every `tools/call`
for a catalogued tool returns a structured JSON-RPC `result` with
`isError: true` and a deferred-wiring marker (`"S10.B"` + tool name).
Per-tool upstream wiring to Azure AI Foundry lands in follow-up slices
`S10.B.1..S10.B.9`. The shape mirrors S10.A2's "controller dispatch
seam without runtime wiring" — runtime adapters (S10.A3 OpenAI Agents
Python, S10.A4 Microsoft Agent Framework) can validate discovery
against this surface immediately while we sequence the per-tool work.

The current synchronous `ToolDispatcher::invoke` trait makes per-tool
async upstream calls a separate decision (async-trait conversion vs
parallel `AsyncToolDispatcher`); deferring that decision to the
follow-up slices keeps this slice strictly additive.

#### Tests added

- **`mcp::platform`**: 7 tests (catalog identity, schema validity,
  deferred-wiring shape, unknown-tool path, argument-agnosticism,
  trait-object safety, default-matches-standard).
- **`routes::mcp::tests::platform_*`**: 6 tests (state-builds,
  initialize round-trip, `tools/list` returns all 9, `tools/call`
  returns `result.isError:true` with slice id, `GET` returns 405 +
  `Allow: POST`, unknown-tool returns JSON-RPC error envelope).
- 608/608 router lib tests pass (was 595 before this slice). Clippy
  clean (`-D warnings`). `cargo fmt --check` clean.

#### Why this slice

`cli/src/plugin.ts` (7,140 LOC) is a Node.js OpenClaw plugin and
cannot serve OpenAI Agents Python (S10.A3) or Microsoft Agent
Framework (S10.A4) runtimes — those agents speak Python and load
tools through their own runtime-native mechanisms. The runtime-agnostic
way to expose the same affordances is **MCP**: every modern agent
runtime ships an MCP client out of the box. By mounting these tools
at `/platform/mcp` and pointing each adapter's MCP client at
`127.0.0.1:8443/platform/mcp`, every runtime gets the same Foundry
affordances with zero adapter code.

This is **Class A** of the OpenClaw-plugin three-class survey
(see `docs/internal/agt-upstream-asks.md` §4 and the
S10-runtime-agnostic-rule note in `plan.md` S10): pure HTTP shims
with no E2E concern, no AGT crypto, no per-runtime crypto state.
**Class B (mesh / spawn / handoff) and Class C (OpenClaw slash
commands) are explicitly out of scope** — Class B stays per-runtime
riding upstream AgentMesh SDK in each language; Class C stays
OpenClaw-only.

#### Audit doc

- `docs/internal/security-audits/2026-04-28-phase2-platform-mcp-server.md`
  (existing-implementation survey, threat model, OAuth-rationale,
  test inventory, §0.2 hard-rule checklist).

### S10.A2.b `phase2-multi-runtime-byo` — BYO end-to-end deployment + `raw_env`

#### Added
- **`RuntimeDeploymentPlan.raw_env: Vec<serde_json::Value>`** —
  captures structural env entries (e.g. `valueFrom: secretKeyRef:`)
  from BYO `spec.runtime.byo.env`. Static `value:` entries continue
  to flow via `runtime_extra_env: BTreeMap<String,String>` (S10.A2).
- **`plan_byo()` populates `raw_env`** from any env entry the static
  flattener skipped — the existing reserved-prefix / NUL / dup name
  filter applies to `raw_env` entries' `name` field; the
  `valueFrom` payload renders verbatim.
- **`build_runtime_plan_dispatches_byo_to_producer`** unit test
  asserting `RuntimeKind::BYO` no longer returns `AdapterMissing`.

#### Changed
- **`RuntimeKind::BYO` now routes through `Ok(plan_byo(cfg))`** in
  `build_runtime_plan` (was `AdapterMissing`). BYO sandboxes get
  end-to-end Pod deployment.
- **Reconciler `mod.rs`** gained `is_byo` flag derived from
  `runtime_spec.kind`. The following env entries are skipped when
  `is_byo`: `OPENCLAW_MODEL`, `OPENCLAW_GATEWAY_TOKEN`,
  `FOUNDRY_DEPLOYMENTS`, `FOUNDRY_AGENT_ID`, `FOUNDRY_AGENT_TOOLS`.
  Critical: `OPENCLAW_GATEWAY_TOKEN` references Secret
  `gateway-token` which is OpenClaw-namespace-scoped — BYO
  referencing it would `CreateContainerConfigError`.
- **Agent container extracted** into a `let agent_container = json!`
  binding before the deployment macro. Conditional fields:
  `name: "agent"` (BYO) vs `"openclaw"` (OpenClaw); port 18789 only
  when `!is_byo`; admin-token volumeMount only when `!is_byo`;
  `command` / `args` set from `plan.command` / `plan.args` when
  `Some(...)`.
- **`raw_env` consumption block** added in the reconciler after the
  static `runtime_extra_env` block. Defensive skip on entries
  missing `name`.
- Renamed
  `plan_returns_adapter_missing_for_each_non_openclaw_kind` →
  `plan_returns_adapter_missing_for_each_unwired_non_openclaw_kind`
  (BYO removed from cases vec; remaining unwired kinds:
  `OpenAIAgents`, `MicrosoftAgentFramework`).

#### Tests
- 307/307 controller tests pass (was 306 in S10.A2; +1 new
  dispatcher test).
- `cargo clippy --package kars-controller --all-targets -- -D
  warnings` clean.
- `cargo fmt --all -- --check` clean.

#### Audit
- `docs/internal/security-audits/2026-04-28-phase2-multi-runtime-byo.md`
  (threat model: gateway-token escape attempt, container-name
  divergence, raw_env reserved-prefix coverage, post-deploy patch
  compatibility).

#### Follow-ups not in this slice
- S10.A3 (`phase2-runtime-openai-agents`) — first runnable
  non-OpenClaw runtime; will exercise BYO-shaped deployment path
  with a real Python 3.12 image; first multi-runtime e2e Kind test.
- S10.A4 (`phase2-runtime-microsoft-agent-framework`) — flips §14.6
  column 11 fully ✓.
- S10.B (`phase2-platform-mcp-server`) — Foundry-shim platform MCP
  server in router. Should ship before S10.A3/A4 so adapters are
  trivial.

### S10.A2 `phase2-multi-runtime-dispatch` — `RuntimeDeploymentPlan` dispatch seam

#### Added
- **`controller/src/reconciler/runtime.rs`** (NEW, ~520 lines, 12 unit
  tests) — `RuntimeDeploymentPlan` (kind_str / image / command / args /
  runtime_extra_env / agent_code / byo_contract_version),
  `RuntimePlanError::{AdapterMissing, ShapeInvalid}`,
  `validate_runtime_shape()` defensive guard mirroring the 7 helm CEL
  rules (covers CEL-disabled apiservers per plan §S10.A1 rubber-duck #7),
  `build_runtime_plan()` dispatcher, `plan_openclaw()` producer (image
  fallback to controller default + extra_env carry-through),
  `plan_byo()` producer (image / command / args / contract version +
  flattens static `value:` env entries; structural `valueFrom` entries
  reserved for the A2.b deployment builder). `kind_str()` free helper
  is the single source of truth for the wire-format runtime kind
  string used in status patches and log fields.
- Reconciler `mod.rs` consumes the plan: `runtime::build_runtime_plan`
  replaces the inline AdapterMissing match, `plan.image` replaces the
  inline image fallback in the deployment builder, `plan.runtime_extra_env`
  replaces the direct `openclaw_config.extra_env` consumption (reserved
  prefix / NUL-byte / duplicate filtering preserved exactly).
- New `RuntimePlanError::ShapeInvalid` variant routes to a fresh
  `Degraded / SpecInvalid` status path (300 s requeue) — distinct from
  AdapterMissing's `RuntimeReady=False / AdapterMissing` so operators
  can tell "controller doesn't know this runtime yet" apart from
  "this CR is structurally malformed and CEL admission would have
  rejected it".

#### Tests
- **+12 producer/dispatcher tests** in `runtime.rs` covering wire-format
  stability, defensive shape validation (each Tier-1 + Tier-2 variant,
  both directions), OpenClaw plan production (image fallback +
  extra_env carry-through), AdapterMissing for all 6 non-OpenClaw kinds
  (incl. BYO short-circuit until A2.b), shape rejection before
  dispatch, BYO producer round-trip, BYO valueFrom env handling.
- 306 / 306 controller tests green (was 293 after S10.A1 + 1 new ignored
  cleanup; net +12 from this slice).

#### Behaviour preservation
- A2 is a **structural seam only**. For OpenClaw the runtime path is
  byte-for-byte equivalent to A1 (same image resolution, same env
  ordering, same reserved-prefix filter). For non-OpenClaw kinds the
  AdapterMissing skip is preserved exactly (same status condition,
  same 300 s requeue). BYO end-to-end deployment (split container
  builder + registry-side `org.kars.runtime.contract=v1` label
  check) is deferred to S10.A2.b.

### S10.A1 `phase2-multi-runtime-crd` — `spec.openclaw` → `spec.runtime` discriminated union

#### Added
- **`controller/src/crd.rs`** — new `RuntimeSpec` block with
  `kind: OpenClaw|OpenAIAgents|MicrosoftAgentFramework|SemanticKernel|LangGraph|Anthropic|BYO`
  discriminator and per-variant config (`openclaw`, `openaiAgents`,
  `microsoftAgentFramework`, `semanticKernel`, `langGraph`, `anthropic`,
  `byo` with required `contractVersion` + nested `agentCode` exactly-one
  `oci|git`); `KarsSandboxStatus.runtime_kind` field surfaces the
  reconciled kind for `kubectl get karssandbox -o wide` (printer column
  `Runtime`). Tier-1 variants (`OpenClaw` / `OpenAIAgents` /
  `MicrosoftAgentFramework`) get controller adapters in S10.A3/A4;
  Tier-2 placeholders (`SemanticKernel` / `LangGraph` / `Anthropic`)
  parse with full schema (no breaking change later) but the controller
  stamps `RuntimeReady=False / AdapterMissing` until adapters land.
  11 round-trip tests assert each variant deserialises in isolation
  and rejects shape conflicts.
- **`deploy/helm/kars/templates/crd.yaml`** — schema mirror with 7
  CEL `XValidation` bidirectional rules (`(self.kind=='OpenClaw') ==
  has(self.openclaw)` etc., one per variant) plus nested AgentCodeRef
  exactly-one CEL on every variant that carries agent code. Printer
  column `Runtime` added; `spec.required` now includes `runtime`.
- **`RuntimeReady` Condition + `AdapterMissing` reason** — new well-known
  vocabulary in `controller/src/status/conditions.rs`. `RuntimeReady=True/Reconciled`
  surfaces on the running Pod path; `RuntimeReady=False/AdapterMissing`
  surfaces when a CR declares a runtime kind whose adapter is not yet
  wired (S10.A3/A4 territory).
- **`build_runtime_unsupported_status_patch` + `runtime_unsupported_status_matches`
  + `stamp_runtime_unsupported`** — new status-helper trio in
  `controller/src/status/mod.rs`. The reconciler refuses to create a
  Deployment when `spec.runtime.kind ∈ {OpenAIAgents, MicrosoftAgentFramework, BYO}`
  in this build (no fall-through to `ctx.sandbox_image` per plan §S10.A1
  rubber-duck #2), stamps `Degraded` + `Ready=False` + `RuntimeReady=False`
  all with `Reason=AdapterMissing`, and requeues every 5 min. 5 new
  unit tests cover stamp/idempotency/timestamp-preservation.

#### Changed (BREAKING — no installed base; in-place v1alpha1 edit, no v1alpha2 cut)
- **`spec.openclaw` → `spec.runtime.openclaw`** across every CRD-emitting
  and CRD-reading site:
  - Controller: `mesh_peer/offload.rs` (cloud offload spawn path,
    including `OFFLOAD_*` extraEnv injection now writes
    `spec.runtime.openclaw.extraEnv`); `reconciler/mod.rs` (reads
    `spec.runtime.openclaw`).
  - CLI emitters: `cli/src/commands/{add.ts,up.ts}`,
    `cli/src/commands/convert.ts` (bidirectional, with hard-fail on
    `runtime.kind != "OpenClaw"` for the `→ upstream Sandbox` direction —
    no upstream shape exists for non-OpenClaw runtimes),
    `cli/src/migrate/from_kagent.ts`, `cli/src/commands/migrate.ts`
    `--image` help text.
  - CLI readers: `cli/src/commands/handoff.ts` (model inheritance).
  - Examples (6 yamls): `examples/{basic,confidential,telegram}-agent/karssandbox.yaml`
    and `examples/demo-clawshield/{fabrikam-legal,contoso-bank,northwind-trade}-agent.yaml`.
  - Compat fixtures (2 yamls): `tests/compat/fixtures/null-provider-{prod-denied,devonly-ok}.yaml`.
- **`build_running_status_patch` / `running_status_matches` /
  `build_overlay_status_patch` / `overlay_status_matches`** signatures
  now take `runtime_kind: &str` as the trailing argument. The patches
  emit `status.runtimeKind` and append a `RuntimeReady` Condition
  (`True/Reconciled` for running, `False/OverlayMode` for overlay).
  Stamping `runtimeKind` and the new Condition *inside* the existing
  patch (rather than via a separate `patch_status` call) avoids a
  merge-patch array overwrite that would erase the new Condition — see
  plan §S10.A1 rubber-duck #1.

#### Deferred to S10.A2
- `RuntimeDeploymentPlan` per-variant dispatch struct in
  `controller/src/reconciler/runtime.rs` (single seam consuming one plan
  per kind so we don't grow N parallel small helpers).
- Per-variant image / entrypoint / env / `agentCode` mount resolution.
- BYO contract verifier (`org.kars.runtime.contract=v1` label
  check; `RuntimeReady` Condition reflects compliance).
- `validate_runtime_shape` defensive guard mirroring the CEL rules in
  case of CRD downgrade.

### S1 `phase2/mcp-reconciler` — full McpServer reconciler + JWKS pattern

#### Added
- **`controller/src/mcp_server_reconciler.rs`** — full reconciler for the
  `McpServer` CRD (Phase 1 shipped schema-only). Generates an Ed25519 signing
  keypair (raw 32-byte form, mirroring `mesh_peer/mod.rs::MeshIdentity::generate`
  to avoid pulling the `pkcs8` feature on `ed25519-dalek`), persists it in a
  Secret of type `kars.azure.com/mcp-signing-key` with a `kid` annotation,
  fetches the issuer's JWKS via OpenID Discovery (`/.well-known/openid-configuration`
  → `jwks_uri`, https-only, 10s timeout), and caches the JWKS as a ConfigMap
  named `mcp-{name}-jwks`. Pluggable `JwksFetcher` trait keeps tests
  network-free.
- **Finalizer `kars.azure.com/mcpserver-cleanup`** — cascades Secret +
  ConfigMap deletion before the CR is removed.
- **Status surface extended** — new `signing_key_ref` and `jwks_config_map_ref`
  `LocalObjectRef` fields on `McpServerStatus`; reuses the
  `status/conditions.rs` vocabulary (`Ready` / `Progressing` / `Degraded`)
  shipped in Phase 1.
- **Server-Side Apply throughout** — reconciler uses field manager
  `kars-controller/mcp` per §10.4 #1; lays the SSA pattern S2 (ToolPolicy)
  and S3 (A2AAgent) reuse.
- **Helm CRD mirror** — `deploy/helm/kars/templates/crd-mcpserver.yaml`.
  `controller/src/helm_drift.rs` enforces no drift between the Rust
  `mcp_server_crd()` definition and the helm template via a unit test that
  fails the build on divergence; a one-shot `DUMP_MCP_CRD_YAML=1` test is
  used to regenerate the helm template on intentional schema changes.
- **Inference-router `/mcp` mount** — `inference-router/src/main.rs` now
  selects between the dev `routes::mcp_route()` and OAuth-2.1-gated
  `routes::protected_mcp_route()` based on `MCP_PRODUCTION_MODE` +
  `MCP_JWKS_PATH` + `MCP_OAUTH_AUDIENCE` env vars (set by the controller when
  it mounts the JWKS ConfigMap into the router pod). On a malformed
  production-mode configuration the router refuses to mount `/mcp` rather
  than silently falling back to the unauthenticated dev route — operators
  see a startup-time error instead of a quietly unauthenticated MCP route.
- **`OAuthVerifierConfig::from_jwks_file`** — new constructor on the Phase 1
  OAuth 2.1 verifier so the router can load a JWKS from a controller-mounted
  file instead of a remote URL.
- **Audit doc** — `docs/internal/security-audits/2026-04-27-phase2-mcp-reconciler.md`,
  covering threat-model delta, OWASP MCP Top 10 mapping (MCP-01/04/08),
  auth/authz path, key custody, egress surface, audit events, failure modes,
  negative-test coverage, out-of-scope items, and a §10 verification table.
  Mandatory "§0 Existing implementation surveyed" section enumerates the 17
  Phase 0/1 seams reused — the no-duplication rule added to the Phase 2 plan.

#### Tests
- **+9 unit tests** in `mcp_server_reconciler::tests` covering keypair
  generation, kid derivation, Secret/ConfigMap shape, JWKS fetch happy path,
  DNS-failure fault injection, finalizer add/remove, and condition matrix
  emission.
- **+2 helm-drift tests** in `helm_drift::tests`.
- Controller bins suite: **74 → 162 tests** (rest are previously dormant
  Phase 1 tests now compiled).

#### §14.6 impact
- **Closes column 3** (MCP 2026 server CRD) — schema → full reconciler +
  route mount.

### S2 `phase2/toolpolicy-reconciler` — full ToolPolicy reconciler + AGT profile compile

#### Added
- **`controller/src/tool_policy_compile.rs`** — pure-function compiler from
  the Phase-1-complete `ToolPolicySpec` schema (commerce + rateLimit +
  approval + appliesTo) to the JSON shape consumed by `policy_envelope.rs`.
  Uses `serde_json::Value::Object` (`BTreeMap`-backed → deterministic key
  order on serialise) for canonicalisation; `version_hash(profile)` is a
  16-byte (32 hex char) sha256 prefix used as the ConfigMap annotation key
  for change detection without a full diff.
- **`controller/src/tool_policy_reconciler.rs`** — full reconciler modelled
  on `mcp_server_reconciler.rs` (S1). Watches `ToolPolicy` CRs, compiles
  spec → AGT profile JSON, persists it as a ConfigMap
  `toolpolicy-{name}-profile` with key `profile.json`, annotates with
  `kars.azure.com/toolpolicy-version-hash`, and labels with
  `kars.azure.com/artifact=compiled-profile` so the S7 router-side
  informer can select on them. Adds finalizer
  `kars.azure.com/toolpolicy-cleanup` and deletes the ConfigMap before
  releasing the CR.
- **Status surface uses the Phase 1 `status/conditions.rs` vocabulary** —
  emits `Progressing` / `Ready` / `Degraded` with the same code constants
  as S1; preserves `last_transition_time` when condition status is
  unchanged (verified by unit test `conditions_preserve_last_transition_time`).
- **Server-Side Apply with field manager `kars-controller/toolpolicy`** —
  distinct from the S1 `…/mcp` and the legacy `…/reconciler` (KarsSandbox)
  managers per §10.4 #1; the unit test `field_manager_is_per_reconciler`
  is the tripwire.
- **Helm CRD mirror** — `deploy/helm/kars/templates/crd-toolpolicy.yaml`,
  generated from `tool_policy_crd()` via the same dumper-test +
  `helm_drift.rs` drift-detector pattern S1 introduced. `helm_drift.rs`
  generalised in this slice to handle multiple CRDs (per-CRD constants
  `MCP_HELM_CRD_PATH` + `TOOLPOLICY_HELM_CRD_PATH`, shared
  `assert_helm_matches_rust()` helper).
- **`main.rs` wire-up** — spawns `tool_policy_reconciler::run` in the
  controller `select!` alongside the existing reconcilers; fatal exit on
  any reconciler termination preserved.
- **Audit doc** — `docs/internal/security-audits/2026-04-27-phase2-toolpolicy-reconciler.md`,
  with §0 enumerating **13 reused Phase 0/1/S1 seams** (schema, CEL
  validations, conditions vocabulary, finalizer pattern, SSA-manager
  naming convention, `LocalObjectRef`, helm-drift harness, RFC-3339
  formatter, error-class taxonomy, currency-string parser, CRD admission
  CEL, `PolicyDecisionProvider` consumer contract, `PolicyEnvelope`
  payload shape) and the no-duplication rationale for the one new
  module created (`tool_policy_compile.rs`).

#### Tests
- **+12 unit tests** — 6 in `tool_policy_compile::tests` (compile shape,
  determinism, version-hash stability under field re-order, currency
  parsing, rateLimit + approval emission, empty-spec edge case) and 6 in
  `tool_policy_reconciler::tests` (rfc3339 shape, error class closed-set,
  conditions success path, conditions failure path, conditions preserve
  `last_transition_time`, field-manager-per-reconciler tripwire).
- **+2 helm-drift tests** for the new ToolPolicy CRD (dumper +
  drift-detector).
- Controller bins suite: **165 → 177 tests**, 0 failures.

#### §14.6 impact
- **Strengthens column 4** (A2A 1.2 + AP2) — AP2 commerce caps + approval
  + rateLimit now compile end-to-end into a hot-reloadable artifact
  consumed by the Phase 1 router substrate.
- **Strengthens column 12** (Governance as K8s primitives) — second of
  the five differentiator CRDs goes from schema-only to fully reconciled.

### S3 `phase2/a2aagent-reconciler` — full A2AAgent reconciler + AgentCard compile + helm CRD

#### Added
- **`controller/src/a2a_agent.rs`** — full `A2AAgent` CRD struct (group
  `kars.azure.com`, version `v1alpha1`, kind `A2AAgent`, shortname `a2a`).
  Spec sub-types: `A2aSigningKey` (kid/alg/publicKeyB64u/notAfter — shape
  identical to `inference-router::a2a::agent_projection::A2aAgentSigningKeySpec`
  so the published AgentCard JSON traverses controller → ConfigMap → router
  with no transformation), `TrustThresholds`, `FederationPeer`, `PolicyRefs`.
  Status fields: `phase`, `observed_generation`, `conditions`,
  `agent_card_config_map_ref` (reuses `crate::mcp_server::LocalObjectRef` —
  third semantic client of the same struct after McpServer signing/jwks
  refs and ToolPolicy profile ref).
- **`controller/src/a2a_agent_compile.rs`** — pure-function
  `compile_agent_card(spec, namespace, name) → serde_json::Value` produces
  the wire-format A2A 1.2 AgentCard JSON the router will serve verbatim once
  S7 mounts `/.well-known/agent.json`. `version_hash(card) → 32-char hex`
  (sha256 prefix). 6 unit tests covering minimal-spec, full-spec round-trip,
  determinism, namespace/name in hash, hex shape, serde-round-trip stability.
- **`controller/src/a2a_agent_reconciler.rs`** — full reconciler modelled
  on `tool_policy_reconciler.rs` (S2). Field manager
  `kars-controller/a2aagent` (distinct from `/mcp`, `/toolpolicy`,
  `/reconciler`, `/mesh`, `/pairing`). Finalizer
  `kars.azure.com/a2aagent-cleanup`. Compiles spec → publishes
  ConfigMap `a2aagent-{name}-card` with key `agent.json`, label
  `kars.azure.com/artifact=agent-card`. Status writes
  `agentCardConfigMapRef`, `versionHash`, `lastCompiledAt`. 7 unit tests
  including closed-set `error_class` (log-injection prevention),
  three-condition matrix, finalizer cleanup, field-manager-per-reconciler.
- **CEL admission validation in `crd_validations.rs::a2a_agent_validations()`**
  — 4 rules: `signingKeys` non-empty, all `alg == 'EdDSA'`, productionMode
  ⇒ `endpointUrl` https, federation peer `kind: in-cluster` requires
  `agentRef` only / `kind: external` requires `endpointUrl + pinnedKid`
  (mutually exclusive). Plus 5 admission tests
  (`a2a_agent_validations_are_non_empty`,
  `every_a2a_agent_rule_has_message_and_rule`,
  `a2a_agent_crd_has_spec_validations_after_injection`,
  `a2a_agent_rules_mention_signing_keys_and_eddsa_invariants`,
  `a2a_agent_crd_is_serde_round_trippable`).
- **`deploy/helm/kars/templates/crd-a2aagent.yaml`** — helm-side CRD
  generated by the dumper. Drift-tested at `cargo test` time by
  `helm_drift::tests::helm_a2aagent_crd_matches_rust_schema` (sixth helm
  drift test alongside mcpserver + toolpolicy).

#### Tests
- 16 new controller unit tests (6 compile + 7 reconciler + 5 admission/drift).
- Full controller suite: **193 passing** (was 177 after S2). Workspace
  total unchanged otherwise (router 595, integration 26, all green).

#### §14.6 impact
- **Closes column 4** (A2A 1.2 + AP2) — schema → AgentCard publication path
  end-to-end. Router-side `/.well-known/agent.json` mount + JWS signing +
  trust-store informer wiring + JSON-RPC `message/send`/`tasks/get`/
  `tasks/cancel` route mounts deferred to **S7** (`phase2-conditions-ssa-leader`).
- **Strengthens column 12** (Governance as K8s primitives) — third of
  the five differentiator CRDs goes from schema-only to fully reconciled.

#### Notes
- **No fork of AGT.** Upstream Microsoft `agentmesh` v3.1.0 from crates.io
  (unmodified) remains the policy authority; this slice ships K8s
  ergonomics (CRD + reconciler + ConfigMap + helm) for AgentCard
  publication, not a parallel decision engine.
- Public-edge gateway (`kars-a2a-gateway` binary, ADR-0001
  implementation step #4) remains pending — added as new slice
  **S3.5 `phase2-a2a-gateway-component`** (`docs/implementation-plan.md`
  §8 scope item 2a). Without it, only outbound A2A is usable end-to-end;
  inbound A2A 1.2 federation lands in S3.5.
- Auto-generation of the per-agent signing-key Secret is operator-supplied
  in S3 (CRD `spec.signingKeys[]` REQUIRED, CEL-gated non-empty);
  controller-side auto-mint deferred to S7.

### S4 `phase2/inferencepolicy-reconciler` — full InferencePolicy reconciler + compile + helm CRD

This slice ships the controller side of the K8s primitive only. Per §3
non-compete, `InferencePolicy` is **not** a model-router — model
selection sits in Foundry; this is a sandbox-side budget / guardrail /
safety policy CR. Per user direction 2026-04-27, the runtime enforcement
substrate stays on Phase 1 (`inference-router::budget` env-fed token
tracker, Foundry-side Content Safety with flags reported to AGT
`BehaviorMonitor` via `safety::report_content_flags_to_agt`); the
informer that loads the compiled profile into `PolicyEnvelope` and the
optional upstream `BudgetTracker` port to AGT-Rust are both deferred to
S7. The compiled JSON ConfigMap is the hand-off contract.

#### Added

- **`InferencePolicy` CRD** — `controller/src/inference_policy.rs`,
  group `kars.azure.com`, version `v1alpha1`, namespaced,
  shortname `ip`. Sub-types: `InferenceAppliesTo` (sandboxName,
  sandboxMatchLabels, action), `TokenBudget` (perRequestTokens,
  dailyTokens, monthlyTokens), `ContentSafetyFloor` (hate, selfHarm,
  sexual, violence, requirePromptShields), `ModelPreference` (primary +
  ordered fallback `Vec<ModelRef>`), `ModelRef` (provider, deployment).
  Reuses `mcp_server::LocalObjectRef` for status pointer
  (4th semantic client of that struct).
- **Pure compile module** — `controller/src/inference_policy_compile.rs`,
  `compile_to_profile(&InferencePolicySpec) -> serde_json::Value` +
  `version_hash(&Value) -> String` (sha256, first 16 bytes hex).
  Deterministic; key-canonical via `serde_json::Value::Object`. Output
  shape slots into `inference-router::policy_envelope::PolicyEntry::payload` —
  no parallel hot-reload core.
- **Reconciler** — `controller/src/inference_policy_reconciler.rs`,
  modeled directly on `a2a_agent_reconciler.rs` (S3). Field manager
  `kars-controller/inferencepolicy` (distinct per §10.4 #1);
  finalizer `kars.azure.com/inferencepolicy-cleanup`. Emits
  `Ready`/`Progressing`/`Degraded` Conditions reusing
  `status::conditions` helpers; preserves `lastTransitionTime` when
  status doesn't flip. Closed-set `error_class`
  (`kube_api`/`serde`) per §15.3.
- **Profile ConfigMap** — name `inferencepolicy-{name}-profile`, key
  `profile.json`, annotated with version hash, labelled
  `kars.azure.com/artifact=inference-policy-profile` for the S7
  router-side informer label selector.
- **CEL admission rules** (6) — `inference_policy_validations`:
  `monthlyTokens >= dailyTokens`,
  `monthlyTokens >= perRequestTokens`,
  `contentSafety.{hate,selfHarm,sexual,violence}` ∈
  `{Safe,Low,Medium,High}`,
  `modelPreference.primary` non-empty provider+deployment,
  `modelPreference.fallback[*]` non-empty provider+deployment,
  `appliesTo.action` ∈ `{chat,responses,image,embeddings,*}`.
- **Helm CRD** — `deploy/helm/kars/templates/crd-inferencepolicy.yaml`,
  emitted by `helm_drift::tests::dump_inferencepolicy_crd_yaml` (env-gated)
  and drift-checked by `helm_inferencepolicy_crd_matches_rust_schema`.
- **Audit doc** — `docs/internal/security-audits/2026-04-27-phase2-inferencepolicy-reconciler.md`,
  documenting the AGT boundary verification against
  `agent-governance-toolkit` 3.3.0 on disk: AGT-Python has
  `BudgetTracker`, AGT-Rust does not (yet); `cedar-policy` + `regorus`
  available in AGT-Rust for future Content Safety floor encoding.
  STRIDE coverage, OWASP A2A coverage, explicit out-of-scope list,
  two sign-offs.

#### Tests

- `inference_policy_compile::tests` — 6 unit tests (empty/full
  round-trip, determinism, version-hash change/stability, hex shape).
- `inference_policy_reconciler::tests` — 7 unit tests (rfc3339 shape,
  error-class closed set, conditions on success/failure,
  transition-time preservation, finalizer dns-subdomain, field-manager
  distinctness from S1/S2/S3).
- `crd_validations::tests` — 5 new `inference_policy_*` tests
  (non-empty rules, every-rule-has-message, after-injection count,
  rule-mention invariants, serde round-trip).
- `helm_drift::tests` — 2 new (`dump_inferencepolicy_crd_yaml` env-gated
  + `helm_inferencepolicy_crd_matches_rust_schema`).
- Full controller suite: **218 passing** (was 193 after S3). Workspace
  `cargo test`, `cargo fmt --all`, `cargo clippy --all-targets -D
  warnings` — all green.

#### §14.6 impact

Strengthens column 7 (Foundry / M365 integration) of the competitive
matrix — the *primitive* lands in this slice; column-7 credibility
moves further when S7 wires the runtime consumers (token-budget swap,
floor compare-and-block, model-preference selection).

#### Notes

- AGT crate pin remains `agentmesh = "3.3.0"` from crates.io,
  unmodified. `vendor/` directory untouched.
- Single new struct: none. `LocalObjectRef` semantically extended (4
  clients now: signing/jwks, profile, agent-card, guardrail-profile).
- The runtime gate `inference-router::routes::inference_policy::check`
  (Phase 1) is **not modified in this slice**.

### S9.3 `phase2-migrate-from-kagent` — `kars migrate from-kagent` translator

Operator-facing one-shot translator from a kagent.dev/v1alpha2 `Agent` CR
into an kars resource bundle:

- **KarsSandbox** (always) — name + namespace + labels + provenance
  annotations preserved; `spec.openclaw.image` from `spec.byo.deployment.image`
  for BYO agents (`--image` override required for Declarative agents that
  use the kagent ADK runtime); `spec.sandbox.network.allowedDomains` →
  `spec.networkPolicy.allowedEndpoints`; deployment-level `env` projected
  to `spec.openclaw.extraEnv` (last-literal-wins, `valueFrom` dropped + warned).
- **InferencePolicy** — emitted only when `spec.declarative.modelConfig`
  is set; carries the kagent ModelConfig name as a provenance annotation
  (`kars.azure.com/kagent-model-config`). Inference *enforcement* is
  not migrated — that needs an equivalent kars `InferencePolicy`
  hand-authored separately.
- **ToolPolicy** — one per `(McpServer, toolName)` pair. `requireApproval`
  list maps to `spec.approval.mode = "always"`. Empty `toolNames` emits
  one wildcard ToolPolicy with a warning. `type: Agent` tools are dropped
  with warning (no agent-as-tool support). `headersFrom` and
  `allowedHeaders` are dropped with warning.

**Hard-fails on lossy translation by default**; `--allow-lossy` waives.
Same exit-code grammar as S9.2 (`convert`): 0 ok, 2 invalid input, 4 lossy
refused. `--dry-run` still applies the lossy gate (silently dropping a
network allowlist or `requireApproval` list is a governance regression
even for a "preview").

Lossy fields explicitly catalogued and warned:

- `spec.skills.{refs,gitRefs,initContainer}` — needs S12 `policy-learn-oci`.
- `spec.declarative.{systemMessage,systemMessageFrom,promptTemplate,runtime,
  stream,executeCodeBlocks,memory,context,a2aConfig}` — kagent-ADK-specific.
- `spec.{byo,declarative}.deployment.{tolerations,affinity,nodeSelector,
  volumes,volumeMounts,imagePullSecrets,imagePullPolicy,securityContext,
  podSecurityContext,serviceAccountName,serviceAccountConfig,replicas}` —
  controller-managed in kars.
- `spec.allowedNamespaces` — Gateway-API cross-namespace pattern not modeled.
- `spec.sandbox.network.allowedDomains` wildcards — passed through
  verbatim with a warning (KarsSandbox `EndpointConfig.host` wildcard
  semantics are not documented; operators must verify).
- `spec.byo.deployment.{cmd,args}` — not exposed by KarsSandbox.
- env entries with `valueFrom`.

Aspirational mappings explicitly **rejected** during pre-implementation
critique:

- `ClawAgentIdentity` — does not exist as a CRD (Phase 4 per
  `docs/internal/internal-boundaries.md:28`); the implementation plan
  line 210 mentioning it is overridden by repo reality per slice rule
  §0.2#7 (no aspirational emit).
- `McpServer` auto-emission — we cannot reconstruct MCP server endpoints
  from a kagent `TypedReference`; ToolPolicies carry the original
  reference as a provenance annotation
  (`kars.azure.com/kagent-tool-ref`) and operators are warned that
  an equivalent kars `McpServer` must already exist.
- `InferencePolicy` enforcement from `modelConfig` — kagent ModelConfig
  is a separate CRD; we preserve only provenance, not behaviour.

**Subcommand:** `kars migrate from-kagent <input-yaml-or-stdin>`
with `--allow-lossy`, `--namespace`, `--isolation`, `--image`,
`--out-dir`, `--force`, `--format yaml|json`, `--dry-run`.

**Output:**

- `--format yaml` (default) — multi-doc YAML stream on stdout, deterministic
  ordering: KarsSandbox, InferencePolicy, ToolPolicies (sorted by name).
- `--format json` — single Kubernetes `v1.List` object on stdout (pipes
  cleanly to `kubectl apply -f -`).
- `--out-dir <dir>` — splits the bundle into `<kind>-<name>.yaml` files;
  refuses to overwrite existing files unless `--force`.

**Implementation:**

- `cli/src/migrate/from_kagent.ts` — pure translator, ~720 LOC. Helpers
  (`sanitizeDnsName`, `hashSuffix`, `generateToolPolicyName`,
  `cleanMetadata`, `envArrayToMap`, `projectDescription`, `translate`)
  exposed via `__test`. No I/O.
- `cli/src/commands/migrate.ts` — adds the `from-kagent` subcommand with
  argparse, stdin support, multi-doc rejection, dry-run, `--out-dir`
  with collision detection.
- 53 new vitest cases covering: DNS sanitisation edge cases, hash
  determinism + collision distinguishability, env projection (last-wins,
  `valueFrom`, prior-literal-purge), description truncation, input
  gating (apiVersion / kind / spec.type / metadata.name / BYO image),
  KarsSandbox label and annotation injection, sandbox-label conflict
  rejection, namespace override warning, declarative no-image
  non-runnability, declarative `--image` escape hatch, `InferencePolicy`
  conditional emit, ToolPolicy fan-out, approval-list mapping, wildcard
  tool emission, McpServer name validation, agent-as-tool drop, deterministic
  bundle ordering, toolName dedupe, headersFrom and allowedHeaders warnings,
  every Declarative-only and deployment-level lossy field, networking
  projection, wildcard domain warning, BYO clean happy-path, env
  projection in BYO context.

CLI test count: 382 → **435** (+53).

Upstream kagent CRD shape verified directly against
`kagent-dev/kagent @ 90212ab go/api/v1alpha2/agent_types.go` via
GitHub MCP. Target CRD shapes verified directly against
`controller/src/{crd.rs, inference_policy.rs, tool_policy.rs}`.

Closes §15.2 #8 ("kagent migration tool"). Day-1 use case: an operator
running kagent declarative agents adopts kars governance by running
`kars migrate from-kagent agent.yaml --image my/runtime:v1
--allow-lossy | kubectl apply -f -`, then hand-edits the emitted
KarsSandbox to set `spec.inference.{provider,endpoint,model}` per their
ModelConfig and creates an kars `McpServer` for each kagent
McpServer reference.

### S9.2 `phase2-convert-translator` — real `kars convert` translator

Phase 0 shipped `kars convert` as an exit-3 skeleton to lock in the CLI
surface; this slice ships the translator. Operators can now move manifests
between kars's `KarsSandbox` and upstream
`agents.x-k8s.io/v1alpha1 Sandbox` (kubernetes-sigs/agent-sandbox) without
hand-editing YAML, and bootstrap a fresh `KarsSandbox` overlay against an
existing upstream Sandbox.

#### Added

- **`cli/src/commands/convert.ts` — pure translator** with three target modes:
  `--to karssandbox` (upstream → KarsSandbox, lossy inverse),
  `--to upstream-sandbox` (KarsSandbox → upstream, lossy forward),
  `--to overlay --sandbox-ref=<name|ns/name>` (upstream → fresh KarsSandbox
  skeleton with `spec.upstreamCompatibility.sigsAgentSandbox=overlay` +
  `upstreamSandboxRef`). All translation logic is in pure helpers exposed via
  `__test` — no filesystem, no kubectl IO inside the translator. Phase 3
  `kubectl claw attest` and any future `verify-bundle` flow can reuse the
  same helpers unchanged.
- **Hard-fail on lossy translation by default** — the translator emits
  warnings for every dropped field that has no analog (governance,
  inference, a2a, agent, azureServices, networkPolicy, upstreamCompatibility
  on forward; shutdownTime, shutdownPolicy, volumes, volumeClaimTemplates,
  multi-container, hostNetwork/PID/IPC, nodeSelector, affinity, tolerations,
  imagePullSecrets, podTemplate.metadata.{labels,annotations}, env
  `valueFrom`, replicas≠1 on inverse). If any warning is produced and
  `--allow-lossy` is **not** set, the CLI prints all warnings to stderr and
  exits 4. This rule applies to `--dry-run` as well — a dry-run never
  reports success when the real run would refuse. Rationale: silently
  dropping a TokenBudget or a ContentSafety floor on conversion is a
  governance regression dressed as a UX win.
- **Seccomp + runtimeClass mapping mirrors the controller exactly** — verified
  against `controller/src/reconciler/mod.rs:34-78`:
  - `isolation: confidential` → `runtimeClassName: kata-vm-isolation` +
    `seccompProfile: { type: RuntimeDefault }` (Kata VM provides isolation;
    Localhost seccomp is suppressed by the controller too).
  - `isolation: enhanced` + `seccompProfile: <name>` →
    `Localhost { localhostProfile: profiles/<name>.json }`.
  - `seccompProfile: RuntimeDefault` (or empty) → `RuntimeDefault`.
  Inverse `canonicaliseSeccomp` accepts the canonical
  `profiles/<name>.json` form (no warning), tolerates `<name>.json` and
  bare `<name>` with explicit warnings, and warns when `RuntimeDefault`
  appears on a non-confidential pod (controller would have emitted
  Localhost).
- **`extraEnv` projection is order-aware** — env arrays walked in order;
  duplicate literal names warn ("last literal wins"); `valueFrom` entries
  drop any prior literal for the same name (no stale-data resurrection)
  and warn; a later literal that overrides a prior `valueFrom` produces a
  second warning. `mapToEnvArray` sorts keys alphabetically for
  deterministic output.
- **Multi-document YAML rejected** — `parseAllDocuments` filtered for
  non-null contents; >1 surviving document → exit 2. Server-managed metadata
  (`status`, `uid`, `resourceVersion`, `managedFields`, `creationTimestamp`)
  is stripped from output and surfaces a "dropped status block" warning when
  present.
- **Overlay namespace pin** — `--sandbox-ref` accepts bare `name` or
  `ns/name`. When `ns/` is supplied and disagrees with input
  `metadata.namespace`, the CLI rejects with exit 2 — the controller's
  `LocalObjectRef` is same-namespace only and silently changing namespaces
  on convert would be a footgun.
- **48 new vitest cases** in `cli/src/commands/convert.test.ts` covering
  parser, target dispatch, forward/inverse happy path, every
  kars-only and upstream-only lossy field, multi-doc rejection,
  malformed input, env collisions and `valueFrom` edge cases, all four
  seccomp canonicalisation paths, kata isolation round-trip, overlay
  namespace pin, multi-container, missing image, and a forward→inverse
  round-trip stability assertion. CLI workspace test count: 337 → 382.
- **End-to-end smoke**: `node dist/index.js convert -f sandbox.yaml --to
  karssandbox` exits 0 on a clean confidential-mode upstream Sandbox and
  emits a valid `KarsSandbox` with `isolation: confidential`. Overlay
  emit on the same input produces a governance-skeleton KarsSandbox with
  the warning that no governance fields are bound.

#### Verified upstream

- `apiVersion: agents.x-k8s.io/v1alpha1`, `kind: Sandbox`,
  `spec.podTemplate.spec` (corev1.PodSpec), inlined `Lifecycle`
  (`shutdownTime` + `shutdownPolicy`), `replicas` 0..1 verified against
  `kubernetes-sigs/agent-sandbox @ c8c85f5`
  (`api/v1alpha1/sandbox_types.go`). No `v1alpha2` yet — `api/` directory
  contains `v1alpha1/` only.

#### Not in this slice

- **`kars migrate from-kagent`** — separate slice (S9.3); kagent CRDs
  have a fundamentally different shape (Agent / ToolServer / Identity rather
  than a single Sandbox primitive) and warrant their own translator path.
- **Round-trip lossless mode** — there is no canonical lossless round-trip
  because kars and upstream are deliberately different governance
  scopes. The forward `lossy-by-default` posture is the right safety
  contract; future work can add `--strict` for CI lint use cases.
- **Live-cluster import** — `convert` reads YAML from `--file`. Pulling a
  manifest from a live cluster (`kubectl get … -o yaml | kars
  convert`) works today via shell pipe + `--file=/dev/stdin`; an
  `--from-cluster ns/name` shortcut may land in a later UX-polish slice.

### S9.1 `phase2-migrate-mode-switch` — `kars migrate` mode-switch CLI

Operator-facing tool to flip a KarsSandbox between the four
upstream-compatibility modes that S8 (#57) shipped on the controller
side. The CLI surface that drives day-zero adoption: take an existing
upstream `sigs.k8s.io/agent-sandbox` Sandbox and bolt kars
governance on without rewriting the YAML.

**Real workflow this unlocks:**

```bash
# operator already has an upstream Sandbox CR called 'legacy-agent';
# wraps it with kars governance:
$ kars migrate to-overlay legacy --upstream-ref legacy-agent
  legacy: native → overlay (upstream sandbox 'legacy-agent')
  ✓ patched

# later: drop the upstream, return to native kars
$ kars migrate from-overlay legacy
  legacy: overlay → native
  ✓ patched
```

**Subcommands shipped:**

- `kars migrate to-overlay <name> --upstream-ref <upstream>` —
  flip to OverlayMode (governance overlay only; upstream owns the Pod).
- `kars migrate from-overlay <name>` — revert to native kars
  (controller resumes Pod / Service / NetworkPolicy ownership).
- `kars migrate to-translate <name>` — SandboxClaim translate mode.
- `kars migrate to-observe <name>` — status-mirror mode.
- `kars migrate to-native <name>` — alias for native (`off`).

All five accept `--namespace`, `--dry-run`, `--format human|json`.

**Reuse-first design (§0.2 #11):**

- Single thin wrapper around `kubectl patch --type=merge`. No new
  CRD field, no controller change, no admission hook. The OverlayMode
  reconciler logic landed in S8; this is the operator-facing tool that
  drives it.
- Pure helpers (`validateMode`, `buildModePatch`, `readCurrentMode`,
  `summariseTransition`, `modeDisplay`) are unit-testable without a
  cluster — fully exercised by the 22 new vitest cases.
- JSON merge patch (RFC 7396) with explicit `null` for
  `upstreamSandboxRef` removal — guards against the controller's
  `Option<LocalObjectRef>::skip_serializing_if` semantic stranding a
  stale ref. Asserted directly in tests.
- Exit codes: `0` on success / no-op, `1` on kubectl failure, `2`
  on validation failure (so a CI gate can distinguish "operator typo"
  from "infrastructure problem").

**Pre-flight + transition summary:** before applying, the orchestrator
runs `kubectl get karssandbox <name> -o json`, reads the current mode
+ ref, and prints `current → target` (e.g. `native → overlay (upstream
sandbox 'legacy-agent')`). If the sandbox is already in the target
state, the orchestrator skips the patch entirely and reports it as a
no-op — JSON output sets `noop: true` for scripting.

**Out of scope (S9.2 — separate PR):**

- `kars migrate from-kagent` — Solo.io kagent CR → KarsSandbox
  translator (heavier; needs upstream kagent shape mapping).
- Real `kars convert` — YAML translator from upstream
  agent-sandbox shapes (currently a Phase 0 exit-3 skeleton).
- `kars migrate verify` — validates that an OverlayMode sandbox
  is in sync with its upstream Sandbox (needs upstream CRD informer;
  Phase 3 candidate).

**Surface:** `cli/src/commands/migrate.ts` (~330 LOC), single new
file. `cli/src/cli.ts` adds one import + one `addCommand`.
22 vitest cases. CLI workspace 315 → 337 (+22). tsc + lint + vitest +
ci/no-stubs + ci/no-custom-crypto + ci/check-loc all green with
`BASE_REF=origin/dev`.

**Audit:** `docs/internal/security-audits/2026-04-28-phase2-migrate-mode-switch.md`.

### S11.1 `phase2-attest-baseline` — drift-aware `--baseline` diff

Outcome-shaped follow-up to S11. Turns `kars attest` from a
"print attestation JSON" command into a CI-gate / change-control
primitive: pass `--baseline <file>` and the command compares the live
sandbox against a previously-saved attestation, surfaces typed deltas,
and exits **2 on drift** / **3 on missing-baseline-file** so a
pipeline step can `set -e` against it.

**Real-world workflow this unlocks:**

```bash
# Day 0 — capture approved posture
$ kars attest demo --format json > approved.json
$ git add approved.json && git commit -m "approved: demo posture"

# Every PR / nightly job — fail the build on drift
$ kars attest demo --baseline approved.json || exit $?
✗ ToolPolicy 'tp-prod' versionHash drifted (sha256:abc1234… → sha256:def5678…)
✗ new SSA manager touched the object: 'kubectl-edit'
DRIFT: 2 delta(s) — exit code 2
```

**What deltas are surfaced (one human-meaningful change per delta):**

- `specHash` — the `KarsSandbox.spec` itself changed (the most
  important signal; all other deltas are downstream of this *or* of
  a referenced policy).
- `phase` — sandbox moved between Running / Overlay / Degraded.
- `policyVersionHash` — a referenced ToolPolicy / InferencePolicy /
  A2AAgent has a new `status.versionHash` (controller recompiled it).
- `policyAdded` / `policyRemoved` — the spec now references a
  different policy CR set.
- `fieldOwnerAdded` / `fieldOwnerRemoved` — a new (or removed) SSA
  manager touched the object since the baseline.

**Set-comparison, not count-comparison, on field owners:** SSA bumps
the per-field count on every controller reconcile (noisy), but the
*set* of managers is what a CI gate actually wants to flag — "did a
human or a tool that wasn't here before edit this object?". The diff
deliberately ignores `fieldsOwned` count fluctuation when the manager
set is unchanged. Asserted directly in tests.

**Pure-function design:** `diffAttestations(baseline, current)` is the
only new logic; it has no IO, no time, no kubectl. The CLI orchestrator
calls it after `buildReport` (which is what shells out). Means the
diff is unit-testable without a cluster, and a future Phase 3
`kars verify <bundle>` companion can reuse `diffAttestations`
unchanged.

**Exit codes (CI-friendly):**

- `0` — match (no deltas, baseline matches current).
- `2` — drift (one or more deltas; reported in human + JSON output).
- `3` — baseline file missing (CLI prints to stderr + exits before
  any `kubectl get`).

**JSON output:** when `--baseline` is set, the report grows a
`baselineDiff` field with `{ baseline, current, deltas, drift }`.
The base envelope (`apiVersion`, `kind`, all S11 fields) is unchanged
so existing consumers continue to parse without modification.

**Surface:** `cli/src/commands/attest.ts` adds `diffAttestations`,
`loadBaseline`, `describeDelta`, `--baseline` flag, exit-code
handling; `cli/src/commands/attest.test.ts` adds 11 new cases (no
drift, every delta variant, set-comparison, missing/invalid baseline
file). CLI workspace 304 → 315 (+11).

**Audit:** `docs/internal/security-audits/2026-04-28-phase2-attest-baseline.md`.

### S11 `phase2-attest-cli` — `kars attest <name>` read surface

This slice ships the **read consumer** half of implementation-plan §15.2
item 11 and §14.6 column 7 (provenance / attestation). The signed audit
chain (cosign receipts, AGT AuditLogger receipt IDs, verifiable
signatures) is intentionally **deferred to Phase 3** — Phase 2 lands
the CLI command shape, the deterministic spec-hash recipe, and all
read-side scaffolding so flipping the controller to emit signatures
later does not require a CLI change.

**What `kars attest <name>` prints today:**

1. **Spec hash** — SHA-256 over a canonicalised JSON of
   `KarsSandbox.spec` (recursive key-sort, no whitespace). Matches the
   `versionHash` recipe used by every Phase 2 policy CRD, so a future
   signed audit chain can compose them without re-hashing.
2. **Generation lineage** — `metadata.generation` vs
   `status.observedGeneration` + `status.phase` (Running / Overlay /
   Degraded), so operators can tell "spec applied" from "spec accepted
   but not yet reconciled".
3. **SSA field-owner map** — the unique `manager` names from
   `metadata.managedFields` plus a per-manager `fields-owned` count.
   Shows "who edited this object last" without dumping the full SSA
   tree.
4. **Referenced policy versions** — for every policy CR referenced by
   `KarsSandbox.spec` (ToolPolicy, InferencePolicy, A2AAgent, plus the
   legacy `governance.toolPolicy.ref` shape), resolves the referenced
   object in `kars-<name>` and prints its `status.versionHash` +
   binding ConfigMap name (both shipped by S2/S3/S4).
5. **Reconcile trace ID** — best-effort lookup from the sandbox-
   namespace Deployment's `kars.azure.com/last-trace-id`
   annotation. Phase 2 controller does not yet stamp this; the field
   prints `(Phase 3)` when absent.
6. **AGT audit-receipt id** + **signature** — `(Phase 3)` today.

**Output formats:** `--format human` (default; pretty TUI table with
colour-coded phase) and `--format json` (deterministic, machine-grep-
able; emits a versioned `apiVersion: "kars.azure.com/v1alpha1-attest"`
+ `kind: "Attestation"` envelope so consumers can detect schema breakage).

**Reuse map (§0.2 #11):**

- The `versionHash` recipe (canonical-JSON → SHA-256) is exactly the
  one shipped by `controller/src/tool_policy_compile.rs`,
  `controller/src/a2a_agent_compile.rs`,
  `controller/src/inference_policy_compile.rs`, and
  `controller/src/kars_eval.rs`. CLI re-implements the recipe in TS
  (`canonicalJson` + `node:crypto` `createHash("sha256")`) — there is
  no shared TS↔Rust hashing crate available, but the recipe is
  documented + asserted-deterministic so the two sides cannot drift
  without a test breaking.
- All per-CRD `status.versionHash` and `status.bindingConfigMap`
  fields are read from existing CRD status surfaces (S2 / S3 / S4).
  No CRD change required.
- No new CRD, no new K8s object, no controller change. The command
  is **read-only** from `kubectl`'s perspective — it never patches a
  cluster resource.

**Out of scope (Phase 3):**

- Signed reconcile audit chain (cosign keyless on the controller side,
  receipt IDs, verifiable signatures).
- AGT AuditLogger receipt-ID emission + retrieval.
- `metadata.annotations.kars.azure.com/last-trace-id` stamping
  by the controller (the lookup is in place; the writer is not).
- A `kubectl claw verify <attestation.json>` companion command — the
  JSON envelope is versioned now to make this trivially additive.

**Surface:**

- `cli/src/commands/attest.ts` — single 350-line file: pure helpers
  (`canonicalJson`, `specHash`, `summariseFieldOwners`,
  `extractPolicyRefs`), a `kubectl get` orchestrator (`buildReport`),
  two formatters (`formatHuman`, `formatJson`), plus the commander
  `attestCommand()` factory.
- `cli/src/commands/attest.test.ts` — 19 vitest cases covering all
  pure helpers + both formatters + their round-trips. Determinism of
  the spec-hash recipe asserted directly (re-ordered keys → same
  hash; one bit changed → different hash).
- `cli/src/cli.ts` — `attestCommand()` registered in a new
  "Attestation" section.

**Tests:** CLI workspace 285 → 304 (+19). vitest + tsc --noEmit + oxlint
all green; ci/no-stubs.sh, ci/no-custom-crypto.sh, ci/check-loc.sh
all green with `BASE_REF=origin/dev`.

**Audit:** `docs/internal/security-audits/2026-04-27-phase2-attest-cli.md` — 2
sign-offs.

### S8 `phase2-overlaymode` — sigs/agent-sandbox OverlayMode

This slice flips `KarsSandbox.spec.upstreamCompatibility.sigsAgentSandbox`
from a Phase-1 schema-only field into a real reconciler branch, closing
implementation-plan §2.1's third sandbox mode (Native | Translate |
**Overlay**) and contributing to §14.6 column 11 (Multi-runtime hosting).

**Behaviour:** when `sigsAgentSandbox: "overlay"`, the operator already
manages an upstream `Sandbox` CR (sigs.k8s.io/agent-sandbox) in the
namespace and `KarsSandbox.spec.upstreamCompatibility.upstreamSandboxRef.name`
points at it. The controller still creates the *governance overlay*
(namespace, sandbox ServiceAccount with Workload-Identity binding,
egress + ingress NetworkPolicy, governance ConfigMap, Azure RBAC SA
annotations) but **skips** the kars Pod Deployment and the
blocklist seed-ConfigMap + 6h refresh CronJob — those would have nothing
to mount into.

**Status:** new `phase: "Overlay"` distinct from `"Running"`, with
`Ready=True / Reason=OverlayMode`, `Progressing=False / Reason=OverlayMode`,
and a new `Suspended=True / Reason=OverlayMode` condition whose message
names the upstream CR. `status.sandboxPod` is set to
`upstream/<name>` so `kubectl get karssandbox` makes the upstream
relationship obvious. New `overlay_status_matches` idempotency guard
mirrors `running_status_matches` to keep `.status` PATCH traffic flat.

**Admission gate:** runtime-only (no KarsSandbox CEL admission rules
exist yet — schema-only Phase 1). The reconciler stamps `Degraded=True /
Reason=SpecInvalid` when `sigsAgentSandbox == "overlay"` but
`upstreamSandboxRef.name` is missing/empty, or when an unknown value
(typo such as `"Overlay"` or `"overaly"`) is supplied. Future slice can
hoist into CEL once a `kars_sandbox_validations()` function is added.

**Out of scope (deferred):** watching the upstream `Sandbox` CR's
status (would require the upstream CRD discovery + informer); mirroring
its conditions back onto `KarsSandbox.status`; `kubectl claw convert`
upstream→overlay path (lands in S9). `Translate` mode remains
schema-only — no runtime path beyond what already lands here.

**Surface:**

- `controller/src/crd.rs` — `UpstreamCompatibilityConfig` gains
  `upstream_sandbox_ref: Option<LocalObjectRef>`; `is_overlay_mode()`
  + `overlay_target_name()` pure helpers; field-level docs list all
  four accepted values (`off|observe|translate|overlay`) and the
  overlay-requires-ref invariant. 5 unit tests.
- `controller/src/status/conditions.rs` — new `TYPE_SUSPENDED`
  condition type + `reason::OVERLAY_MODE` constant.
- `controller/src/status/mod.rs` — `build_overlay_status_patch`,
  `overlay_status_matches`. 6 unit tests.
- `controller/src/reconciler/mod.rs` — overlay-mode pre-flight before
  Step 1 (Degrades on missing ref / unknown value); Deployment block
  (Step 4) wrapped in labelled `'deployment_block` with early-`break`
  on overlay; blocklist CM + CronJob (Step 4d) gated on
  `!overlay_mode`; Step 5 dispatches to `build_overlay_status_patch`
  when overlay target is set, else falls through to the existing
  Running path. `governance_config` and `blocklist_cm_name` hoisted
  out of the deployment block so Step 4c / Step 4d still see them.

**Reuse map:**

- Existing `LocalObjectRef` (`controller/src/mcp_server.rs:157`)
  reused — fifth client now (signing/jwks, profile, agent-card,
  guardrail-profile, **upstream sandbox ref**). No second
  ObjectReference type.
- `crate::status::conditions::preserve_transition_time` reused
  unchanged for the new three-condition matrix.
- `crate::status::stamp_degraded` reused for both new failure modes.
- Reconciler's existing `degrade!` macro reused — overlay-validation
  errors flow through the same Degraded-stamp + 60s requeue path as
  every other spec-invalid case.
- No new file managers, no new CRDs, no helm `crd.yaml` change
  (`upstreamCompatibility` was schema-only in Phase 1 — kube-rs
  registers the runtime schema; helm template stays admission-only
  until a `kars_sandbox_validations()` lands).

**Tests:** controller workspace 264 → 276 (+12: 5 CRD helpers + 6 status
helpers + 1 condition constant exercise via overlay tests). Workspace
green (router 595, integration 26).

**Audit:** `docs/internal/security-audits/2026-04-27-phase2-overlaymode.md` — 2
sign-offs.

### S6 `phase2-karseval` — KarsEval CRD + binding ConfigMap + helm CRD

This slice ships the controller side of the Azure AI Foundry Evals
binding K8s primitive only. Per §3 non-compete, `KarsEval` is a
**binding/provisioning resource over Foundry Evals** — it *configures*
eval runs; it is **not** an in-cluster eval engine. The runtime
enforcement substrate stays on Phase 1 (`cli/src/commands/eval.ts` →
`/openai/evals` + `/evaluators` proxies in
`inference-router/src/routes/inference.rs`, executed under the
sandbox router's Workload Identity). The compiled JSON ConfigMap
(`karseval-{name}-binding`) is the hand-off contract; the sandbox-side
cron actuator / on-demand trigger that consumes it is deferred to S7.

#### Added

- **`KarsEval` CRD** — `controller/src/kars_eval.rs`, group
  `kars.azure.com`, version `v1alpha1`, namespaced, shortname
  `ceval`. Spec fields: `sandboxRef.name`, `suite`
  (`foundry-evals` | `promptfoo` | `inspect-ai`, default
  `foundry-evals`), `evaluators?` (required + non-empty when
  `foundry-evals`), `model?`, `schedule?` (cron line),
  `dataset?` (mutually-exclusive `configMapRef` | `inline`),
  `threshold?` (`score` ∈ `[0,1]`, `op` ∈ `Gte`/`Gt`),
  `regressionAction?` (default `Suspend`), `displayName?`. Status:
  `phase`, `observedGeneration`, `conditions`,
  `bindingConfigMapRef`, `versionHash`, `lastReconciledAt`, plus
  three **runtime-owned** fields (`lastRunAt`, `lastScore`,
  `lastPass`) declared in the schema for SSA preservation by the
  S7 runtime writer. Six print columns surface sandbox, suite,
  schedule, score, pass, age.
- **Pure compile module** — `controller/src/kars_eval_compile.rs`
  with `compile_to_binding()` + `version_hash()` (sha256 first 16
  bytes hex). 9 unit tests cover deterministic compile, all suite
  serialisations, both threshold ops, default `regressionAction`
  always materialising, hash sensitivity, hash stability across
  serde round-trip. Mirrors S5 `kars_memory_compile.rs` shape.
- **Reconciler** — `controller/src/kars_eval_reconciler.rs`:
  finalizer `kars.azure.com/karseval-cleanup`, field manager
  `kars-controller/karseval`, SSA throughout. Compiles the
  spec, persists as ConfigMap (`karseval-{name}-binding`, key
  `binding.json`, standard labels). Status patch sets all six
  controller-owned fields and explicit `None` for the three
  runtime-owned fields so SSA leaves them untouched once the
  S7-side writer (`kars-router/karseval`) applies them. Seven
  unit tests including `field_manager_distinct_from_runtime_writer`
  which documents and asserts the S7 forward contract.
- **CEL admission rules** — `controller/src/crd_validations.rs`
  `kars_eval_validations()` ships eight rules: `sandboxRef.name`
  shape, `evaluators` required+bounded for `foundry-evals` suite,
  per-evaluator length cap, `schedule` 5-or-6 token cron shape,
  `threshold.score` ∈ `[0,1]`, `dataset.configMapRef`/`inline`
  mutual exclusion, `dataset.inline` capped at 64 entries,
  `displayName` length cap. Five unit tests assert non-emptiness,
  message presence, post-injection rule count, core invariants
  coverage, and serde round-trip.
- **Helm CRD mirror** — `deploy/helm/kars/templates/crd-karseval.yaml`
  generated via `DUMP_CLAWEVAL_CRD_YAML=1` dumper.
  `helm_karseval_crd_matches_rust_schema` drift test enforces
  Rust ↔ helm parity on every CI run.
- **Controller wiring** — `controller/src/main.rs` registers the
  three new modules and spawns `kars_eval_reconciler::run` in
  the existing `tokio::select!` (REQUEUE_OK 300s, REQUEUE_FAIL 60s).
- **Audit doc** —
  `docs/internal/security-audits/2026-04-27-phase2-karseval-reconciler.md`
  with two sign-offs, full STRIDE coverage, AGT boundary
  verification (AGT 3.3.0 has no eval module — confirmed), 12-seam
  reuse map, explicit out-of-scope list (runtime trigger,
  pass/fail computation, regression actuator, runtime status
  fields).

#### Notes

- Test count delta (controller): 238 → 264 (+26).
- Single new struct: none beyond the spec/status/sub-types.
  `LocalObjectRef` semantically extended (6 clients now:
  signing/jwks, profile, agent-card, guardrail-profile,
  memory-binding, eval-dataset).
- Controller never calls Foundry. The runtime path
  (`cli/src/commands/eval.ts`) is **not modified in this slice**.
- This slice closes the §14.6 column-12 destination: five full
  CRDs (`McpServer`, `ToolPolicy`, `InferencePolicy`, `A2AAgent`,
  `KarsEval`) + the `KarsMemory` binding now ship as K8s
  primitives. Governance-as-K8s-primitives → ✓.
- Hard-deferred to S7+: runtime trigger (cron actuator), threshold
  pass/fail computation, regression actuator (mutating
  `KarsSandbox.spec.suspend`), AGT chain emission of eval
  outcomes.

### S5 `phase2/karsmemory-reconciler` — KarsMemory CRD + binding ConfigMap + helm CRD

This slice ships the controller side of the Foundry Memory Store
binding K8s primitive only. Per §3 non-compete, `KarsMemory` is a
**binding/provisioning resource over Azure AI Foundry Memory Store**
— it *configures* FMS for a sandbox; it is **not** a separate
in-cluster memory backend. The runtime enforcement substrate stays on
Phase 1 (`cli/src/plugin.ts::ensureMemoryStore` lazy-create through
the router's Workload Identity + the existing `/memory_stores/*`
proxy in `inference-router/src/routes/inference.rs`). The compiled
JSON ConfigMap (`karsmemory-{name}-binding`) is the hand-off contract;
the sandbox-side informer that consumes it is deferred to S7.

#### Added

- **`KarsMemory` CRD** — `controller/src/kars_memory.rs`, group
  `kars.azure.com`, version `v1alpha1`, namespaced, shortname
  `cmem`. Spec fields: `storeName`, `sandboxRef.name`, `scope`,
  `retentionDays?`, `deleteOnSandboxDelete` (default `true`),
  `displayName?`. Status: `phase`, `observedGeneration`,
  `conditions`, `bindingConfigMapRef`, `versionHash`,
  `lastReconciledAt`. Print columns surface sandbox, store, scope,
  phase, age.
- **Pure compile module** — `controller/src/kars_memory_compile.rs`
  with `compile_to_binding()` + `version_hash()` (sha256 first 16
  bytes hex). 6 unit tests cover deterministic compile, full vs
  minimal spec round-trip, hash sensitivity to spec changes, hash
  stability across serde round-trip, and hash hex shape. Mirrors S4
  `inference_policy_compile.rs` shape.
- **Reconciler** — `controller/src/kars_memory_reconciler.rs`:
  finalizer `kars.azure.com/karsmemory-cleanup`, field manager
  `kars-controller/karsmemory`, SSA throughout. Compiles the
  spec, persists as ConfigMap (`karsmemory-{name}-binding`, key
  `binding.json`, labels `app.kubernetes.io/managed-by`,
  `kars.azure.com/karsmemory`,
  `kars.azure.com/artifact=claw-memory-binding`), sets full
  status with `Ready`/`Progressing`/`Degraded` conditions reusing
  `status/conditions.rs` (no condition-vocabulary fork). 7 unit tests.
- **CEL admission rules** — 4 rules in
  `controller/src/crd_validations.rs::kars_memory_validations()`:
  DNS-label `storeName` (1-63 chars, `^[a-z0-9]([-a-z0-9]*[a-z0-9])?$`),
  `sandboxRef.name` 1-253 chars, `scope` 1-256 chars, `retentionDays
  > 0` when present. Injected via existing `inject_spec_validations`
  helper. 5 unit tests.
- **Helm CRD** — `deploy/helm/kars/templates/crd-karsmemory.yaml`
  (184 lines) generated via the existing
  `helm_drift::dump_karsmemory_crd_yaml` dumper test (env-gated by
  `DUMP_CLAWMEMORY_CRD_YAML=1`). New drift-detection test pins
  helm-side YAML to Rust-derived schema; both round-trip.
- **`main.rs` wiring** — `kars_memory_reconciler::run` spawned in
  `tokio::select!` alongside the four prior reconcilers. CRD-missing
  exit is non-fatal (matches S1–S4 pattern).
- **Audit doc** — `docs/internal/security-audits/2026-04-27-phase2-karsmemory-reconciler.md`
  with two sign-offs, full STRIDE coverage, AGT boundary verification
  (AGT 3.3.0 carries no Memory Store module — confirmed against
  on-disk source), reuse map, out-of-scope set with explicit S7
  forward-references, and reproduction of the Memory Store auth
  caveat (Foundry project MI must hold `Azure AI User` on the
  resource group; token audience `https://ai.azure.com/`) inside the
  CRD module docstring so it travels with the schema.

#### Reuse map (no-duplication rule, §0.2 / §0.3)

11 existing seams reused:

1. `controller/src/status::conditions` — vocabulary + transition-time
   helpers used unchanged.
2. `controller/src/mcp_server::LocalObjectRef` — 5th semantic client
   (S1 signing/jwks, S2 profile, S3 agent-card, S4 guardrail-profile,
   S5 binding-config).
3. `controller/src/inference_policy_reconciler` (S4) — reconcile
   shape + finalizer pattern + non-fatal CRD-missing exit, copied
   verbatim.
4. `controller/src/inference_policy_compile` (S4) — compile-module
   shape (pure-fn + version_hash + tests).
5. `controller/src/crd_validations::inject_spec_validations` — same
   SSA-friendly CEL injector.
6. `controller/src/helm_drift::canonical_form` — drift comparison
   reused verbatim.
7. `cli/src/plugin.ts::ensureMemoryStore` (Phase 1) — existing
   GET-then-POST create path against Foundry; **not modified in S5**.
   S7 wires the consumer that reads our ConfigMap.
8. `cli/src/core/foundry-discovery.ts::FoundryEnsureMemoryStore`
   (Phase 1) — discovery + lazy-create signature; not duplicated.
9. `inference-router/src/routes/inference.rs` `/memory_stores/*`
   proxy (Phase 1) — the router holds the Workload Identity for
   Foundry calls; the controller has none. We do not give the
   controller Foundry credentials.
10. `inference-router/src/proxy.rs` idempotency map (Phase 1) —
    PUT/DELETE/PATCH on `/memory-stores/x` already declared
    non-idempotent; not modified.
11. RFC-3339 `chrono::Utc::now().to_rfc3339_opts` formatter — copy-pasted
    across reconcilers (lift to shared module deferred to S7).

#### Out of scope (deferred to S7+)

- **Foundry-side delete on CR delete** — finalizer cleans the binding
  ConfigMap only; `deleteOnSandboxDelete` is preserved in the
  compiled binding for the runtime path to act on.
- **Conflict detection** across multiple `KarsMemory` CRs targeting
  the same sandbox+scope pair — router-side dedupe at S7.
- **Retention enforcement** — spec carries `retentionDays`; runtime
  enforcement (Foundry TTL or scheduled `delete_scope` sweeps) wired
  in S7 alongside hot-reload (§10.4 #11).
- **Status `phase` matrix beyond Ready/Degraded** — full S7 matrix
  cluster-wide.
- **Cross-namespace `sandboxRef`** — out of scope by design.

#### Test count delta

- Controller: 218 → 238 (+20 tests). Workspace total green.

#### §14.6 impact

Strengthens column 7 (Foundry / M365 integration) — the fifth full
CRD reconciler in the family lands. Phase 2 §14.6 column 12
(Governance as K8s primitives) at 4/5 differentiator CRDs; only
`KarsEval` (S6) outstanding.


## [Unreleased] — PR #44 `dev → main` uplift

This entry covers **186 commits** on `dev` since `main`, structured as Phase 0
(seams + safety net) and Phase 1 (protocol freshness + minimal schema). Every
capability cites code; every capability-introducing PR shipped a security-audit
doc under `docs/internal/security-audits/` (75 docs total at the time of writing;
see that directory for the full evidence trail).

### Phase 0 — provider seams + compat suite + CI gates

#### Added
- **Provider seams (Phase 1)** — `PolicyDecisionProvider`, `AuditSink`,
  `SigningProvider` traits with in-tree `impl … for Governance` (router crate);
  each contract reachable via `Arc<dyn Trait>` view of the same
  `Arc<Governance>`. A fourth `MeshProvider` seam is **plugin-side by
  design** — the router's `providers/mesh.rs` is a documentation-only trait
  file.
- **Outage-mode dispatch** (`providers/outage.rs`) — `Strict` (prod default,
  fail-closed), `CachedRead` (allow if cached decision < TTL), `DegradedDev`
  (fail-open with warning label, dev only). Configurable per-`KarsSandbox`
  via `spec.agt.outageMode`.
- **Six blocking CI gates** under `ci/`: `check-loc.sh` (LOC budget),
  `no-stubs.sh` (no `TODO/FIXME/unimplemented!`), `no-custom-crypto.sh`
  (forbids hand-rolled crypto outside provider seams + vendored SDK),
  `no-null-provider-prod.sh` (Null* providers blocked unless
  `kars.azure.com/dev-only` label set), `security-audit-required.sh`
  (per-PR audit-doc enforcement, 2 sign-offs), `vendored-patch-audit.sh`
  (forces re-audit on AGT SDK bump), plus `a2a-module-isolation.sh`. Budget
  in `ci/loc-budget.yaml`.
- **75 security-audit docs** under `docs/internal/security-audits/` from the
  `_template.md` shape: threat-model delta, OWASP MCP/LLM mapping, AuthN/Z
  path, secret + key custody, egress-surface delta, audit events emitted,
  failure mode (fail-closed default), negative-test coverage, two sign-offs.
- **Behavioral conformance corpus** (`tests/conformance/`) — 8 specs:
  `signal-x3dh`, `signal-knock`, `signal-negative`, `oauth21-bcp`,
  `mcp-streamable-http`, `a2a-agent-card`, `ap2-commerce`,
  `sandbox-isolation`. Negative cases (tampered ciphertext, replayed message,
  wrong-issuer card, expired mandate) are mandatory per new endpoint.
- **Compat suite** (`tests/compat/`) — operator TUI flow with virtual-screen
  + outgoing-CR-payload assertions via a `blessed` mock harness.
- **5 cargo-fuzz targets** (`inference-router/fuzz/fuzz_targets/`) —
  `a2a-jws`, `a2a-base64url`, `deserialize-state`, `sanitize-chat`,
  `parse-streaming-pf`.
- **`docs/internal/agt-vendored-patch-audit.md`** — index of fixes applied to the
  vendored AgentMesh stack (SDK + relay + registry) with re-audit cadence on
  AGT SDK bumps.
- **`docs/internal/sigs-agent-sandbox-compat.md`** — `TranslateMode` / `OverlayMode`
  design for optional compat with `kubernetes-sigs/agent-sandbox`. Opt-in,
  no upstream dependency, no CI pin.
- **Hotspot decomposition (Pass 1 + 2)** with byte-equivalence proofs:
  - `inference-router/src/routes.rs` 4890 → 6 files (`routes/{inference,handoff,governance,mesh,egress,mod}.rs`); 1 allowlisted namespace fix.
  - `controller/src/reconciler.rs` 2326 → 1464 LOC.
  - `controller/src/mesh_peer.rs` 1970 → 1170 LOC; split into `mesh_peer/{mod,offload,pair}.rs`.
  - `inference-router/src/governance.rs` 1252 → 837 LOC.
  - `inference-router/src/handoff/mod.rs` 2075 → 1770 LOC.
  - `inference-router/src/spawn/docker.rs` 1199 → 762 LOC.
  - `cli/src/plugin.ts` 7455 LOC: `foundry-discovery.ts` and
    `router-client.ts` extracted.
- Repo tooling for behavioral-equivalence proofs (`tools/item-manifest/` +
  `tools/drift/drift.py`); baselines + allowlists under `tools/drift/`.
- **Federated-credential reaper** (`controller/src/fedcred_reaper.rs`, 232
  LOC, 4th `tokio::select!` arm in the controller event loop) — periodically
  GCs orphan federated credentials against the 20-fedcred-per-MI Azure cap;
  default 600 s, env override `FEDCRED_REAPER_INTERVAL_SECS`. 5 unit tests.
- **KEP-1623 status subresource on `KarsSandbox`** — `Conditions[]` +
  `observedGeneration`; controller stamps `Degraded=True` / `Ready=False`
  on the three validation-failure exits.
- **VAP / MAP set** in the controller Helm chart — `pods/exec|attach|portforward`
  ban on sandbox namespaces; deny posture-downgrades (isolation step-down,
  seccomp removal, `readOnlyRootFilesystem: false`); deny removal of
  `kars.azure.com/dev-only` label once applied; mutating policy auto-
  injects router sidecar + sets seccomp to `kars-strict`.

### Phase 1 — protocol freshness + minimal schema

#### Added
- **MCP 2026 Streamable HTTP** (`inference-router/src/mcp/`, 8 modules:
  `error`, `initialize`, `jsonrpc`, `oauth`, `oauth_layer`, `pipeline`,
  `streamable_http`, `tools`) — `POST /mcp` with full JSON-RPC 2.0 framing,
  `Mcp-Session-Id` semantics, batch support, oversized-frame reject;
  `tools/list` + `tools/call` dispatch; OWASP MCP Top 10 controls matrix at
  `docs/security-mcp-top10.md`.
- **OAuth 2.1 (RFC 8725 BCP)** — bearer-token verifier as a `tower::Layer`;
  PKCE, audience, expiry, resource-indicator, scope checks; gated by
  `McpServer.spec.productionMode: true`.
- **A2A 1.0.0** (`inference-router/src/a2a/`, 14 modules including
  `agent_card`, `agent_projection`, `card_server`, `card_signing`,
  `card_verifier`, `jsonrpc_dispatch`, `signature`, `snapshot_rebuild`,
  `trust_store`) — `/.well-known/agent.json` per-sandbox (Ed25519 detached
  JWS via `SigningProvider`); inbound `POST /a2a` JSON-RPC dispatch
  (`message/send`, `tasks/get`, `tasks/cancel`); hot-reloading
  trust-store snapshot for `kid → VerifyingKey`. Schema source:
  <https://a2a-protocol.org/v1.0.0/specification>. Ingress posture is
  gateway-only, surgical opt-in via `KarsSandbox.spec.a2a.expose: true` —
  see [ADR-0001](docs/adr/0001-a2a-ingress-front-edge.md).
- **AP2 commerce mandates** (`a2a/{ap2,mandate_signing,mandate_trust_store,
  message_send_ap2}.rs`) — IntentMandate detached-JWS sign/verify; per-tool
  `commerce.dailyCap` / `monthlyCap` / `counterpartyAllowlist` enforcement;
  type-safe `MandateTrustStore`.
- **`McpServer` CRD (schema-only)** + **`ToolPolicy` CRD (schema-only)** —
  `controller/src/{mcp_server,tool_policy}.rs`; CEL `x-kubernetes-validations`
  post-processed via `controller/src/crd_validations.rs` because kube-rs
  `CustomResource` derive does not emit the field (kube-rs#1557). Reconciliation
  ships in Phase 2.
- **`KarsPairing` CRD** + reconciler — operator-assisted pairing as a
  K8s-native operation (`controller/src/{pairing,pairing_reconciler}.rs`);
  `kars pair <a> <b>`.
- **Identity provider seam — Microsoft Graph agent identity** — production
  Graph client at `controller/src/providers/identity_*.rs` calling
  `POST /beta/servicePrincipals/microsoft.graph.agentIdentity`,
  `POST /beta/servicePrincipals/{id}/federatedIdentityCredentials`,
  `DELETE /beta/servicePrincipals/{id}`. Endpoints verified against
  learn.microsoft.com (commit `2114bf2`). +5 controller tests (147 total).
- **Policy hot-reload** — router subscribes via K8s informers + AGT SSE;
  applies new `ToolPolicy` / `InferencePolicy` in-process without pod
  rollout; provider-flag flip (`vendored ↔ agt`) also hot-reloads.
- **OTel GenAI SemConv 1.x** emission on every router span.
- **Gateway token via `secretKeyRef`** — `OPENCLAW_GATEWAY_TOKEN` is mounted
  from a K8s `Secret` instead of plain env, with a one-shot warning when
  legacy plain-env paths are exercised.
- **Three new CLI commands** — `kars a2a` (Phase 1 scaffold:
  `list-exposed`, `schema`), `kars convert` (Phase 0 skeleton),
  `kars pair`.
- **`docs/use-cases.md`** + **`docs/phase-0-1-capabilities.md`** + ADR-0001
  + OWASP MCP Top-10 controls matrix.

### Phase 0/1 — Recent fixes
- **Sub-agent re-spawn after handoff** — sub-agent trust + resume signals
  must use `restoreResp.sub_agent_results` (spawned), not
  `sub_agent_workspaces` (may be empty). `cli/src/plugin.ts:2164-2270`.
- **Vendor patch #21 (SDK)** — `SessionManager.initiateSession` returns
  `{reused: true}` when an incoming KNOCK already established a crypto-layer
  session (was throwing "Active session already exists").
- **`kars connect` port-forward error surfacing** — kubectl stderr is
  now displayed in the human-readable "address already in use" form.
- **Deduplicated chat replay** — long-standing duplicate-message UI bug
  triaged across plugin + sandbox image; investigation captured in session
  checkpoints.

### Engineering metrics (PR #44)
- **186 commits** on `dev` since `main`.
- **75 security-audit docs** under `docs/internal/security-audits/`.
- **26 vendor patches** (SDK 21 + relay 4 + registry 1).
- **6 blocking CI gates** + a2a-module-isolation + LOC budget.
- **8 conformance specs**, **1 compat spec**, **5 fuzz targets**.
- **205 Rust tests** (74 controller + 105 router + 26 integration); **207 CLI
  tests**.
- **4 CRDs total** — `KarsSandbox` + `KarsPairing` reconciled; `McpServer` +
  `ToolPolicy` schema-only.
- **21 CLI commands**, **10 skills** (8 Foundry + 2 internal), **5 Docker
  images**.

## [pre-PR-44 baseline]

### Added
- **Preflight RBAC checks for `kars up`** — new `cli/src/preflight.ts` queries effective permissions at subscription scope (`Microsoft.Authorization/permissions`), resource-provider registration, and preview-feature flags BEFORE Bicep runs, so operators fail in ≤30s instead of 20 minutes in. Prints copy-pasteable `az role assignment create` remediation commands with the exact missing actions. Escape hatch: `--skip-preflight`. See `docs/permissions.md` for the full role matrix + custom-role JSON.
- **`docs/permissions.md`** — canonical required-roles reference for `kars up`: Contributor + User Access Administrator (or Owner), per-action justification, least-privilege custom role, preview feature registration, and Entra `api://agentmesh` tenant-admin caveat.
- **Bidirectional Agent Handoff** — live-migrate agents between local Docker and AKS cloud with `kars handoff <name> --to cloud|local`. Supports both CLI-driven (operator) and LLM-driven (webchat) orchestration paths
- **Sub-Agent Handoff** — sub-agents are snapshotted (workspace + task state), destroyed on source, re-spawned on target, and injected with workspace + resume signal via E2E encrypted mesh
- **Stale AMID Cache Poisoning Fix** — three-layer defense: identity-based AMID rejection, prekey readiness gate, workspace inject retry with ack verification
- **Workspace Injection Pipeline** — tarball extraction with path traversal validation, `incoming/` file promotion to workspace root, `HANDOFF_FILES.md` manifest for agent discoverability
- **Handoff Decommission Cleanup** — reverse handoff deletes all cloud CRDs (parent + sub-agents); forward handoff destroys local sub-agent containers
- **Mesh Inbox Improvements** — protocol message filtering (hides handoff/ack messages), auto-decode of `file_transfer` base64 content
- **Native AGT Governance** — Rust-native governance module (replaces former Python sidecar) with PolicyEngine, TrustManager (0–1000, ±200 clamp, Ed25519 signed), SHA-256 Merkle audit chain, RateLimiter, and BehaviorMonitor
- **E2E Encrypted Inter-Agent Messaging** — Signal Protocol (X3DH + Double Ratchet) via AgentMesh relay/registry with KNOCK trust handshake
- **Content Safety via Foundry Guardrails** — Content Safety + Prompt Shields enforced server-side by Foundry (`Microsoft.DefaultV2`); the router parses `prompt_filter_results` annotations from model responses and reports flags to AGT governance for trust scoring and audit
- **Foundry Agent Service Integration** — web search, code execute, file search, image generation, memory via Foundry project endpoint
- **5-Image Architecture** — controller, inference-router, sandbox, agentmesh-relay, agentmesh-registry (governance runs natively in the router)
- **CLI `push --only <image> --apply`** — selective image builds with automatic pod restart
- **10 AGT Policy Rules** — shell-safety, inference rate-limiting, content safety, mesh trust gates, spawn governance, sensitive file deny, recon tool deny, cloud metadata deny
- **AGT Tool Execution Gate** — exec_command and http_fetch are evaluated by the native governance module before execution; fail-open with 2s timeout
- **Operator Dashboard** — real-time trust scores, audit chain, policy status, mesh connectivity
- **GitHub CI/CD** — Rust + TypeScript + Python lint/test, Bicep validation, Helm lint, Trivy security scan, Dockerfile lint, tag-triggered releases
- **Unit Tests** — Rust (controller + router) and TypeScript (CLI + plugin) covering controller, router, CLI, and governance
- **GitHub Templates** — issue templates (bug, feature, security), PR template, CODEOWNERS
- **Trace-ID correlation** — every inbound router request is assigned an opaque `x-trace-id` (or honors a client-supplied one), propagated to upstream Azure calls, tagged on all tracing spans, and stamped onto every AGT audit-chain entry. Unblocks multi-hop "why did this prompt fail" debugging without a rebuild loop.
- **Bounded-retry middleware for idempotent upstream calls** — `proxy::forward` now retries up to 3× with exponential backoff on transient Azure upstream failures (connection-reset, 502, 503, 504) for GET and `/embeddings` only. `/chat/completions`, `/completions`, `/responses` are never retried (non-idempotent). Configurable via `UPSTREAM_RETRY_MAX_ATTEMPTS` / `UPSTREAM_RETRY_INITIAL_MS`.
- **Handoff lifecycle metrics** — new Prometheus counters `kars_handoff_pending_events_total{result}` and `kars_handoff_phase_transitions_total{from,to,result}` so operators can see rate-limit cooldowns, token expirations, and phase-machine progress without tail-searching logs.
- **Route-level threat model** (`docs/threat-model/routes.md`) — walks every router group (inference, foundry, agt, mesh, handoff, egress, admin, health) with auth posture, input validation, and blast-radius analysis.
- **Repo tooling for behavioral-equivalence proofs** — `tools/item-manifest/` (syn-based fn-body hasher) + `tools/drift/drift.py` (comparator with allowlist) gates large mechanical refactors. Baselines and allowlists under `tools/drift/baselines/` and `tools/drift/allowlist-*.txt`.
- **Local dev stack** — `docker-compose.dev.yml` + YAML scenario runner (`cli/src/testing/scenario.ts`) so plugin/router behavior can be exercised against a zero-dep fake router without any Docker image builds. Drives the `rebuild → push → wait → debug` loop from >15min down to sub-second for protocol changes.
- **Test fixtures** — 8 sanitized Azure Foundry JSON fixtures + 3 axum-based fake servers (IMDS, AAD, Azure upstream) with a request recorder, all shared between Rust integration tests and the CLI fake-router runner.

### Fixed
- **`kars up` stepper numbering** — declared `totalSteps: 7` never matched the 9 runtime phases (10 with `--expose-registry`), and step 4 (`kubectl` configure) was missing its `stepper.done()` call so it appeared to silently disappear from the progress log. Total now tracks the actual branch count, and every step has an explicit completion.
- Router bind address fix for K8s probe accessibility
- K8s probe host field removal (kubelet defaults to pod IP)
- Missing transitive Python dependencies (typing_inspection, cryptography) via PyPI fallback
- 8 vendor patches for AgentMesh relay, registry, and SDK bugs (this baseline; the active count is **26 patches** as of PR #44 — see `docs/internal/agt-vendored-patch-audit.md`)
- Foundry Memory Store format — ensureMemoryStore creates full store with chat + embedding models; item format matches Foundry REST API spec

### Changed
- AGT inference rate limit bumped from 120 → 500 calls/60s (policy) and router token bucket from 100 → 500 global req/s (needed for multi-agent handoff traffic)
- Controller reconcile error requeue is now split by error kind: transient `kube::Error` keeps the 30s requeue, but `serde_json::Error` (malformed CR fields) now requeues at 300s instead of 30s. Malformed CRs won't heal on retry, so the longer back-off avoids log-spamming every 30s while a human edits the resource. Operators debugging a failed reconcile should expect a ~5-minute gap, not 30s. An `error!` log line is always emitted so the delay is never silent. See `controller/src/reconciler.rs::error_requeue_duration`.
- **`POST /sandbox/spawn` canonical field is now `agent_id` (was `name`).** The Rust `SpawnRequest` / `SpawnResponse` / `SubAgentEntry` / `SubAgentSnapshot` structs use `agent_id` as the field name, and responses serialise `agent_id` on the wire. For backward compatibility with in-flight plugins, `name` is accepted as a deserialise-only serde alias on `SpawnRequest` and `SubAgentSnapshot`; a payload that sets both `agent_id` and `name` is rejected with a 422 (duplicate field) to catch inconsistent clients. The bundled plugin has been migrated to send and read `agent_id`. Operators who call `/sandbox/spawn` directly (e.g. via curl or a custom client) should switch to `agent_id` — the `name` alias will be removed in a future release.
- **Canonical admin auth is now `Authorization: Bearer <token>`.** The legacy `x-kars-admin` header is still accepted but emits a one-shot `warn!` log on first use per process. It will be removed in a future release. No action required for operators using the bundled CLI; custom scripts should switch to `Authorization: Bearer`.
- **Router bounded graceful-shutdown.** `axum::serve().with_graceful_shutdown(...)` is now wrapped in `tokio::time::timeout`. Default timeout is `max(TERMINATION_GRACE_PERIOD_SECS − 5s, 10s)` (typically 25s). Override with `SHUTDOWN_TIMEOUT_SECS`. Long-running SSE streams past the budget are log-and-dropped instead of blocking pod termination indefinitely.
- **Router error-response format unified.** All router handlers now emit one of two documented shapes: a flat `{code, message, trace_id}` for internal endpoints, or the OpenAI-compatible `{error: {type, code, message}}` for inference/foundry endpoints. The constructors (`errors::flat`, `errors::openai`) are pinned by byte-exact unit tests. See `inference-router/src/errors.rs` and `docs/threat-model/routes.md`.
- **Internal: `inference-router/src/routes.rs` (4890 LOC) split into 6 files** under `routes/` (`inference`, `handoff`, `governance`, `mesh`, `egress`, `mod`). Byte-level equivalence proven by `tools/drift/drift.py` against the pre-split baseline; exactly 1 allowlisted namespace-resolution fix. No behavior change.
- **File-size policy** (`CONTRIBUTING.md`): any PR that pushes a source file past 1500 LOC must either split the file in the same PR or add a follow-up issue link. Enforced via manual review.

### Security
- Foundry-side Content Safety guardrails (`DefaultV2`) — content filter annotations parsed from model responses and reported to AGT governance
- iptables UID-based egress — agent process restricted to localhost
- Zero Azure credentials in agent container — router authenticates via Workload Identity
- Kata Confidential VM support — per-pod dedicated kernel
- Custom seccomp profile (219 allowed syscalls, 28 explicitly blocked)
- Domain blocklist (51k+ malicious domains)
- **`#[serde(deny_unknown_fields)]` on typed inbound DTOs** (`SpawnRequest`, `HandoffMeta`) — unknown fields are now rejected at deserialization. All other router handlers take `Json<serde_json::Value>` and forward opaquely.
- **Constant-time admin-token comparisons** via `handoff::constant_time_eq` — replaces 4 `==` compares across `routes.rs` (AGT trust/rate-limit endpoints) and `main.rs` (cross-pod bearer-auth middleware). Eliminates timing-side-channel risk.
- **Admin-endpoint Origin allowlist** — requests to admin routes with a browser `Origin` header are rejected unless the origin is on `ADMIN_ALLOWED_ORIGINS` (default: none). CLI/curl traffic (no `Origin`) is unaffected. Closes cross-site-request abuse vector on leaked admin token.
- **`cargo audit` CI job** — runs on every PR; currently `continue-on-error: true` pending triage-cadence decision. Caught RUSTSEC-2026-0098/-0099/-0104 during rollout (closed by bumping `rustls-webpki` 0.103.10 → 0.103.13).
- **Sandbox-hardening regression tests** — every hardening invariant (UID 1000, read-only rootfs, all caps dropped, seccomp strict profile, NET_ADMIN drop after init, iptables egress-guard, plugin+SDK root-owned read-only) is asserted by a controller-side reconciler unit test that fails on regression.
- **Fuzz + proptest coverage** — `cargo +nightly fuzz` targets for the handoff blob parser, blocklist domain parser, AGT policy evaluator, and safety-response parser. `proptest` coverage for handoff-chunking, Double-Ratchet state transitions, and K8s name validation.
- **Vendor dependency advisory closure** — pulled `rustls-webpki` 0.103.13 to close 3 live RUSTSEC advisories. Only remaining audit warning is a transitive `rand 0.8.5` soundness note via upstream `agentmesh 3.1.0` (requires upstream bump).
