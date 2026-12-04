// Copyright (c) Microsoft Corporation.
// Licensed under the MIT License.

"use strict";

const assert = require("node:assert/strict");
const { test } = require("node:test");
const { evaluate, parseAllowlist } = require("./npm-audit-gate.cjs");

const TODAY = "2026-12-01";
const TRACKING = "https://github.com/Azure/kars/issues/1";

function allowlist(overrides = {}) {
  return [
    {
      package: "tar",
      advisories: ["GHSA-aaaa-bbbb-cccc"],
      expires: "2027-03-03",
      tracking: TRACKING,
      reason: "build-only",
      ...overrides,
    },
  ];
}

function advisory(name, id, severity) {
  return { name, severity, url: `https://github.com/advisories/${id}`, title: `${name} issue` };
}

function report(vias, high = 0) {
  const vulnerabilities = {};
  for (const via of vias) {
    (vulnerabilities[via.name] ??= { name: via.name, via: [] }).via.push(via);
  }
  return {
    auditReportVersion: 2,
    vulnerabilities,
    metadata: { vulnerabilities: { high, critical: 0 } },
  };
}

test("passes allowlisted high and unlisted moderate advisories", () => {
  const result = evaluate(
    report([advisory("tar", "GHSA-aaaa-bbbb-cccc", "high"), advisory("glob", "GHSA-dddd-eeee-ffff", "moderate")], 1),
    allowlist(),
    TODAY,
  );
  assert.deepEqual(result.failures, []);
  assert.deepEqual(result.warnings, []);
});

test("fails high or critical advisories not allowlisted for that package", () => {
  const result = evaluate(
    report(
      [
        advisory("tar", "GHSA-zzzz-zzzz-zzzz", "high"),
        advisory("minimatch", "GHSA-aaaa-bbbb-cccc", "high"),
        advisory("ws", "GHSA-gggg-hhhh-jjjj", "critical"),
      ],
      3,
    ),
    allowlist(),
    TODAY,
  );
  assert.equal(result.failures.length, 3);
  assert.equal(result.warnings.length, 1);
});

test("fails expired entries whether or not they still match", () => {
  const expired = allowlist({ expires: "2026-11-30" });
  const matched = evaluate(report([advisory("tar", "GHSA-aaaa-bbbb-cccc", "high")], 1), expired, TODAY);
  assert.match(matched.failures.join("\n"), /expired on 2026-11-30/);
  const unmatched = evaluate(report([]), expired, TODAY);
  assert.equal(unmatched.failures.length, 1);
  assert.deepEqual(evaluate(report([]), allowlist({ expires: TODAY }), TODAY).failures, []);
});

test("fails closed on npm audit errors and unexpected report shapes", () => {
  for (const bad of [
    { error: { code: "ENOLOCK" } },
    { auditReportVersion: 1, vulnerabilities: {} },
    { auditReportVersion: 2, vulnerabilities: { tar: { via: [{ name: "tar" }] } } },
    { auditReportVersion: 2, vulnerabilities: {}, metadata: { vulnerabilities: { high: 1 } } },
    [],
  ]) {
    assert.equal(evaluate(bad, allowlist(), TODAY).failures.length, 1, JSON.stringify(bad));
  }
});

test("rejects malformed allowlists", () => {
  const valid = allowlist()[0];
  for (const bad of [
    { ...valid, advisories: ["CVE-2026-0001"] },
    { ...valid, advisories: [] },
    { ...valid, expires: "2027-02-30" },
    { ...valid, tracking: "https://example.com/issues/1" },
    { ...valid, reason: " " },
    { ...valid, extra: true },
  ]) {
    assert.throws(() => parseAllowlist(JSON.stringify([bad])), undefined, JSON.stringify(bad));
  }
  assert.throws(() => parseAllowlist(JSON.stringify([valid, valid])), /duplicate/);
  assert.throws(() => parseAllowlist("{}"), /array/);
  assert.equal(parseAllowlist(JSON.stringify([valid])).length, 1);
});
