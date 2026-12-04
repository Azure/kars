# kars — Supply-Chain Hardening

This document describes the kars build, sign, and verify pipeline
for container images and Rust dependencies. It is the operator's
reference for what `cargo deny`, `cosign verify`, and the CI rows
actually check, and how to extend them.

> **See also:** [Supply-chain posture & OpenSSF Scorecard notes](../security/supply-chain-posture.md)
> records how kars addresses (or deliberately accepts) each Scorecard finding —
> the *policy* counterpart to this *pipeline* reference.

## At a glance

| Layer                | Tool                  | Where it runs                          | Required |
|----------------------|-----------------------|----------------------------------------|----------|
| Rust advisories      | `cargo audit`         | `.github/workflows/ci.yml` (advisory)  | No (continue-on-error) |
| Rust supply-chain    | `cargo deny`          | `.github/workflows/ci.yml`             | **Yes**  |
| Node advisories      | `npm audit`           | `cli-build`, `runtime-openclaw-build`, `mesh-plugin-build` jobs | **Yes** (>= high) |
| Filesystem CVE       | `trivy fs`            | `security-scan` job                    | **Yes**  |
| Image CVE            | `trivy image`         | `container-scan` job                   | **Yes**  |
| Image signature      | `cosign verify`       | `cosign-verify` job (PR dry-run)       | **Yes** (recipe pinned) |
| SLSA build provenance | BuildKit (`provenance: true` on `docker/build-push-action`) | `image-sign-sbom.yml` | **Yes** (tag push) |
| SBOM (SPDX)          | `syft` (anchore/sbom-action) | `image-sign-sbom.yml`           | **Yes** (tag push) |
| Image signing        | `cosign` keyless OIDC | `image-sign-sbom.yml`                  | **Yes** (tag push) |
| Dockerfile lint      | `hadolint`            | `dockerfile-lint` job                  | **Yes**  |

> **About SLSA.** On tagged release builds, `docker/build-push-action` runs with `provenance: true`, which makes BuildKit emit a SLSA-format build-provenance attestation alongside the image (attached to the registry as an OCI attestation manifest). Combined with the cosign keyless signature and the SPDX SBOM, every signed image has a verifiable record of *what* was built, *how* it was built, and *with what dependencies*. Verification recipes are below.

## Dependency updates

Dependency rollups must retain the audit gates and update related packages
together. All CodeQL actions in a workflow must use the same release; Dependabot
groups those updates to prevent initialization/analysis version mismatches.
The mesh and OpenClaw packages override the vendored AGT SDK's `js-yaml` dependency
to the patched 4.3.2 release without changing the SDK tarball.
The Headlamp plugin's build-only dependency tree pins patched `@vitest/mocker`,
`minimatch`, and `webpack-dev-middleware` versions even where Storybook's declared
ranges lag behind. The stable `@kinvolk/headlamp-plugin@0.14.0` toolchain still
resolves `webpack-dev-middleware@6.1.3`, so upgrading to that released toolchain
would not remove the vulnerable resolution; the later 0.15 prerelease is not a
supported stable replacement. Retain the overrides with passing Headlamp build,
Webpack-backed Storybook tests that fetch the dynamically emitted lazy story
asset over HTTP, and a smoke test of the actual `npm run start` command that
verifies its initial plugin copy and subsequent watch-triggered rebuild/copy.
`headlamp-plugin start` uses Vite build-watch mode; it does not start an HTTP
dev server.
CI audits this tree online with `ci/npm-audit-gate.cjs`, which fails on any
high or critical advisory unless `tools/headlamp-plugin/npm-audit-allowlist.json`
lists that exact package and GHSA ID with a tracking issue and an unexpired
date. The gate also fails when npm audit errors or an allowlist entry expires,
and warns about entries no longer reported. The only entry covers `tar` 7.x
advisories fixed only in `tar` 8, which the Headlamp toolchain does not yet
support; Kars never runs the `headlamp-plugin install`/`update` commands that
extract archives with it (tracked in #647, expires 2027-03-03). Lower-severity
advisories remain visible in its output and are not represented as fixed.
These packages are not shipped with the plugin. `deepmerge` remains tracked
until its upstream project publishes a patched release.

The benchmark gate compares the base revision with the candidate on the same
runner and Rust toolchain, rather than treating historical hardware timings as
an absolute limit. It retains the configured 25% regression threshold and fails
when a required benchmark measurement is missing from either revision.

TypeScript jobs install the committed lockfiles with `npm ci`. LangGraph and
the compatibility/conformance test packages have dedicated typecheck, test,
and audit rows; the Headlamp plugin has build, Webpack-backed Storybook
dev-server smoke-test, and allowlist-gated high-severity audit steps.

## `deny.toml`

`deny.toml` lives at the workspace root. It pins four sections:

- `[advisories]` — RUSTSEC database is checked at every PR. The
  `ignore` list contains advisories with documented rationale; do
  **not** add IDs here without a comment explaining why the call
  site is non-attacker-observable. Current ignores:
  - `RUSTSEC-2023-0071` (rsa Marvin timing attack) — pulled by
    Sigstore's OpenID Connect flow. Kars uses RSA only for public-key
    signature verification, not private-key decryption. Router JWT
    verification delegates RSA to released `rsa` 0.10 APIs with the
    previous verifier's key-size bounds (no added minimum, 4096-bit
    maximum); other JWT operations use AWS-LC. Existing RSA issuers are
    not forced to rotate keys by this update. New RSA keys should
    still be at least 2048 bits.
  - `RUSTSEC-2024-0449` (unsafe-libyaml unmaintained) — pulled by
    `serde_yaml` via kube, AGT `agentmesh`, and Kars crates. Expires
    2027-02-04; tracked in Azure/kars#595.
  - `RUSTSEC-2026-0600` (kube-client `openssl-tls` trusts OpenSSL's
    default CA store) — Kars enables only kube's `rustls-tls`
    connector, and `[bans]` rejects `openssl` and `hyper-openssl`. The
    fixed kube 4.2.1 requires Rust 1.89. Expires 2027-03-03; tracked in
    Azure/kars#644.
  - `RUSTSEC-2026-0620` (curve25519-dalek AVX-512 backend) — 5.x is on
    the fixed 5.1.0; 4.1.3 via `ed25519-dalek` 2 has no fix, and its
    AVX-512 code compiles only on nightly rustc. Shipped binaries build
    on stable. Expires 2027-03-03; tracked in Azure/kars#645.

  `RUSTSEC-2026-0387` (crypto-bigint timing variability) is no longer
  ignored: JWT verification uses AWS-LC plus `rsa` 0.10 for compatible
  RSA public verification; the latter and Sigstore 0.15 / OpenID Connect
  4.1 use crypto-bigint 0.7.11, which is patched.

  JWT verification also rejects weak, small-order Ed25519 issuer keys, which
  can authenticate forged claims. Issuers using such keys must rotate them.
- `[licenses]` — allow-list of SPDX identifiers. Adding a new
  third-party dependency that introduces a license outside the
  allow-list will fail CI.
- `[bans]` — banned crates and version-skew detection. `openssl` and
  `hyper-openssl` are banned so kube's affected `openssl-tls` connector
  cannot be enabled.
- `[sources]` — forbids non-crates.io git sources by default.

## Image signing

kars images are signed in two flows:

- **Tag releases (`v*`)** — signed with Notation against an Azure
  Key Vault key (`.github/workflows/image-sign-sbom.yml`). SBOMs are
  generated with `syft` and uploaded as build artifacts.
- **`dev` / `main` push** — built and pushed to GHCR by
  `image-cache-publish.yml`. SBOM generation is recommended as a
  follow-up; signing on every push is intentionally deferred (signs
  add cost on hot rebuild paths).

### Verifying signatures (keyless OIDC)

The `cosign-verify` CI job pins the verification recipe. To verify
locally against a tag-release image:

```bash
cosign verify \
  --certificate-identity-regexp "^https://github.com/Azure/kars/" \
  --certificate-oidc-issuer "https://token.actions.githubusercontent.com" \
  ghcr.io/azure/kars-controller@sha256:<digest>
```

The `cosign-verify` job runs in PR mode as a **dry-run** because
PR-rebuilt images are not always signed. The verification command is
echoed into the job summary so reviewers can replay it against a
specific digest.

## Image-tag convention

The kars repo convention is `:latest` as the *default*
operator-image tag (controller, inference-router, sandbox base). This
is intentional: the controller's image-tag drift across v11–v25
caused hard-to-debug incidents, and `:latest` plus
`imagePullPolicy: Always` keeps the cluster on the most recently
published digest.

In production, operators are expected to override the tag at install
time with a digest pin:

```bash
helm install kars deploy/helm/kars \
  --set controller.image.tag="@sha256:<digest>"
```

The CNCF AI Conformance suite under `tests/cncf-conformance/` enforces
the minimum bar: every `image:` reference must declare an explicit
tag or digest. Implicit `:latest` (no tag at all) is forbidden. The
exact criterion identifier tracks the upstream conformance release the
suite is pinned to — see the suite's README for the current mapping.

## SBOM

Tag-release SBOMs are built with `syft` and attached as build
artifacts. To attach SBOMs to GHCR images on every `dev`/`main`
push, wire `anchore/sbom-action` into `image-cache-publish.yml` and
follow up with `oras attach --artifact-type application/spdx+json`
to publish the SPDX JSON as an OCI artifact alongside the image.

## CNCF conformance

`tests/cncf-conformance` runs as a workspace test crate on every PR.
It writes `CONFORMANCE-REPORT.md` and fails the build on any
non-passing criterion. See `docs/operations/branch-protection.md` for
which jobs are required checks.
