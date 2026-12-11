<!-- Copyright (c) Microsoft Corporation.
Licensed under the MIT License. -->

# Security Audit - External OIDC Copilot bootstrap (Azure/kars#656)

Date: 2026-12-11
Source: `848e51b0710489d6fdc05082f57f3a5d58869458`
Base: `f78e238fb3bec173ae5a9ec9e1ac72ce9e58c5e4`
PR: <https://github.com/Azure/kars/pull/656>
Gated paths: `cli/src/commands/dev/kind-beta.ts`, `cli/src/commands/dev/kind-beta-inference.ts`,
`bridge/web/src/lib/oidc.ts`.

## Scope

This source lets the explicit-file Kind beta route (`kars dev --beta-config <file>`) install
Core and Bridge with an external OIDC issuer and GitHub Copilot inference, without the
guided route's `/etc/hosts` entry or local CA trust. It follows Azure/kars#653.

Changes:

- `cli/src/commands/dev/kind-beta-inference.ts`: `resolveKindBetaCopilot` runs before any
  cluster or attempt directory is created, when Core selects `github-copilot`.
  - Only the official endpoint `https://api.githubcopilot.com` is accepted, and model IDs
    are validated.
  - Interactive installs use the existing Copilot device login. Unattended installs require
    a reviewed, new `kars-system` Opaque provider Secret with one token key (or the existing
    `COPILOT_GITHUB_TOKEN` alias holding the same value), with length and control-character
    limits.
  - The selected model must be listed by discovery and return a real reply. Provider errors
    are reported generically, so tokens and response bodies are never echoed.
  - Named-provider preparation now also rejects a `kindBeta.providerEndpoint` that differs
    from the resolved endpoint.
- `cli/src/commands/dev/kind-beta.ts`: `runKindBeta` calls the resolver and passes the
  verified connection to the existing named-provider preparation. The guided local-Dex route
  is unchanged.
- `bridge/web/src/lib/oidc.ts`: discovery accepts an issuer published with one trailing
  slash (Auth0 and similar providers) when the configured issuer is the same URL without it.
  JWT verification uses the issuer exactly as published by discovery. Any other issuer
  difference is still rejected.

## T1: New attack surface? (NO)

No listener, endpoint, permission or runtime capability is added. The installer contacts
only the official Copilot endpoint, the same as the existing setup flow, and only before
the cluster exists. The token is stored in the same `kars-system` provider Secret the
existing named-provider path already creates.

## T2: Security-control change? (NEUTRAL)

No check is removed. The issuer relaxation is limited to a single trailing slash on the
same URL, and the signature, audience, expiry and nonce checks are unchanged. The
explicit-file route still requires verified HTTPS discovery, prefixed OIDC RBAC, read-only
reader roles and digest-pinned release charts.

## T3: Availability or fail-open risk? (REDUCED)

A missing, disabled or non-replying Copilot model now stops the install before cluster
creation instead of producing a workspace that cannot run tasks. A trailing-slash issuer
previously made every external OIDC sign-in fail.

## Verification at the source

- `cd cli && npx vitest run src/commands/dev/kind-beta src/commands/setup/providers
  src/github-copilot`: **passed**, 415 tests.
- `cd cli && npm run typecheck`: **passed**. `npm run lint`: 0 errors.
- `cd bridge/web && node --experimental-strip-types --test tests/*.test.mjs`: **passed**,
  943 tests, including the Auth0 trailing-slash regression. ESLint and `tsc --noEmit`:
  **passed**.
- Live: the Copilot preflight passed against `https://api.githubcopilot.com` with
  `claude-sonnet-5.5`. Auth0 and Entra discovery passed `verifyKindBetaIssuer`.

Required hosted CI on this PR is not waived. An installed Podman Kind acceptance run with
external OIDC follows the merge and the next signed prerelease. Beta acceptance remains 0/2.

## Verdict and authorization

Accept this exact source under the maintainer-authorized second-human exception. It waives
only the second signature, not CI or other technical gates.

The sole maintainer wrote: "I am the only maintainers - please feel free to sign it off"
and "I am telling you I am theonly one so I authorise you to bypass that". Pal Lakatos-Toth
is the sole human approver; Copilot implemented the change. No second signer or independent
review is claimed. Missing or altered source, base, ancestry, PR context or this
authorization fails the existing gate. Further implementation changes invalidate this
approval.

Beta-approval-exception: Azure/kars#656; source=848e51b0710489d6fdc05082f57f3a5d58869458; base=f78e238fb3bec173ae5a9ec9e1ac72ce9e58c5e4

Signed-off-by: Pal Lakatos-Toth <lakatos.toth.pal@gmail.com>
