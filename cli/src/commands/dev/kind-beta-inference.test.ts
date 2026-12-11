// Copyright (c) Microsoft Corporation.
// Licensed under the MIT License.

import { describe, expect, it, vi } from "vitest";
import type { KarsConfig } from "../../config.js";
import { prepareKindBetaInference, resolveKindBetaCopilot, type KindBetaProviderConnection } from "./kind-beta-inference.js";

const selected: KarsConfig = { provider: "foundry", endpoint: "https://models.example.test", model: "chosen-model", apiKey: "private-test-key" };
function dependencies(saved: KarsConfig | null = null, interactive = true) {
  return { load: vi.fn(() => saved), prompt: vi.fn(async () => selected), interactive };
}

describe("Kind Day-0 Core inference", () => {
  it("uses the existing prompt for missing inference and creates only a Core Secret reference/default pair", async () => {
    const deps = dependencies(), resources: any[] = [];
    const overlay = await prepareKindBetaInference({}, resources, deps);
    expect(deps.prompt).toHaveBeenCalledExactlyOnceWith({ provider: "foundry", heading: "Kind beta Core inference setup", foundry: { endpoint: undefined, model: undefined } });
    expect(overlay).toEqual({ controller: { inferenceDefaults: { provider: "azure-openai", model: "chosen-model" } },
      inferenceRouter: { azure: { openai: { endpoint: selected.endpoint, credentials: { existingSecret: "kars-kind-inference", key: "api-key" } } } } });
    expect(JSON.stringify(overlay)).not.toContain(selected.apiKey);
    expect(resources).toEqual([{ apiVersion: "v1", kind: "Secret", metadata: { name: "kars-kind-inference", namespace: "kars-system" }, type: "Opaque", stringData: { "api-key": selected.apiKey } }]);
    expect(overlay).not.toHaveProperty("sre");
    expect(overlay).not.toHaveProperty("bff");
    expect(overlay).not.toHaveProperty("web");
  });

  it("reuses compatible saved configuration without prompting, including noninteractive installs", async () => {
    const deps = dependencies(selected, false), resources: any[] = [];
    const overlay = await prepareKindBetaInference({}, resources, deps);
    expect(deps.prompt).not.toHaveBeenCalled();
    expect(overlay.controller.inferenceDefaults.model).toBe(selected.model);
  });

  it("preserves explicit defaults, project settings, SRE overrides, environment and supplied input identities", async () => {
    const core = { controller: { inferenceDefaults: { provider: "foundry", model: "reviewed-model" }, extraEnv: [{ name: "CUSTOM", value: "keep" }] },
      foundry: { endpoint: selected.endpoint, projectEndpoint: "" }, sre: { provider: "foundry", model: "sre-override" },
      inferenceRouter: { azure: { openai: { credentials: { key: "custom-key" } } } } };
    const before = structuredClone(core), resources: any[] = [{ kind: "Secret", metadata: { name: "bridge-principal" }, stringData: { signing: "retained-identity" } }];
    const overlay = await prepareKindBetaInference(core, resources, dependencies({ ...selected, foundryProjectEndpoint: "https://other.example.test/project" }));
    expect(core).toEqual(before);
    expect(overlay.controller.inferenceDefaults).toEqual(core.controller.inferenceDefaults);
    expect(overlay.foundry).toEqual({ endpoint: selected.endpoint });
    expect(overlay).not.toHaveProperty("sre");
    expect(resources[0].stringData.signing).toBe("retained-identity");
    expect(resources[1].stringData).toEqual({ "custom-key": selected.apiKey });
  });

  it("preserves prepared authentication without loading laptop credentials or prompting", async () => {
    const core = { controller: { inferenceDefaults: { provider: "foundry", model: "reviewed-model" } },
      foundry: { endpoint: selected.endpoint }, sre: { model: "independent-sre-model" },
      inferenceRouter: { azure: { openai: { credentials: { existingSecret: "operator-provider", key: "token" } } } } };
    const resources = [{ kind: "Secret", metadata: { name: "operator-provider" }, data: { token: "cHJlcGFyZWQ=" } }];
    const before = structuredClone({ core, resources }), deps = dependencies();
    expect(await prepareKindBetaInference(core, resources, deps)).toEqual({ controller: core.controller });
    expect({ core, resources }).toEqual(before);
    expect(deps.load).not.toHaveBeenCalled();
    expect(deps.prompt).not.toHaveBeenCalled();
  });

  it("retains older prepared SRE route selections as Core defaults when no explicit pair exists", async () => {
    const core = { sre: { provider: "foundry", model: "already-selected" }, foundry: { endpoint: selected.endpoint },
      inferenceRouter: { azure: { openai: { credentials: { existingSecret: "prepared" } } } } };
    const resources = [{ kind: "Secret", metadata: { name: "prepared" }, stringData: { "api-key": "existing" } }];
    expect((await prepareKindBetaInference(core, resources, dependencies())).controller.inferenceDefaults)
      .toEqual({ provider: "foundry", model: "already-selected" });
  });

  it("pins reviewed endpoint/model in the shared prompt rather than borrowing another endpoint's key", async () => {
    const deps = dependencies({ ...selected, endpoint: "https://different.example.test" });
    const core = { controller: { inferenceDefaults: { model: "reviewed" } }, inferenceRouter: { azure: { openai: { endpoint: selected.endpoint } } } };
    await prepareKindBetaInference(core, [], deps);
    expect(deps.prompt).toHaveBeenCalledWith(expect.objectContaining({ foundry: { endpoint: selected.endpoint, model: "reviewed" } }));
  });

  it.each([null, { ...selected, provider: "github-copilot" as const }])("fails clearly without interactive or supported saved credentials", async saved => {
    const deps = dependencies(saved, false);
    await expect(prepareKindBetaInference({}, [], deps)).rejects.toThrow(/Run interactively/);
    expect(deps.prompt).not.toHaveBeenCalled();
  });

  it.each(["github-models", "github-copilot", "local"])("does not invent bootstrap support for %s", async provider => {
    const deps = dependencies();
    await expect(prepareKindBetaInference({ controller: { inferenceDefaults: { provider } } }, [], deps)).rejects.toThrow(/separate qualification/);
    expect(deps.prompt).not.toHaveBeenCalled();
  });

  it("fails on incomplete prepared auth instead of replacing it with saved credentials", async () => {
    const core = { inferenceRouter: { azure: { openai: { credentials: { existingSecret: "prepared" } } } } };
    const deps = dependencies(selected);
    await expect(prepareKindBetaInference(core, [], deps)).rejects.toThrow(/must contain/);
    const resources = [{ kind: "Secret", metadata: { name: "prepared" }, stringData: { "api-key": "existing" } }];
    await expect(prepareKindBetaInference(core, resources, deps)).rejects.toThrow(/matching Core endpoint/);
    expect(deps.load).not.toHaveBeenCalled();
  });

  it("rejects inline keys and resource collisions without replacing identities", async () => {
    const deps = dependencies(selected);
    await expect(prepareKindBetaInference({ inferenceRouter: { azure: { openai: { credentials: { apiKey: "inline" } } } } }, [], deps)).rejects.toThrow(/inline key/);
    const resources = [{ kind: "Secret", metadata: { name: "kars-kind-inference" }, stringData: { "api-key": "keep" } }];
    await expect(prepareKindBetaInference({}, resources, deps)).rejects.toThrow(/reference it explicitly/);
    expect(resources[0].stringData["api-key"]).toBe("keep");
    expect(deps.prompt).not.toHaveBeenCalled();
  });

  it.each(["http://models.example.test", "https://models.example.test:8443", "https://user:password@models.example.test"])("rejects unsafe endpoint %s before credentials are created", async endpoint => {
    const resources: any[] = [];
    await expect(prepareKindBetaInference({}, resources, dependencies({ ...selected, endpoint }))).rejects.toThrow(/HTTPS/);
    expect(resources).toEqual([]);
  });
});

const connections: KindBetaProviderConnection[] = [
  { kind: "openai", endpoint: "https://api.openai.com/v1", model: "gpt-5", apiKey: "openai-fixture" },
  { kind: "anthropic", endpoint: "https://api.anthropic.com/v1", model: "claude-sonnet-4-5", apiKey: "anthropic-fixture" },
  { kind: "github-copilot", endpoint: "https://api.githubcopilot.com", model: "gpt-5", apiKey: "copilot-fixture" },
  { kind: "openai-compatible", endpoint: "https://models.example.com/v1", model: "org/model:latest", apiKey: "server-fixture" },
];
const namedDeps = () => ({ ...dependencies(null, false), resolveAddresses: vi.fn(async () => ["8.8.8.8"]) });
describe("explicit Kind provider connections", () => {
  it.each(connections)("binds $kind to the governed source store without fake Azure values", async connection => {
    const resources: any[] = [], deps = namedDeps();
    const result = await prepareKindBetaInference({}, resources, deps, false, connection);
    expect(result).toEqual({ controller: { inferenceDefaults: { provider: connection.kind, model: connection.model } }, kindBeta: { providerEndpoint: connection.endpoint } });
    expect(resources).toHaveLength(1);
    expect(resources[0]).toMatchObject({ apiVersion: "v1", kind: "Secret", type: "Opaque", metadata: { name: "kars-inference-providers", namespace: "kars-system" } });
    const prefix = `KARS_PROVIDER_${connection.kind.toUpperCase().replaceAll("-", "_")}_`;
    expect(resources[0].stringData).toEqual(connection.kind === "github-copilot"
      ? { [`${prefix}ENDPOINT`]: connection.endpoint, [`${prefix}TOKEN`]: connection.apiKey, COPILOT_GITHUB_TOKEN: connection.apiKey }
      : { [`${prefix}ENDPOINT`]: connection.endpoint, [`${prefix}API_KEY`]: connection.apiKey });
    expect(JSON.stringify(result)).not.toContain(connection.apiKey);
    expect(deps.load).not.toHaveBeenCalled(); expect(deps.prompt).not.toHaveBeenCalled();
  });
  it("retains an exactly matching prepared store and its unrelated provider entries", async () => {
    const resources: any[] = [], connection = connections[0];
    await prepareKindBetaInference({}, resources, namedDeps(), false, connection);
    resources[0].stringData.KARS_PROVIDER_OTHER_ENDPOINT = "https://other.example.com/v1";
    const before = structuredClone(resources);
    await prepareKindBetaInference({}, resources, namedDeps(), false, connection);
    expect(resources).toEqual(before);
  });
  it.each([
    { controller: { inferenceDefaults: { provider: "azure-openai" } } },
    { controller: { inferenceDefaults: { model: "different" } } },
    { sre: { provider: "foundry" } },
    { foundry: { endpoint: "https://existing.services.ai.azure.com" } },
    { controller: { extraEnv: [{ name: "KARS_PROVIDER_OPENAI_API_KEY", value: "different" }] } },
  ])("preserves incompatible reviewed Core settings", async core => {
    const resources: any[] = [], before = structuredClone(core);
    await expect(prepareKindBetaInference(core, resources, namedDeps(), false, connections[0])).rejects.toThrow();
    expect(core).toEqual(before); expect(resources).toEqual([]);
  });
  it.each(["uid", "resourceVersion", "ownerReferences"])("refuses to adopt a store carrying %s", async field => {
    const resources: any[] = [];
    await prepareKindBetaInference({}, resources, namedDeps(), false, connections[0]);
    resources[0].metadata[field] = "existing";
    const before = structuredClone(resources);
    await expect(prepareKindBetaInference({}, resources, namedDeps(), false, connections[0])).rejects.toThrow("source identity");
    expect(resources).toEqual(before);
  });
  it("refuses mismatched credentials and duplicate source stores", async () => {
    const resources: any[] = [];
    await prepareKindBetaInference({}, resources, namedDeps(), false, connections[0]);
    const before = structuredClone(resources);
    await expect(prepareKindBetaInference({}, resources, namedDeps(), false, { ...connections[0], apiKey: "different" })).rejects.toThrow("exactly");
    expect(resources).toEqual(before);
    await expect(prepareKindBetaInference({}, [...resources, ...resources], namedDeps(), false, connections[0])).rejects.toThrow("Duplicate");
  });
  it.each(["127.0.0.1", "10.0.0.1", "169.254.169.254", "::1", "fd00::1", "::ffff:127.0.0.1"])("rejects private DNS answer %s before creating a credential", async address => {
    const resources: any[] = [];
    await expect(prepareKindBetaInference({}, resources, { ...namedDeps(), resolveAddresses: async () => [address] }, false, connections[3])).rejects.toThrow("public remote");
    expect(resources).toEqual([]);
  });
  it("requires a credential and fixed endpoint for hosted connections", async () => {
    await expect(prepareKindBetaInference({}, [], namedDeps(), false, { ...connections[0], apiKey: undefined })).rejects.toThrow("credential");
    await expect(prepareKindBetaInference({}, [], namedDeps(), false, { ...connections[0], endpoint: "https://other.example.com/v1" })).rejects.toThrow("official");
  });
});

describe("external-OIDC Copilot bootstrap", () => {
  const core = (): Record<string, any> => ({ controller: { inferenceDefaults: { provider: "github-copilot", model: "claude-sonnet-5.5" } },
    kindBeta: { cni: "cilium" } });

  it("leaves non-Copilot provider configuration untouched", async () => {
    const config = { controller: { inferenceDefaults: { provider: "foundry", model: "deployment" } } };
    const login = vi.fn(), discover = vi.fn(), verify = vi.fn();
    await expect(resolveKindBetaCopilot(config, [], { interactive: false, login, discover, verify })).resolves.toBeUndefined();
    expect(login).not.toHaveBeenCalled();
    expect(discover).not.toHaveBeenCalled();
    expect(verify).not.toHaveBeenCalled();
  });

  it("uses device sign-in, checks the reviewed model with a real response, then creates the enrolled provider input", async () => {
    const config = core(), resources: any[] = [];
    const login = vi.fn(async (prompt: (info: { userCode: string; verificationUri: string; expiresInSec: number }) => void | Promise<void>) => {
      await prompt({ userCode: "ABCD-EFGH", verificationUri: "https://github.com/login/device", expiresInSec: 600 });
      return "copilot-oauth-fixture";
    });
    const discover = vi.fn(async () => [{ id: "claude-sonnet-5.5" }]);
    const verify = vi.fn(async () => {});
    const connection = await resolveKindBetaCopilot(config, resources, { interactive: true, login, discover, verify });
    expect(connection).toEqual({ kind: "github-copilot", endpoint: "https://api.githubcopilot.com", model: "claude-sonnet-5.5", apiKey: "copilot-oauth-fixture" });
    expect(login).toHaveBeenCalledTimes(1);
    expect(discover).toHaveBeenCalledExactlyOnceWith("copilot-oauth-fixture");
    expect(verify).toHaveBeenCalledExactlyOnceWith(connection);

    const inference = await prepareKindBetaInference(config, resources, namedDeps(), false, connection);
    expect(inference).toEqual({
      controller: { inferenceDefaults: { provider: "github-copilot", model: "claude-sonnet-5.5" } },
      kindBeta: { providerEndpoint: "https://api.githubcopilot.com" },
    });
    expect(resources[0].stringData).toEqual({
      KARS_PROVIDER_GITHUB_COPILOT_ENDPOINT: "https://api.githubcopilot.com",
      KARS_PROVIDER_GITHUB_COPILOT_TOKEN: "copilot-oauth-fixture",
      COPILOT_GITHUB_TOKEN: "copilot-oauth-fixture",
    });
    expect(JSON.stringify(inference)).not.toContain("copilot-oauth-fixture");
  });

  it("reuses and verifies an explicitly reviewed Copilot secret without prompting for another login", async () => {
    const resource = { apiVersion: "v1", kind: "Secret", type: "Opaque",
      metadata: { name: "kars-inference-providers", namespace: "kars-system" },
      data: {
        KARS_PROVIDER_GITHUB_COPILOT_ENDPOINT: Buffer.from("https://api.githubcopilot.com").toString("base64"),
        KARS_PROVIDER_GITHUB_COPILOT_TOKEN: Buffer.from("reviewed-copilot-token").toString("base64"),
        COPILOT_GITHUB_TOKEN: Buffer.from("reviewed-copilot-token").toString("base64"),
      } };
    const resources = [resource], login = vi.fn(), verify = vi.fn(async () => {});
    const connection = await resolveKindBetaCopilot(core(), resources, {
      interactive: false, login, discover: async () => [{ id: "claude-sonnet-5.5" }], verify,
    });
    expect(connection?.apiKey).toBe("reviewed-copilot-token");
    expect(login).not.toHaveBeenCalled();
    expect(verify).toHaveBeenCalledExactlyOnceWith(connection);
    await prepareKindBetaInference(core(), resources, namedDeps(), false, connection);
    expect(resources).toEqual([resource]);
  });

  it("stops before inference or cluster creation when interactive sign-in is unavailable", async () => {
    const login = vi.fn(), verify = vi.fn();
    await expect(resolveKindBetaCopilot(core(), [], {
      interactive: false, login, discover: async () => [], verify: async () => verify(),
    })).rejects.toThrow("requires an interactive device sign-in");
    expect(login).not.toHaveBeenCalled();
    expect(verify).not.toHaveBeenCalled();
  });

  it("does not test inference or create a credential when the reviewed model is unavailable", async () => {
    const resources: any[] = [], verify = vi.fn();
    await expect(resolveKindBetaCopilot(core(), resources, {
      interactive: true, login: async () => "copilot-oauth-fixture",
      discover: async () => [{ id: "different-enabled-model" }], verify: async () => verify(),
    })).rejects.toThrow("not enabled for this account");
    expect(verify).not.toHaveBeenCalled();
    expect(resources).toEqual([]);
  });

  it("rejects a non-official endpoint before device login or sending credentials", async () => {
    const config = core(), login = vi.fn(), discover = vi.fn(), verify = vi.fn();
    config.kindBeta.providerEndpoint = "https://copilot.example.test";
    await expect(resolveKindBetaCopilot(config, [], {
      interactive: true, login, discover, verify,
    })).rejects.toThrow("official api.githubcopilot.com endpoint");
    expect(login).not.toHaveBeenCalled();
    expect(discover).not.toHaveBeenCalled();
    expect(verify).not.toHaveBeenCalled();
  });

  it("rejects malformed or duplicate provider Secrets before contacting Copilot", async () => {
    const malformed = {
      apiVersion: "v1", kind: "Secret", type: "Opaque",
      metadata: { name: "kars-inference-providers", namespace: "kars-system" },
      data: {
        KARS_PROVIDER_GITHUB_COPILOT_ENDPOINT: Buffer.from("https://api.githubcopilot.com").toString("base64"),
        KARS_PROVIDER_GITHUB_COPILOT_TOKEN: "not-base64!",
      },
    };
    const discover = vi.fn(), verify = vi.fn();
    const dependencies = { interactive: false, login: vi.fn(), discover, verify };
    await expect(resolveKindBetaCopilot(core(), [malformed], dependencies)).rejects.toThrow("exactly one valid");
    await expect(resolveKindBetaCopilot(core(), [malformed, malformed], dependencies)).rejects.toThrow("Duplicate bootstrap provider Secret");
    expect(discover).not.toHaveBeenCalled();
    expect(verify).not.toHaveBeenCalled();

    const mismatchedEndpoint = { ...malformed, data: {
      KARS_PROVIDER_GITHUB_COPILOT_ENDPOINT: Buffer.from("https://copilot.example.test").toString("base64"),
      KARS_PROVIDER_GITHUB_COPILOT_TOKEN: Buffer.from("reviewed-copilot-token").toString("base64"),
      COPILOT_GITHUB_TOKEN: Buffer.from("reviewed-copilot-token").toString("base64"),
    } };
    await expect(resolveKindBetaCopilot(core(), [mismatchedEndpoint], dependencies)).rejects.toThrow("official api.githubcopilot.com endpoint");
    expect(discover).not.toHaveBeenCalled();

    const aliasMismatch = { ...malformed, data: {
      KARS_PROVIDER_GITHUB_COPILOT_ENDPOINT: Buffer.from("https://api.githubcopilot.com").toString("base64"),
      KARS_PROVIDER_GITHUB_COPILOT_TOKEN: Buffer.from("reviewed-copilot-token").toString("base64"),
      COPILOT_GITHUB_TOKEN: Buffer.from("different-copilot-token").toString("base64"),
    } };
    await expect(resolveKindBetaCopilot(core(), [aliasMismatch], dependencies)).rejects.toThrow("credential aliases must match");
    expect(discover).not.toHaveBeenCalled();
  });

  it("does not expose OAuth material when the provider check fails", async () => {
    await expect(resolveKindBetaCopilot(core(), [], {
      interactive: true, login: async () => "private-oauth-fixture",
      discover: async () => [{ id: "claude-sonnet-5.5" }],
      verify: async () => { throw new Error("private-oauth-fixture"); },
    })).rejects.toThrow("GitHub Copilot inference check failed; no cluster was created");
  });
});
