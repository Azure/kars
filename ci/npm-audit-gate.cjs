// Copyright (c) Microsoft Corporation.
// Licensed under the MIT License.

"use strict";

// Runs `npm audit --json` and fails on any high/critical advisory that is not
// covered by an unexpired allowlist entry naming the exact package and GHSA ID.
// Lower-severity advisories are reported but do not fail the gate.
//
// Usage: node ci/npm-audit-gate.cjs <allowlist.json> [extra npm audit args...]

const { spawnSync } = require("node:child_process");
const { readFileSync } = require("node:fs");

const FAILING_SEVERITIES = new Set(["high", "critical"]);
const SEVERITIES = new Set(["info", "low", "moderate", "high", "critical"]);
const GHSA_ID = /^GHSA(?:-[0-9a-z]{4}){3}$/;
const ADVISORY_URL = /^https:\/\/github\.com\/advisories\/(GHSA(?:-[0-9a-z]{4}){3})$/;
const ISO_DATE = /^\d{4}-\d{2}-\d{2}$/;
const TRACKING_URL = /^https:\/\/github\.com\/Azure\/kars\/issues\/\d+$/;
const ENTRY_KEYS = ["advisories", "expires", "package", "reason", "tracking"];

function isCalendarDate(value) {
  if (typeof value !== "string" || !ISO_DATE.test(value)) return false;
  const parsed = new Date(`${value}T00:00:00Z`);
  return !Number.isNaN(parsed.getTime()) && parsed.toISOString().slice(0, 10) === value;
}

function parseAllowlist(text) {
  const entries = JSON.parse(text);
  if (!Array.isArray(entries)) throw new Error("allowlist must be a JSON array");
  const seen = new Set();
  entries.forEach((entry, i) => {
    const where = `allowlist entry ${i}`;
    if (entry === null || typeof entry !== "object" || Array.isArray(entry)) {
      throw new Error(`${where} must be an object`);
    }
    const keys = Object.keys(entry).sort();
    if (keys.join() !== ENTRY_KEYS.join()) {
      throw new Error(`${where} must have exactly the keys: ${ENTRY_KEYS.join(", ")}`);
    }
    if (typeof entry.package !== "string" || entry.package.trim() === "") {
      throw new Error(`${where}: package must be a non-empty string`);
    }
    if (!Array.isArray(entry.advisories) || entry.advisories.length === 0) {
      throw new Error(`${where}: advisories must be a non-empty array`);
    }
    for (const id of entry.advisories) {
      if (typeof id !== "string" || !GHSA_ID.test(id)) {
        throw new Error(`${where}: invalid GHSA ID ${JSON.stringify(id)}`);
      }
      const key = `${entry.package} ${id}`;
      if (seen.has(key)) throw new Error(`${where}: duplicate advisory ${key}`);
      seen.add(key);
    }
    if (!isCalendarDate(entry.expires)) {
      throw new Error(`${where}: expires must be a valid YYYY-MM-DD date`);
    }
    if (typeof entry.tracking !== "string" || !TRACKING_URL.test(entry.tracking)) {
      throw new Error(`${where}: tracking must be an Azure/kars issue URL`);
    }
    if (typeof entry.reason !== "string" || entry.reason.trim() === "") {
      throw new Error(`${where}: reason must be a non-empty string`);
    }
  });
  return entries;
}

function collectAdvisories(report) {
  if (report === null || typeof report !== "object" || Array.isArray(report)) {
    throw new Error("npm audit output is not a JSON object");
  }
  if (report.error !== undefined) {
    throw new Error(`npm audit failed: ${JSON.stringify(report.error)}`);
  }
  if (report.auditReportVersion !== 2) {
    throw new Error(`unsupported auditReportVersion ${JSON.stringify(report.auditReportVersion)}`);
  }
  const vulnerabilities = report.vulnerabilities;
  if (vulnerabilities === null || typeof vulnerabilities !== "object") {
    throw new Error("npm audit output has no vulnerabilities object");
  }
  const advisories = new Map();
  for (const vulnerability of Object.values(vulnerabilities)) {
    if (!vulnerability || !Array.isArray(vulnerability.via)) {
      throw new Error("npm audit vulnerability entry has no via array");
    }
    for (const via of vulnerability.via) {
      if (typeof via === "string") continue;
      if (
        !via ||
        typeof via.name !== "string" ||
        typeof via.url !== "string" ||
        !SEVERITIES.has(via.severity)
      ) {
        throw new Error(`malformed advisory in npm audit output: ${JSON.stringify(via)}`);
      }
      const match = ADVISORY_URL.exec(via.url);
      const advisory = {
        package: via.name,
        severity: via.severity,
        id: match ? match[1] : via.url,
        ghsa: Boolean(match),
        title: typeof via.title === "string" ? via.title : "",
      };
      advisories.set(`${advisory.package} ${advisory.id}`, advisory);
    }
  }
  const counts = report.metadata && report.metadata.vulnerabilities;
  const failingPackages = counts ? (counts.high || 0) + (counts.critical || 0) : 0;
  const failingAdvisories = [...advisories.values()].filter((a) => FAILING_SEVERITIES.has(a.severity));
  if (failingPackages > 0 && failingAdvisories.length === 0) {
    throw new Error("npm audit reports high/critical packages but no matching advisories");
  }
  return [...advisories.values()].sort(
    (a, b) => a.package.localeCompare(b.package) || a.id.localeCompare(b.id),
  );
}

function evaluate(report, allowlist, today) {
  const failures = [];
  const warnings = [];
  const lines = [];
  for (const entry of allowlist) {
    if (today > entry.expires) {
      failures.push(`allowlist entry for ${entry.package} expired on ${entry.expires} (${entry.tracking})`);
    }
  }

  let advisories;
  try {
    advisories = collectAdvisories(report);
  } catch (error) {
    failures.push(error.message);
    return { failures, warnings, lines };
  }

  const used = new Set();
  for (const advisory of advisories) {
    const label = `${advisory.severity.padEnd(8)} ${advisory.package} ${advisory.id} ${advisory.title}`.trimEnd();
    if (!FAILING_SEVERITIES.has(advisory.severity)) {
      lines.push(`below threshold  ${label}`);
      continue;
    }
    const entry = advisory.ghsa
      ? allowlist.find((e) => e.package === advisory.package && e.advisories.includes(advisory.id))
      : undefined;
    if (!entry) {
      lines.push(`FAIL             ${label}`);
      failures.push(`${advisory.severity} advisory ${advisory.id} in ${advisory.package} is not allowlisted`);
      continue;
    }
    used.add(`${entry.package} ${advisory.id}`);
    if (today > entry.expires) {
      lines.push(`FAIL (expired)   ${label}`);
      continue;
    }
    lines.push(`allowed          ${label} (until ${entry.expires}, ${entry.tracking})`);
  }

  for (const entry of allowlist) {
    for (const id of entry.advisories) {
      if (!used.has(`${entry.package} ${id}`)) {
        warnings.push(`allowlisted advisory ${id} for ${entry.package} is no longer reported; remove it`);
      }
    }
  }
  return { failures, warnings, lines };
}

function main(argv) {
  const [allowlistPath, ...auditArgs] = argv;
  if (!allowlistPath) {
    console.error("usage: node ci/npm-audit-gate.cjs <allowlist.json> [extra npm audit args...]");
    return 2;
  }

  let allowlist;
  try {
    allowlist = parseAllowlist(readFileSync(allowlistPath, "utf8"));
  } catch (error) {
    console.error(`::error::${allowlistPath}: ${error.message}`);
    return 1;
  }

  const run = spawnSync("npm", ["audit", "--json", ...auditArgs], {
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
    stdio: ["ignore", "pipe", "inherit"],
  });
  if (run.error || run.signal) {
    console.error(`::error::npm audit did not complete: ${run.error ? run.error.message : run.signal}`);
    return 1;
  }

  let report;
  try {
    report = JSON.parse(run.stdout);
  } catch {
    console.error(`::error::npm audit did not return JSON (exit ${run.status})`);
    return 1;
  }

  const today = new Date().toISOString().slice(0, 10);
  const { failures, warnings, lines } = evaluate(report, allowlist, today);
  for (const line of lines) console.log(line);
  for (const warning of warnings) console.log(`::warning::${warning}`);
  for (const failure of failures) console.log(`::error::${failure}`);
  const allowed = lines.filter((line) => line.startsWith("allowed")).length;
  console.log(
    `npm audit gate: ${lines.length} advisories, ${allowed} allowlisted, ${failures.length} failures`,
  );
  return failures.length > 0 ? 1 : 0;
}

if (require.main === module) {
  process.exitCode = main(process.argv.slice(2));
}

module.exports = { evaluate, parseAllowlist };
