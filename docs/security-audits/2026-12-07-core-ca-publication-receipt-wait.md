<!-- Copyright (c) Microsoft Corporation.
Licensed under the MIT License. -->

# Security Audit - Core CA publication receipt wait (Azure/kars#652)

Date: 2026-12-07
Source: `790d6e8f9b0bd8d6d76659432725ba6ec01469ce`
Base: `033f9e24a4e6d126a3e44f5b79abeeb104abea87`
PR: <https://github.com/Azure/kars/pull/652>
Gated paths: `cli/src/commands/dev/kind-beta-providers.ts`.

## Scope

This source fixes the timing race seen at "Activate inference" during the local Podman Kind
acceptance attempt `kars-28a4b648`, after Azure/kars#651.

The installer reached the CA-publication Core upgrade before the controller had written
its receipt for the SRE rollout. CLI qualification had accepted that rollout through the
existing ReplicaSet-history proof, which is valid only before the scope epoch is published.
The chart continuity guard accepts controller receipts only, so its server-side preflight
rejected the upgrade. The controller wrote the receipt six seconds later, and a re-render
then succeeded.

Changes:

- `cli/src/lib/private-activation-reconciliation.ts`: `reviewedControllerRollout` gains an
  optional `receiptOnly` argument, defaulting to `false`. When it is set, a missing receipt
  is rejected without the history fallback, mirroring the chart guard. Existing callers
  are unchanged.
- `cli/src/lib/private-activation-continuity.ts`: the new `awaitPrivateCoreContinuity`
  waits, with a time limit (default 900 seconds, polling every 2 seconds), until every
  changed, non-root Deployment consumer of the qualified Core root has a valid controller
  receipt.
  - It is inert when the root namespace is not `Qualified` or has no version 2 retirement
    proof.
  - It skips replaced consumers, which the chart still rejects as before.
  - On timeout it names the consumer and throws.
- `cli/src/commands/dev/kind-beta-providers.ts`: the provider setup calls the wait only
  before a CA-changing Core upgrade. A timeout leaves Core unchanged.

## T1: New attack surface? (NO)

No listener, endpoint, credential, permission or runtime capability is added. The wait
issues only read-only `kubectl get` calls with the installer's existing kubeconfig.

## T2: Security-control change? (NEUTRAL)

No check is removed or relaxed. The Helm continuity guard and every receipt field it
validates are unchanged. The new receipt-only mode is stricter than the existing history
proof and is used only to decide when to attempt the upgrade. The chart remains the
authority.

## T3: Availability or fail-open risk? (REDUCED)

The change removes a timing-dependent first-install failure. If the receipt never
appears, the installer stops with a named consumer instead of upgrading. Nothing is skipped,
retried against the guard, or rolled back.

## Verification at the source

- `cd cli && npx vitest run src/lib/private-activation-reconciliation.test.ts src/commands/dev/kind-beta-providers.test.ts src/lib/private-activation-continuity.test.ts`:
  **passed**, 110 tests.
- `cd cli && npx vitest run src/lib/private-activation src/commands/dev/kind-beta src/commands/credential-grants`:
  **passed**, 832 tests.
- `cd cli && npm run typecheck`: **passed**. `npx oxlint` on the touched files:
  **passed**, 0 warnings and 0 errors.
- With the fix removed, the three new or extended tests fail.
- A read-only probe of `awaitPrivateCoreContinuity` against the retained `kars-28a4b648`
  cluster resolved after five `kubectl get` calls, now that the receipt exists.

Required hosted CI on this PR is not waived. The failed Podman attempt is retained and not
counted as success. A fresh installed Podman Kind acceptance run follows the merge. Beta
acceptance remains 0/2.

## Verdict and authorization

Accept this exact source under the maintainer-authorized second-human exception. It waives
only the second signature, not CI or other technical gates.

The sole maintainer wrote: "I am the only maintainers - please feel free to sign it off"
and "I am telling you I am theonly one so I authorise you to bypass that". Pal Lakatos-Toth
is the sole human approver; Copilot implemented the repair. No second signer or independent
review is claimed. Missing or altered source, base, ancestry, PR context or this
authorization fails the existing gate. Further implementation changes invalidate this
approval.

Beta-approval-exception: Azure/kars#652; source=790d6e8f9b0bd8d6d76659432725ba6ec01469ce; base=033f9e24a4e6d126a3e44f5b79abeeb104abea87

Signed-off-by: Pal Lakatos-Toth <lakatos.toth.pal@gmail.com>
