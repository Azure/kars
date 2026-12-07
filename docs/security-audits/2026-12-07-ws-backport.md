<!-- Copyright (c) Microsoft Corporation.
Licensed under the MIT License. -->

# Security audit: ws 8.23.0 backport

Date: 2026-12-07

Scope and gated paths: `mesh-plugin/package-lock.json` and `runtimes/openclaw/package-lock.json`.

Reviewed source: `0535ba7bb13281d13c7a1edb0d685f0300d56b71` against `kars-bridge` base `754110953bf9cccbb7545a71782c38a59087ea2f` in [Azure/kars#649](https://github.com/Azure/kars/pull/649).

## Summary

This backports the two lockfile edits from [Azure/kars#641](https://github.com/Azure/kars/pull/641).
Each changes only the `ws` version, registry tarball URL and SHA-512 integrity.
The [advisory for unbounded automatic pong responses](https://github.com/advisories/GHSA-37g9-w4hg-h9qr)
lists 8.23.0 as the first patched 8.x release; both lockfiles previously resolved 8.21.0.

## T1: New capability / attack surface? (NO)

Both packages already use `ws`. No dependency, endpoint, listener, package script or permission is added.

## T2: Security-control change? (NEUTRAL)

The dependency update addresses the advisory. Registry origin, integrity verification,
application authentication and AgentMesh transport policy are unchanged. The review
exception below changes only the second-signature requirement for this exact backport.

## T3: Availability / fail-open risk? (REDUCED)

The patched version addresses the reported memory-exhaustion risk. There is no fallback to the old version.
The checks below cover normal transport behavior, not a load test or installed-cluster acceptance.

## Verification

- Both lockfiles resolve `ws` 8.23.0. For each one, the cached archive matched the locked SHA-512,
  and the package loaded from that directory passed a loopback text echo and ping/pong check.
- Full local offline installation stopped at `ENOTCACHED` for `js-yaml@5.4.2`; the local smoke
  checks did not substitute for either full package suite.
- At the reviewed source, the hosted [Mesh](https://github.com/Azure/kars/actions/runs/47793264767/job/146540568364)
  and [OpenClaw](https://github.com/Azure/kars/actions/runs/47793264767/job/146540568064)
  build, test and dependency-audit jobs both passed.

## Verdict

Accept the two-lockfile backport at the reviewed source. On 2026-12-07, maintainer
`@pallakatos` authorized Copilot to record the maintainer's sign-off for this audit.
The maintainer subsequently authorized waiving the second signature for this backport
as the sole maintainer. Copilot recorded that decision; it did not provide an independent
human review. The exception does not cover later source changes or the separate
concierge PR, and grants no exception to technical checks or GitHub branch protection.

Beta-approval-exception: Azure/kars#649; source=0535ba7bb13281d13c7a1edb0d685f0300d56b71; base=754110953bf9cccbb7545a71782c38a59087ea2f

Signed-off-by: Pal Lakatos-Toth <lakatos.toth.pal@gmail.com>
