// Copyright (c) Microsoft Corporation.
// Licensed under the MIT License.

use crate::providers::signing::sha256_hex;
use k8s_openapi::api::core::v1::Secret;
use kube::{
    Client,
    api::{Api, DeleteParams},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(super) const PROVIDERS_SECRET: &str = "kars-inference-providers";

pub(super) fn requires_azure_endpoint(
    policy: &crate::inference_policy::InferencePolicySpec,
) -> bool {
    if let Some(provider) = policy.provider {
        return provider == crate::inference_policy::InferenceProvider::AzureOpenAI;
    }
    // Named routes resolve their endpoint and credentials in the router's
    // governed provider store, not through the controller's Azure settings.
    policy.model_preference.as_ref().is_none_or(|preference| {
        let provider = preference.primary.provider.trim();
        provider.is_empty()
            || provider.eq_ignore_ascii_case("azure-openai")
            || provider.eq_ignore_ascii_case("foundry")
    })
}

pub(super) fn model_deployment(
    policy: &crate::inference_policy::InferencePolicySpec,
    cluster_default: Option<&str>,
) -> Result<String, &'static str> {
    let deployment = match &policy.model_preference {
        Some(preference) => preference.primary.deployment.as_str(),
        None if policy.bundle_ref.is_none() => cluster_default.unwrap_or_default(),
        None => return Err("requires the verified bundle model before sandbox initialization"),
    };
    if deployment.trim().is_empty() {
        return Err("requires modelPreference.primary.deployment or a configured cluster default");
    }
    Ok(deployment.to_owned())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LocalTarget {
    namespace: String,
    match_labels: BTreeMap<String, String>,
    ports: Vec<u16>,
}

fn valid_namespace(namespace: &str) -> bool {
    !namespace.is_empty()
        && namespace.len() <= 63
        && namespace
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        && namespace
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && namespace
            .as_bytes()
            .last()
            .is_some_and(u8::is_ascii_alphanumeric)
}

pub(super) fn local_egress_rules(targets: &str, namespaces: &str) -> Result<Vec<Value>, String> {
    let targets: Vec<LocalTarget> = if targets.trim().is_empty() {
        Vec::new()
    } else {
        serde_json::from_str(targets)
            .map_err(|e| format!("LOCAL_INFERENCE_TARGETS_JSON is invalid: {e}"))?
    };
    if !targets.is_empty() {
        return targets.into_iter().map(|target| {
            if !valid_namespace(&target.namespace) || target.match_labels.is_empty()
                || target.match_labels.keys().any(|key| key.trim().is_empty())
                || target.ports.is_empty() || target.ports.contains(&0)
            {
                return Err("local inference targets require a namespace, pod labels and TCP ports in 1..65535".into());
            }
            Ok(json!({
                "to": [{
                    "namespaceSelector": {"matchLabels": {"kubernetes.io/metadata.name": target.namespace}},
                    "podSelector": {"matchLabels": target.match_labels}
                }],
                "ports": target.ports.iter().map(|port| json!({"protocol": "TCP", "port": port})).collect::<Vec<_>>()
            }))
        }).collect();
    }
    namespaces.split(',').map(str::trim).filter(|ns| !ns.is_empty()).map(|namespace| {
        if !valid_namespace(namespace) {
            return Err(format!("invalid local inference namespace: {namespace}"));
        }
        Ok(json!({
            "to": [{"namespaceSelector": {"matchLabels": {"kubernetes.io/metadata.name": namespace}}}],
            "ports": [{"protocol": "TCP"}]
        }))
    }).collect()
}

pub(super) fn configured_local_egress_rules() -> Result<Vec<Value>, String> {
    local_egress_rules(
        &std::env::var("LOCAL_INFERENCE_TARGETS_JSON").unwrap_or_default(),
        &std::env::var("LOCAL_INFERENCE_NAMESPACES").unwrap_or_default(),
    )
}

pub(super) fn provider_env_from() -> Value {
    json!([{"secretRef": {"name": PROVIDERS_SECRET, "optional": true}}])
}

fn provider_revision(secret: &Secret) -> String {
    let input = serde_json::to_vec(&(&secret.metadata.uid, &secret.data))
        .expect("Secret identity and data serialize");
    sha256_hex(&input)
}

/// Restart routers for changed credentials or source identity, not selection metadata.
pub(super) async fn mirror_providers(
    client: &Client,
    source_ns: &str,
    target_ns: &str,
    sandbox: &str,
) -> Result<Option<String>, kube::Error> {
    let source: Api<Secret> = Api::namespaced(client.clone(), source_ns);
    let Some(secret) = source.get_opt(PROVIDERS_SECRET).await? else {
        let target: Api<Secret> = Api::namespaced(client.clone(), target_ns);
        if let Some(existing) = target.get_opt(PROVIDERS_SECRET).await?
            && existing
                .metadata
                .annotations
                .as_ref()
                .is_some_and(|annotations| {
                    annotations
                        .get(super::governance_mounts::MIRROR_SOURCE_KIND_ANNOTATION)
                        .map(String::as_str)
                        == Some("InferenceProviders")
                        && annotations
                            .get(super::governance_mounts::MIRROR_SOURCE_NS_ANNOTATION)
                            .map(String::as_str)
                            == Some(source_ns)
                })
        {
            match target
                .delete(PROVIDERS_SECRET, &DeleteParams::default())
                .await
            {
                Ok(_) => {}
                Err(kube::Error::Api(error)) if error.code == 404 => {}
                Err(error) => return Err(error),
            }
        }
        return Ok(None);
    };
    super::governance_mounts::mirror_secret(
        client,
        PROVIDERS_SECRET,
        source_ns,
        target_ns,
        sandbox,
        "InferenceProviders",
    )
    .await?;
    Ok(Some(provider_revision(&secret)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_inference_routes_do_not_require_an_unrelated_azure_endpoint() {
        for provider in [
            "github-copilot",
            "openai",
            "anthropic",
            "openai-compatible",
            "ollama",
            "custom-gateway",
        ] {
            let policy: crate::inference_policy::InferencePolicySpec =
                serde_json::from_value(json!({
                    "appliesTo": {},
                    "modelPreference": {
                        "primary": {"provider": provider, "deployment": "selected-model"},
                        "fallback": []
                    }
                }))
                .unwrap();
            assert!(!requires_azure_endpoint(&policy), "{provider}");
        }
    }

    #[test]
    fn azure_endpoint_requirement_preserves_default_and_explicit_provider_precedence() {
        use crate::inference_policy::InferenceProvider;
        let mut policy = crate::inference_policy::InferencePolicySpec::default();
        assert!(requires_azure_endpoint(&policy));
        for provider in [
            "",
            " ",
            "azure-openai",
            "foundry",
            " AZURE-OPENAI ",
            "Foundry",
        ] {
            policy.model_preference = Some(crate::inference_policy::ModelPreference {
                primary: crate::inference_policy::ModelRef {
                    provider: provider.into(),
                    deployment: "selected-model".into(),
                },
                fallback: vec![],
            });
            assert!(requires_azure_endpoint(&policy), "{provider}");
        }
        policy.provider = Some(InferenceProvider::Anthropic);
        assert!(!requires_azure_endpoint(&policy));
        policy.model_preference.as_mut().unwrap().primary.provider = "github-copilot".into();
        policy.provider = Some(InferenceProvider::AzureOpenAI);
        assert!(requires_azure_endpoint(&policy));
    }

    #[test]
    fn provider_revision_preserves_running_routes_when_only_default_metadata_changes() {
        let mut secret: Secret = serde_json::from_value(json!({
            "metadata": {"uid": "registry", "resourceVersion": "1"},
            "data": {"KARS_PROVIDER_GITHUB_COPILOT_TOKEN": "cHJlc2VydmVk"}
        }))
        .unwrap();
        let before = provider_revision(&secret);
        secret.metadata.resource_version = Some("2".into());
        secret.metadata.annotations = Some(BTreeMap::from([(
            "kars.azure.com/default-model".into(),
            "selected-model".into(),
        )]));
        assert_eq!(provider_revision(&secret), before);
        let original = secret.clone();
        secret
            .data
            .as_mut()
            .unwrap()
            .get_mut("KARS_PROVIDER_GITHUB_COPILOT_TOKEN")
            .unwrap()
            .0
            .push(1);
        assert_ne!(provider_revision(&secret), before);
        secret = original;
        secret.metadata.uid = Some("replacement".into());
        assert_ne!(provider_revision(&secret), before);
    }

    #[test]
    fn policy_model_inherits_configured_default_only_when_preference_is_absent() {
        let mut policy = crate::inference_policy::InferencePolicySpec::default();
        assert_eq!(
            model_deployment(&policy, Some("configured-model")).unwrap(),
            "configured-model"
        );
        assert!(model_deployment(&policy, None).is_err());
        assert!(model_deployment(&policy, Some(" ")).is_err());
        policy.bundle_ref = Some(crate::crd::OciArtifactRef {
            registry: "registry.example".into(),
            repository: "policy".into(),
            digest: format!("sha256:{}", "a".repeat(64)),
            artifact_type: "application/vnd.kars.inference-policy.v1+json".into(),
        });
        assert!(model_deployment(&policy, Some("configured-model")).is_err());
        policy.bundle_ref = None;
        policy.model_preference = Some(crate::inference_policy::ModelPreference {
            primary: crate::inference_policy::ModelRef {
                provider: "named-provider".into(),
                deployment: "explicit-model".into(),
            },
            fallback: vec![],
        });
        assert_eq!(
            model_deployment(&policy, Some("configured-model")).unwrap(),
            "explicit-model"
        );
        policy
            .model_preference
            .as_mut()
            .unwrap()
            .primary
            .deployment
            .clear();
        assert!(model_deployment(&policy, Some("configured-model")).is_err());
    }

    #[test]
    fn local_inference_is_opt_in_and_precise_targets_replace_namespace_allowance() {
        assert!(local_egress_rules("", "").unwrap().is_empty());
        let rules = local_egress_rules(
            r#"[{"namespace":"models","matchLabels":{"app":"model"},"ports":[5000]}]"#,
            "kars-local-inference",
        )
        .unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(
            rules[0]["to"][0]["namespaceSelector"]["matchLabels"]["kubernetes.io/metadata.name"],
            "models"
        );
        assert_eq!(
            rules[0]["to"][0]["podSelector"]["matchLabels"]["app"],
            "model"
        );
        assert_eq!(rules[0]["ports"][0]["port"], 5000);
    }

    #[test]
    fn malformed_targets_do_not_fall_back_to_broad_allowances() {
        for target in [
            "invalid",
            "{}",
            r#"[{"namespace":"models","ports":[80]}]"#,
            r#"[{"namespace":"models","matchLabels":{},"ports":[80]}]"#,
            r#"[{"namespace":"models","matchLabels":{"app":"x"},"ports":[0]}]"#,
            r#"[{"namespace":"models","matchLabels":{"app":"x"},"ports":[65536]}]"#,
        ] {
            assert!(local_egress_rules(target, "models").is_err(), "{target}");
        }
        assert!(local_egress_rules("[]", "models").is_ok());
        assert!(local_egress_rules("", "INVALID").is_err());
    }

    #[test]
    fn provider_credentials_are_optional_router_inputs() {
        assert_eq!(
            provider_env_from(),
            json!([{"secretRef":{"name":"kars-inference-providers","optional":true}}])
        );
    }
}
