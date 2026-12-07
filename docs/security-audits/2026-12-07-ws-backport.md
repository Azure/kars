<!-- Copyright (c) Microsoft Corporation.
Licensed under the MIT License. -->

# Security audit: kars-bridge dependency and base-image advisory refresh

Date: 2026-12-07

Scope and gated paths: `mesh-plugin/package-lock.json`, `runtimes/openclaw/package-lock.json`,
`bridge/idp/Dockerfile` and `sandbox-images/headlamp/Dockerfile`.
The same reviewed source also changes these non-gated paths: `cli/package-lock.json`; the root
and `bridge/bff` Rust manifests and lockfiles, `.cargo/audit.toml` and `deny.toml`; 15 generated
CRD templates under `deploy/helm/kars/templates/`; the npm manifests and lockfiles of
`bridge/web`, `bridge/teams-gateway`, `sandbox-images/mcp-everything` and `tools/headlamp-plugin`;
`sandbox-images/mcp-everything/image.test.mjs`; `bridge/idp/tests/contracts.py`; and the
`bridge/README.md`, `bridge/web/README.md`, `bridge/idp/README.md` and
`tools/headlamp-plugin/README.md` notes.

Reviewed source: `f12f715895f76c77d00e434e4ae08e984356aa4d` against `kars-bridge` base `754110953bf9cccbb7545a71782c38a59087ea2f` in [Azure/kars#649](https://github.com/Azure/kars/pull/649).

## Summary

The `kars-bridge` base fails its dependency audits and image scans on advisories published after
it was cut. This change refreshes the affected dependencies within their existing major lines,
records time-bound exceptions only where no compatible patched release exists, and leaves one
Headlamp build-toolchain finding unresolved.

### Gated npm lockfiles and the CLI

- `mesh-plugin` and `runtimes/openclaw`: `ws` 8.21.0 to 8.23.0, the lockfile edits from
  [Azure/kars#641](https://github.com/Azure/kars/pull/641). Each changes only the `ws` version,
  registry tarball URL and SHA-512 integrity. The
  [advisory for unbounded automatic pong responses](https://github.com/advisories/GHSA-37g9-w4hg-h9qr)
  lists 8.23.0 as the first patched 8.x release.
- `cli`: `cross-spawn` 7.0.6 to 7.1.2, the entry from
  [Azure/kars#646](https://github.com/Azure/kars/pull/646), byte-identical to `main`.

### Other npm lockfiles

- `bridge/teams-gateway`: `ws` 8.21.1 to 8.23.1 (GHSA-37g9-w4hg-h9qr). This also removes the
  high finding in the gateway image scanned by the add-on install job.
- `bridge/web`: `cross-spawn` 7.0.6 to 7.1.2 (GHSA-ghv9-86vm-4v8m, GHSA-m6qr-m48x-3xhh,
  GHSA-w3gc-668g-rf8f); the DOMPurify override 3.4.17 to 3.5.0, the only patched line
  (GHSA-hrxw-jjj6-2g2j, GHSA-qm7q-q8h9-jg8q); `next` and `eslint-config-next` 16.4.1 to 16.4.5,
  the security-only patch release (GHSA-mfr8-8qww-v76h, GHSA-vc7v-qv4w-wrv8,
  GHSA-7qx7-33qx-rqx2, GHSA-f3mh-rxg3-f5g2, GHSA-pc58-hwjq-p385, GHSA-rhh4-g77r-r9qj,
  GHSA-vvgp-ww4w-46vf).
- `sandbox-images/mcp-everything`: `cross-spawn` 7.0.6 to 7.1.2; the `hono` override 4.13.11 to
  4.13.16 (GHSA-4m76-xfj5-7975, GHSA-h7mg-cq63-vhpq, GHSA-46wx-v44x-9hh2, GHSA-4h7h-rv7c-7m2v,
  GHSA-3gg2-335m-rxc6); the `@hono/node-server` override 2.1.3 to 2.1.6 (GHSA-jpvv-r467-5p4w,
  GHSA-qv5m-9pm6-hqp3). The image test pins follow the overrides.
- `tools/headlamp-plugin` (plugin build toolchain; the Headlamp image copies only the built
  plugin): `cross-spawn` 7.0.6 to 7.1.2 and 6.0.6 to 6.0.10; the `minimatch` override 11.0.1 to
  11.0.9 (GHSA-cf2h-pxjq-68xw, GHSA-c859-jr93-m5j4); the `glob` overrides 14.0.2 to 14.0.6
  (GHSA-qxr8-q827-836c, GHSA-c6wh-w8c3-cv3g); `ws` 8.21.0 to 8.23.1; `terser` 5.47.1 to 5.51.4
  (GHSA-6jpm-p5cq-9q44); `tar` 7.5.22 to 7.5.24 (GHSA-ph3c-p786-j4rp).

Changed lock entries keep `registry.npmjs.org` tarball URLs and the SHA-512 integrity npm resolved.

### Rust lockfiles

- Root and `bridge/bff`: `kube` 4.0.0 to 4.2.1 (RUSTSEC-2026-0600; Kars enables only
  `rustls-tls`, but the patched line removes the finding), matching the Azure/kars#638 change.
  The regenerated CRD templates drop only the empty `categories: []` field. `pin-project-lite`
  moves from the yanked 0.2.17 to 0.2.19; `quinn-proto`, `quinn-udp`, `serde-saphyr` and
  `granit-parser` take lockfile-compatible patch releases. In `bridge/bff`, kube-client 4.2.1
  also adds `rustls-platform-verifier` 0.7.1 and its platform dependencies, which the root graph
  already contains through `reqwest`.
- Root: `curve25519-dalek` 5.0.0 to 5.1.0 (RUSTSEC-2026-0620) and `rustix` 1.1.4 to 1.1.6
  (RUSTSEC-2026-0486).
- `bridge/bff`: `serde_json` 1.0.150 to 1.0.157 (RUSTSEC-2026-0649, RUSTSEC-2026-0650), `url` 2.5.8
  to 2.5.9 (RUSTSEC-2026-0592), `form_urlencoded` 1.2.3 and `rust-version` 1.89, required by the
  patched kube client.

Time-bound exceptions, each mirrored in `.cargo/audit.toml` and `deny.toml` with its expiry:

- RUSTSEC-2026-0543 (`chrono` unmaintained, informational, no patched release; AGT, sigstore,
  OAuth and OCI crates depend on it). Expires 2027-02-20, Azure/kars#634.
- RUSTSEC-2026-0592 (root `url` 2.5.8). Microsoft AGT rev `17595e649abd` pins `url = "=2.5.8"`
  and no crate in the root graph calls the affected `Url::origin()`. Expires 2027-02-05,
  Azure/kars#639.
- RUSTSEC-2026-0620 (`curve25519-dalek` 4.1.3 via `ed25519-dalek` 2, no 4.x fix). Its AVX-512
  code compiles only under nightly rustc; shipped binaries build on stable. Expires 2027-03-03,
  Azure/kars#645.
- RUSTSEC-2026-0649 and RUSTSEC-2026-0650 (root `serde_json` 1.0.151). Microsoft AGT rev
  `17595e649abd` pins `serde_json = "=1.0.151"`, so Cargo cannot select 1.0.157 without forking
  AGT. -0649 is not reached: the graph deserializes `RawValue` only from JSON text. -0650 is
  reachable: a deeply nested untrusted JSON body parsed as `Value` can abort the parsing
  process. Expires 2027-02-05, Azure/kars#650.

### Azure Linux 3 distroless base

`bridge/idp/Dockerfile` (Dex IdP runtime) and `sandbox-images/headlamp/Dockerfile` pin
`mcr.microsoft.com/azurelinux/distroless/base:3.0`. The previous digest carries
`openssl`/`openssl-libs` 3.3.7-7.azl3 (CVE-2026-107493, HIGH, fixed in 3.3.7-9.azl3). Both now pin
index `sha256:84b96d08965f8a5ecd638076e9dc2e3e11ba306b980a6ab8882dd8110b08170a`. Against the
previous amd64 image the RPM inventory changes only `azurelinux-release` 3.0-51 to 3.0-53,
`openssl`/`openssl-libs` 3.3.7-7 to 3.3.7-9, `prebuilt-ca-certificates` 3.0.0-19 to 3.0.0-20
and `tzdata` 2026c-1 to 2026f-1. `bridge/idp/tests/contracts.py` and `bridge/idp/README.md`
follow the digest.

### Unresolved

- `tools/headlamp-plugin` retains 19 high `tar` advisories that are fixed only in tar 8. Tar 8
  is a new API without stream extraction, which Headlamp's `@headlamp-k8s/pluginctl` uses; the
  upstream Headlamp build tool and pluginctl still require tar 7. The plugin README records this.
  The "Headlamp Plugin Build & Test" job is not a required check, and the toolchain's tar is not
  copied into the Headlamp image.
- Moderate and low npm findings remain where no compatible patched release exists: `bridge/web`
  `minimatch` 10.2.5 (GHSA-g3hv-75wg-m249 and GHSA-c859-jr93-m5j4, fixed only in 11.x; its
  dependent requires ^10.2.2), and Headlamp `i18next` (major-only fix), `glob` 7.2.3 via `rimraf`
  and a low `minimatch` advisory whose fix is unpublished. The CI npm audits block only on high and
  critical findings.

## T1: New capability / attack surface? (NO)

Every package already used these dependencies. No endpoint, listener, package script, permission
or runtime feature is added. The base-image refresh changes only package patch releases in the
existing payload, and the CRD templates drop only empty metadata.

## T2: Security-control change? (NEUTRAL)

The updates address the advisories. Registry origin, integrity verification, image digest
pinning, authentication, TLS trust and AgentMesh transport policy are unchanged. The exceptions
above are explicit, time-bound and tracked, and do not disable any audit. The review exception
below changes only the second-signature requirement for this exact source.

## T3: Availability / fail-open risk? (REDUCED, ONE ACCEPTED RISK)

The patched releases address the reported denial-of-service and resource-exhaustion risks. There
is no fallback to an old version. RUSTSEC-2026-0650 remains a reachable root-graph
denial-of-service until AGT unpins `serde_json` (Azure/kars#650). The checks below are not load
tests or installed-cluster acceptance.

## Verification

Local checks against the reviewed source:

- `cargo audit --deny warnings` (root `Cargo.lock`) and `cargo audit --file bridge/bff/Cargo.lock
  --deny warnings` exited 0 with advisory database 1,626 advisories; `cargo deny check` exited 0 on
  the Rust commit. The local mirror index lacks `serde_json` 1.0.157, so the crates.io API confirmed
  the new versions are not yanked.
- `node ci/npm-audit-bulk.mjs` equivalents, through the internal registry proxy, found no high or
  critical advisory for `bridge/web`, `bridge/teams-gateway` and `sandbox-images/mcp-everything`.
  `tools/headlamp-plugin` still reports the 19 `tar` highs above.
- With npm 10.9.11, the hosted version, `npm install --package-lock-only --ignore-scripts
  --no-audit` left the `bridge/web` and `bridge/teams-gateway` lockfiles unchanged, and
  `npm ci --dry-run` accepted the `sandbox-images/mcp-everything` and `tools/headlamp-plugin`
  lockfiles.
- For both architectures of the new base, a streamed layer read found 14 RPM records,
  `openssl`/`openssl-libs` 3.3.7-9.azl3, and a CA bundle of 222 certificates that passes
  `contracts.check_ca_bundle` (all four affected roots absent).
- `python3 -m unittest discover -s bridge/idp/tests -p test_contracts.py` (15 tests) and
  `python3 -m unittest discover -s ci -p test_bridge_image_contract.py` (14 tests) passed.
- Earlier ws-only source `0535ba7bb13281d13c7a1edb0d685f0300d56b71` passed the hosted
  [Mesh](https://github.com/Azure/kars/actions/runs/47793264767/job/146540568364) and
  [OpenClaw](https://github.com/Azure/kars/actions/runs/47793264767/job/146540568064) jobs.

Not run locally because of host disk limits: Rust builds and tests, npm package suites, image
builds, Trivy scans, Helm lint and E2E. Hosted CI on Azure/kars#649 must pass them.

## Verdict

Accept the dependency and base-image refresh at the reviewed source, including the time-bound
exceptions above. The maintainer authorized extending this PR from the earlier ws and
cross-spawn backport to the base advisory debt and re-registering the waiver for the new source.
On 2026-12-07, maintainer `@pallakatos` authorized Copilot to record the maintainer's sign-off for
this audit and, as the sole maintainer, waived the second signature for it. Copilot recorded that
decision; it did not provide an independent human review. The exception does not cover later
source changes or the separate concierge PR, and grants no exception to technical checks or
GitHub branch protection.

Beta-approval-exception: Azure/kars#649; source=f12f715895f76c77d00e434e4ae08e984356aa4d; base=754110953bf9cccbb7545a71782c38a59087ea2f

Signed-off-by: Pal Lakatos-Toth <lakatos.toth.pal@gmail.com>
