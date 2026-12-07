<!-- Copyright (c) Microsoft Corporation.
Licensed under the MIT License. -->

# Security Audit - Concierge activation successor (Azure/kars#638)

Date: 2026-12-07
Source: `fefd35e677c94a5999a7c5156da9c8a5bf68b1d4`
Base: `33de214a12b78cedd2d8dcf2ac286aaf7778565d`
PR: <https://github.com/Azure/kars/pull/638>

## Scope

This exact source retains the qualified concierge source `a639732d` and adds
four Kind install repairs found during local Podman acceptance. It also merges
`kars-bridge` after Azure/kars#649:

- `a6212acd8`: before installing Core, the local recovery path checks the
  TLS-verified in-cluster API Service. `image-cache-publish.yml` gains an
  opt-in, `workflow_dispatch`-only ARM64 controller candidate build. That job
  uses the maintained AL3 `controller/Dockerfile` and commit-pinned actions.
  It pushes by digest only, attests provenance and uploads a digest receipt.
  Normal cache publishing and every image tag are unchanged.
- `58bdf0775`: initial Helm adoption uses the sealed first-install path.
  Governed provider credentials are published before the SRE rollout check, so
  a configured GitHub Copilot provider activates without an Azure endpoint.
  Later upgrades keep the controller precondition.
- `d29cfa750`: stopping the setup concierge now destroys idle browser sockets,
  so Ctrl-C no longer hangs. Listener, origin, token and session checks are
  unchanged.
- `a6e7bab8a`: a shared private scope can now accept a controller credential
  rollout before the scope is published, but only through the existing strict
  ReplicaSet-history proof. A missing receipt is accepted only when the
  workspace grant does not yet publish that scope's epoch. Published scopes
  still require the exact projector receipt. Namespace, epoch, parent, claim,
  image, label and observer drift are still rejected.
- `fefd35e67`: merges `kars-bridge` at `33de214a`, the Azure/kars#649 advisory
  refresh, without changing its dependency choices or time-bound exceptions.
  The audit-gate test conflict keeps both PRs' records.

The three earlier records remain immutable and carried unchanged:

- [`2026-11-26-browser-concierge.md`](2026-11-26-browser-concierge.md)
- [`2026-11-26-browser-concierge-dependencies.md`](2026-11-26-browser-concierge-dependencies.md)
- [`2026-11-26-browser-concierge-qualified.md`](2026-11-26-browser-concierge-qualified.md)

The approval-only successor changes only this record and the existing
gate/test/README plumbing.

## T1: New attack surface? (NO)

No listener, endpoint, credential store or runtime capability is added. The
new workflow job runs only on manual dispatch with an explicit input and has
job-scoped `packages`, `id-token` and `attestations` write permissions. It
cannot replace a release or cache tag.

## T2: Security-control change? (YES, NARROWED)

Before scope publication, private activation can rely on the existing
ReplicaSet-history proof instead of the receipt that the controller can only
write after publication. That proof still requires a retained ReplicaSet owned
by the consumer Deployment. Its template must match the reviewed digest, and
only controller credential-rollout fields may differ. Malformed observer
projection fails closed. API Service checks keep TLS verification.

## T3: Availability or fail-open risk? (REDUCED)

The repairs remove a guaranteed first-install activation failure, a setup
hang and a premature SRE readiness wait. No check is skipped on failure. The
#649 exceptions keep their recorded expiries and issues, including the
reachable RUSTSEC-2026-0650 denial-of-service tracked in Azure/kars#650.

## Verification at the source

- `npm test --prefix cli` on `a6e7bab8a`: **passed**, 6,693 tests, 2 skipped.
  `npm run typecheck` and `npm run lint` **passed** (lint: 0 errors).
- The two new history-acceptance tests failed on the previous source and pass
  on `a6e7bab8a`; 40/40 activation reconciliation tests pass.
- After the merge, `npx tsc --noEmit -p cli` **passed**. The activation and
  setup-server suites **passed**, 64 tests.
- `cargo metadata --locked` **passed** for the root workspace. Both merged
  Rust lockfiles are byte-identical to `kars-bridge` at `33de214a`.
- The merged `tools/headlamp-plugin` lockfile reports the same 108
  pre-existing `npm ls --package-lock-only` findings as both parents.
- `PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest discover -s ci/tests -p security_audit_gate_test.py`
  **passed**, 419 tests, on the merged source before this approval.

Required hosted CI on this PR is not waived. The earlier failed local Podman
activation attempt is retained and was not counted as success. A fresh
installed Podman Kind acceptance run follows the merge. Beta acceptance
remains 0/2.

## Verdict and authorization

Accept this exact source under the maintainer-authorized second-human
exception. It waives only the second signature, not CI or other technical gates.

The sole maintainer wrote: "I am the only maintainers - please feel free to
sign it off" and "I am telling you I am theonly one so I authorise you to
bypass that". Pal Lakatos-Toth is the sole human approver; Copilot implemented
the repairs. No second signer or independent review is claimed. Missing or
altered source, base, ancestry, PR context, any historical record or this
authorization fails the existing gate. Further implementation changes
invalidate this approval.

Beta-approval-exception: Azure/kars#638; source=fefd35e677c94a5999a7c5156da9c8a5bf68b1d4; base=33de214a12b78cedd2d8dcf2ac286aaf7778565d

Signed-off-by: Pal Lakatos-Toth <lakatos.toth.pal@gmail.com>
