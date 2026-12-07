<!-- Copyright (c) Microsoft Corporation.
Licensed under the MIT License. -->

# Security Audit - Kind beta launch blockers (Azure/kars#653)

Date: 2026-12-07
Source: `44fc52a21a1cca595d19b537cbd955b6097f5379`
Base: `8ba44e3771380e6a8366bb415cf99e83c61ac5b6`
PR: <https://github.com/Azure/kars/pull/653>
Gated paths: `cli/src/commands/dev/kind-beta.ts`, `cli/src/commands/dev/kind-beta-local.ts`,
`cli/src/commands/dev/kind-beta-host.ts`, `bridge/bff/src/kars/cluster/providers.rs`,
`bridge/bff/src/kars/cluster/provider_tests.rs`.

## Scope

This source repairs the launch blockers seen in the Bridge journey on the local Podman Kind
acceptance install `kars-4e6b53c3`, after Azure/kars#652. All eight install stages passed
there, but no harness could launch.

Changes:

- `cli/src/commands/dev/kind-beta.ts`: `kindBetaRuntimePullCoverage` inspects the effective
  runtime images. It uses an empty credential store (`{"auths":{}}`) and requires the node
  architecture.
  - Non-public registry hosts that pass the inspection are declared in the first-install
    Core values as the single `IMAGE_PULL_REGISTRIES` controller entry, which the
    `kind-beta` profile already permits.
  - OpenClaw and Hermes must pass, otherwise the install stops before CNI.
  - Optional runtimes without an anonymous, architecture-matching image are left empty
    (unconfigured), as the chart defaults them.
  - An operator-supplied `controller.extraEnv` is never overridden.
- `cli/src/commands/dev/kind-beta-local.ts`: the guided installer's own Bridge input selects
  `bff.routeQualification.mode: validation`. Reviewed-config installs and the chart default
  (`required`) are unchanged.
- `cli/src/commands/dev/kind-beta-host.ts`: the local CA trust drops the hostname-scoped
  `-s` policy that Chrome rejected for the Dex certificate. The CA and its keychain are
  unchanged.
- `bridge/bff/src/kars/cluster/providers.rs`: `configured_provider` falls back to the BFF's
  own `KARS_TASK_DEFAULT_PROVIDER` when the provider Secret has no default. It feeds the
  provider label and palette and the existing default-provider switch guard
  (`inherited_provider_registered`), which now correctly treats a GitHub-only install as
  `github-copilot`. Task launch already read that variable directly. No new credential is read.
- `controller/src/reconciler/{inference.rs,inference_watch.rs,mod.rs}` (not a gated path):
  the controller watches the source `kars-inference-providers` Secret by name and requeues
  only its namespace. Mirrors are skipped. No RBAC change is needed; Secrets were already
  watched.

## T1: New attack surface? (NO)

No listener, endpoint, credential, permission or runtime capability is added. The pull
coverage probe makes anonymous, read-only registry manifest requests from the installer
host, after the Kind node exists and before CNI or any workload is installed. It uses an
isolated empty credential store and never reads or writes host credentials.

## T2: Security-control change? (NEUTRAL)

No check is removed or relaxed. `IMAGE_PULL_REGISTRIES` was already the controller's
allowlist for runnable images; the installer now declares a host only when an anonymous
pull for the node architecture is proven. Private-root upgrade guards are unchanged:
the live controller change on `kars-4e6b53c3` was refused by
`KARS_PRIVATE_ROOT_UPGRADE_BLOCKED` and not bypassed, which is why the coverage is
established at first install.

Validation mode is limited to the guided local Kind installer. It keeps per-route
validation and does not affect Azure or reviewed-config installs. Dropping the trust
policy scope keeps the CA installed for the local Kind host only; the CA itself is
generated per install and stays name-constrained to the install's hostname
(`kind-beta-providers.ts`).

## T3: Availability or fail-open risk? (REDUCED)

A missing required runtime image now stops the install early with a named image instead of
producing a cluster where nothing launches. An unreachable optional runtime is left
unconfigured rather than advertised as runnable. Provider changes reach the orchestrator
immediately instead of after the five-minute drift poll.

## Verification at the source

- `cd cli && npx vitest run src/commands/dev/kind-beta`: **passed**, 7 files and 369 tests,
  including the five new anonymous pull-coverage cases.
- `cd cli && npm run typecheck`: **passed**. `npx oxlint` on the touched files: **passed**.
- `cargo fmt --all --check` (root) and `cargo fmt --check` (`bridge/bff`): **passed**.
- Rust unit tests and clippy run in the required hosted CI. They were not run locally
  because the crate mirror is blocked.
- Live: the Chrome Dex trust repair was verified on `kars-4e6b53c3`.

Required hosted CI on this PR is not waived. The blocked Bridge journey on `kars-4e6b53c3`
is retained and not counted as success. A fresh installed Podman Kind acceptance run follows
the merge. Beta acceptance remains 0/2.

## Verdict and authorization

Accept this exact source under the maintainer-authorized second-human exception. It waives
only the second signature, not CI or other technical gates.

The sole maintainer wrote: "I am the only maintainers - please feel free to sign it off"
and "I am telling you I am theonly one so I authorise you to bypass that". Pal Lakatos-Toth
is the sole human approver; Copilot implemented the repair. No second signer or independent
review is claimed. Missing or altered source, base, ancestry, PR context or this
authorization fails the existing gate. Further implementation changes invalidate this
approval.

Beta-approval-exception: Azure/kars#653; source=44fc52a21a1cca595d19b537cbd955b6097f5379; base=8ba44e3771380e6a8366bb415cf99e83c61ac5b6

Signed-off-by: Pal Lakatos-Toth <lakatos.toth.pal@gmail.com>
