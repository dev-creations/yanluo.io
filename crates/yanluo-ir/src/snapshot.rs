use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

use crate::types::{ProjectSpec, TypeKind, UiExpectedEffect};

/// Normalized, refactoring-stable contract snapshot (without line numbers or file paths).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContractSnapshot {
    pub schema_version: u32,
    pub hash: String,
    pub types: BTreeMap<String, CanonicalType>,
    pub states: BTreeMap<String, CanonicalState>,
    pub functions: BTreeMap<String, CanonicalFunction>,
    pub ui_actions: BTreeMap<String, CanonicalUiAction>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub http_contracts: BTreeMap<String, CanonicalHttpContract>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stories: BTreeMap<String, CanonicalStory>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub logic_cases: BTreeMap<String, String>,
}

fn is_zero(v: &usize) -> bool {
    *v == 0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CanonicalStory {
    pub title: String,
    pub target_kind: String,
    pub target: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    pub env_overrides: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub props_json: Option<String>,
    pub step_count: usize,
    pub steps_json: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub cleanup_count: usize,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cleanup_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CanonicalHttpCase {
    pub expected_status: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_body: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_content_type: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expected_body_contains: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expected_json_fields: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CanonicalHttpContract {
    pub method: String,
    pub path: String,
    pub within_ms: Option<u64>,
    pub cases: BTreeMap<String, u16>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub case_assertions: BTreeMap<String, CanonicalHttpCase>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CanonicalType {
    pub kind: TypeKind,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CanonicalState {
    pub fields: BTreeMap<String, String>,
    pub invariants: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CanonicalFunction {
    pub is_async: bool,
    pub params: Vec<String>,
    pub return_type: Option<String>,
    pub throws: Vec<String>,
    pub within_ms: Option<u64>,
    pub outcomes: BTreeMap<String, Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assumes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CanonicalUiAction {
    pub component: String,
    pub trigger: String,
    pub target_function: Option<String>,
    pub branches: BTreeMap<String, Vec<UiExpectedEffect>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SnapshotDiff {
    pub identical: bool,
    pub previous_hash: String,
    pub current_hash: String,
    pub changes: Vec<SnapshotChange>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SnapshotChange {
    pub kind: String,
    pub target: String,
    pub detail: String,
}

impl ContractSnapshot {
    pub fn from_spec(spec: &ProjectSpec) -> Self {
        let mut types = BTreeMap::new();
        for (name, def) in &spec.types {
            types.insert(name.clone(), CanonicalType { kind: def.kind.clone() });
        }

        let mut states = BTreeMap::new();
        for st in &spec.states {
            let mut fields = BTreeMap::new();
            for f in &st.fields {
                fields.insert(f.name.clone(), f.ty.clone());
            }
            let mut invariants: Vec<String> = st
                .invariants
                .iter()
                .map(|inv| {
                    let prefix = match inv.kind {
                        crate::InvariantKind::Always => "always",
                        crate::InvariantKind::Eventually => "eventually",
                    };
                    format!("{prefix}: {}", inv.expression)
                })
                .collect();
            invariants.sort();
            states.insert(st.name.clone(), CanonicalState { fields, invariants });
        }

        let mut functions = BTreeMap::new();
        for func in &spec.functions {
            let params: Vec<String> = func
                .params
                .iter()
                .map(|p| match &p.constraint {
                    Some(c) => format!("{}:{} [{}]", p.name, p.ts_type, c),
                    None => format!("{}:{}", p.name, p.ts_type),
                })
                .collect();

            let mut throws: Vec<String> = func
                .throws
                .iter()
                .map(|t| match &t.error_type {
                    Some(et) => format!("{{{et}}} {}", t.condition),
                    None => t.condition.clone(),
                })
                .collect();
            throws.sort();

            let mut outcomes = BTreeMap::new();
            let mut within_ms = None;
            if let Some(ret) = &func.returns {
                within_ms = ret.within_ms;
                for o in &ret.outcomes {
                    let mut fields = o.fields.clone();
                    fields.sort();
                    outcomes.insert(o.name.clone(), fields);
                }
            }

            let mut assumes = func.assumes.clone();
            assumes.sort();

            functions.insert(
                func.name.clone(),
                CanonicalFunction {
                    is_async: func.is_async,
                    params,
                    return_type: func.return_type.clone(),
                    throws,
                    within_ms,
                    outcomes,
                    assumes,
                },
            );
        }

        let mut ui_actions = BTreeMap::new();
        for comp in &spec.ui_components {
            for act in &comp.actions {
                let key = format!("{}::{}", comp.name, act.trigger);
                let mut branches = BTreeMap::new();
                for br in &act.branches {
                    branches.insert(br.outcome.clone(), br.effects.clone());
                }
                ui_actions.insert(
                    key,
                    CanonicalUiAction {
                        component: comp.name.clone(),
                        trigger: act.trigger.clone(),
                        target_function: act.target_function.clone(),
                        branches,
                    },
                );
            }
        }

        let mut http_contracts = BTreeMap::new();
        for hc in &spec.http_contracts {
            let key = format!("{} {}", hc.method, hc.path);
            let mut cases = BTreeMap::new();
            let mut case_assertions = BTreeMap::new();
            for c in &hc.cases {
                cases.insert(c.name.clone(), c.expected_status);
                let mut expected_body_contains = c.expected_body_contains.clone();
                expected_body_contains.sort();
                let mut expected_json_fields = c.expected_json_fields.clone();
                expected_json_fields.sort();
                case_assertions.insert(
                    c.name.clone(),
                    CanonicalHttpCase {
                        expected_status: c.expected_status,
                        request_body: c.request_body.clone(),
                        request_content_type: c.request_content_type.clone(),
                        expected_body_contains,
                        expected_json_fields,
                    },
                );
            }
            http_contracts.insert(
                key,
                CanonicalHttpContract {
                    method: hc.method.clone(),
                    path: hc.path.clone(),
                    within_ms: hc.within_ms,
                    cases,
                    case_assertions,
                },
            );
        }

        let mut stories = BTreeMap::new();
        for st in &spec.stories {
            let cleanup_json = if st.cleanup.is_empty() {
                String::new()
            } else {
                serde_json::to_string(&st.cleanup).unwrap_or_default()
            };
            stories.insert(
                st.id.clone(),
                CanonicalStory {
                    title: st.title.clone(),
                    target_kind: st.target_kind.clone(),
                    target: st.target.clone(),
                    role: st.role.clone(),
                    env_overrides: st.env_overrides.clone(),
                    props_json: st.props_json.clone(),
                    step_count: st.steps.len(),
                    steps_json: serde_json::to_string(&st.steps).unwrap_or_default(),
                    cleanup_count: st.cleanup.len(),
                    cleanup_json,
                },
            );
        }

        let mut logic_cases = BTreeMap::new();
        for lc in &spec.logic_cases {
            let key = format!("{}::{}", lc.function_name, lc.case_name);
            let val = format!(
                "({}) => {}",
                lc.args_json,
                lc.expected_json
                    .as_deref()
                    .map(|s| s.to_string())
                    .or_else(|| lc.expected_throws.as_ref().map(|t| format!("throws({t})")))
                    .unwrap_or_default()
            );
            logic_cases.insert(key, val);
        }

        let mut snapshot = Self {
            schema_version: 1,
            hash: String::new(),
            types,
            states,
            functions,
            ui_actions,
            http_contracts,
            stories,
            logic_cases,
        };
        snapshot.hash = snapshot.compute_hash();
        snapshot
    }

    fn compute_hash(&self) -> String {
        let mut clone = self.clone();
        clone.hash.clear();
        let canonical = serde_json::to_string(&clone).unwrap_or_default();
        let mut hasher = Sha256::new();
        hasher.update(canonical.as_bytes());
        hex::encode(hasher.finalize())
    }

    pub fn diff(&self, current: &Self) -> SnapshotDiff {
        if self.hash == current.hash {
            return SnapshotDiff {
                identical: true,
                previous_hash: self.hash.clone(),
                current_hash: current.hash.clone(),
                changes: Vec::new(),
            };
        }

        let mut changes = Vec::new();

        for (k, old_fn) in &self.functions {
            match current.functions.get(k) {
                None => changes.push(SnapshotChange {
                    kind: "removed_function".into(),
                    target: k.clone(),
                    detail: format!("Function contract `{k}` was removed"),
                }),
                Some(new_fn) if old_fn != new_fn => {
                    for outcome in old_fn.outcomes.keys() {
                        if !new_fn.outcomes.contains_key(outcome) {
                            changes.push(SnapshotChange {
                                kind: "removed_outcome".into(),
                                target: format!("{k}.{outcome}"),
                                detail: format!("Outcome `{outcome}` removed from `{k}`"),
                            });
                        }
                    }
                    for outcome in new_fn.outcomes.keys() {
                        if !old_fn.outcomes.contains_key(outcome) {
                            changes.push(SnapshotChange {
                                kind: "added_outcome".into(),
                                target: format!("{k}.{outcome}"),
                                detail: format!("New outcome `{outcome}` added to `{k}`"),
                            });
                        }
                    }
                    if old_fn.throws != new_fn.throws {
                        changes.push(SnapshotChange {
                            kind: "changed_throws".into(),
                            target: k.clone(),
                            detail: format!(
                                "@throws in `{k}` changed ({:?} -> {:?})",
                                old_fn.throws, new_fn.throws
                            ),
                        });
                    }
                    if old_fn.within_ms != new_fn.within_ms {
                        changes.push(SnapshotChange {
                            kind: "changed_timeout".into(),
                            target: k.clone(),
                            detail: format!(
                                "Time budget in `{k}` changed ({:?}ms -> {:?}ms)",
                                old_fn.within_ms, new_fn.within_ms
                            ),
                        });
                    }
                    if old_fn.assumes != new_fn.assumes {
                        changes.push(SnapshotChange {
                            kind: "changed_assumes".into(),
                            target: k.clone(),
                            detail: format!(
                                "@assumes in `{k}` changed ({:?} -> {:?})",
                                old_fn.assumes, new_fn.assumes
                            ),
                        });
                    }
                    if old_fn.params != new_fn.params || old_fn.return_type != new_fn.return_type || old_fn.is_async != new_fn.is_async {
                        changes.push(SnapshotChange {
                            kind: "changed_signature".into(),
                            target: k.clone(),
                            detail: format!("Signature/params of `{k}` changed"),
                        });
                    }
                }
                _ => {}
            }
        }
        for k in current.functions.keys() {
            if !self.functions.contains_key(k) {
                changes.push(SnapshotChange {
                    kind: "added_function".into(),
                    target: k.clone(),
                    detail: format!("New function contract `{k}` added"),
                });
            }
        }

        for (k, old_act) in &self.ui_actions {
            match current.ui_actions.get(k) {
                None => changes.push(SnapshotChange {
                    kind: "removed_ui_action".into(),
                    target: k.clone(),
                    detail: format!("UI action `{k}` removed"),
                }),
                Some(new_act) if old_act != new_act => {
                    for (br, old_eff) in &old_act.branches {
                        match new_act.branches.get(br) {
                            None => changes.push(SnapshotChange {
                                kind: "removed_ui_branch".into(),
                                target: format!("{k}::{br}"),
                                detail: format!("UI branch `{br}` in `{k}` removed"),
                            }),
                            Some(new_eff) if old_eff != new_eff => changes.push(SnapshotChange {
                                kind: "changed_ui_branch".into(),
                                target: format!("{k}::{br}"),
                                detail: format!("Expected UI behavior for `{k}::{br}` changed"),
                            }),
                            _ => {}
                        }
                    }
                    for br in new_act.branches.keys() {
                        if !old_act.branches.contains_key(br) {
                            changes.push(SnapshotChange {
                                kind: "added_ui_branch".into(),
                                target: format!("{k}::{br}"),
                                detail: format!("New UI branch `{br}` added to `{k}`"),
                            });
                        }
                    }
                }
                _ => {}
            }
        }
        for k in current.ui_actions.keys() {
            if !self.ui_actions.contains_key(k) {
                changes.push(SnapshotChange {
                    kind: "added_ui_action".into(),
                    target: k.clone(),
                    detail: format!("New UI action `{k}` added"),
                });
            }
        }

        for (k, old_st) in &self.states {
            match current.states.get(k) {
                None => changes.push(SnapshotChange {
                    kind: "removed_state".into(),
                    target: k.clone(),
                    detail: format!("State contract `{k}` removed"),
                }),
                Some(new_st) if old_st != new_st => changes.push(SnapshotChange {
                    kind: "changed_state".into(),
                    target: k.clone(),
                    detail: format!("State/invariants in `{k}` changed"),
                }),
                _ => {}
            }
        }
        for k in current.states.keys() {
            if !self.states.contains_key(k) {
                changes.push(SnapshotChange {
                    kind: "added_state".into(),
                    target: k.clone(),
                    detail: format!("New state contract `{k}` added"),
                });
            }
        }

        for (k, old_hc) in &self.http_contracts {
            match current.http_contracts.get(k) {
                None => changes.push(SnapshotChange {
                    kind: "removed_http_contract".into(),
                    target: k.clone(),
                    detail: format!("HTTP contract `{k}` removed"),
                }),
                Some(new_hc) if old_hc != new_hc => {
                    let mut specific = false;
                    if old_hc.within_ms != new_hc.within_ms {
                        specific = true;
                        changes.push(SnapshotChange {
                            kind: "changed_http_timeout".into(),
                            target: k.clone(),
                            detail: format!(
                                "HTTP time budget for `{k}` changed ({:?}ms -> {:?}ms)",
                                old_hc.within_ms, new_hc.within_ms
                            ),
                        });
                    }
                    for (case_name, old_status) in &old_hc.cases {
                        match new_hc.cases.get(case_name) {
                            None => {
                                specific = true;
                                changes.push(SnapshotChange {
                                    kind: "removed_http_case".into(),
                                    target: format!("{k}::{case_name}"),
                                    detail: format!("HTTP case `{case_name}` removed from `{k}`"),
                                });
                            }
                            Some(new_status) => {
                                let old_assert = old_hc.case_assertions.get(case_name);
                                let new_assert = new_hc.case_assertions.get(case_name);
                                if old_status != new_status || old_assert != new_assert {
                                    specific = true;
                                    let mut parts = Vec::new();
                                    if old_status != new_status {
                                        parts.push(format!("status {old_status} -> {new_status}"));
                                    }
                                    if let (Some(oa), Some(na)) = (old_assert, new_assert) {
                                        if oa.expected_json_fields != na.expected_json_fields {
                                            parts.push("fields".to_string());
                                        }
                                        if oa.expected_body_contains != na.expected_body_contains {
                                            parts.push("body_contains".to_string());
                                        }
                                        if oa.request_body != na.request_body
                                            || oa.request_content_type != na.request_content_type
                                        {
                                            parts.push("request".to_string());
                                        }
                                    } else if old_assert.is_some() != new_assert.is_some() {
                                        parts.push("assertions".to_string());
                                    }
                                    let why = if parts.is_empty() {
                                        "assertions changed".to_string()
                                    } else {
                                        parts.join(", ")
                                    };
                                    changes.push(SnapshotChange {
                                        kind: "changed_http_case".into(),
                                        target: format!("{k}::{case_name}"),
                                        detail: format!("HTTP case `{case_name}` in `{k}` changed ({why})"),
                                    });
                                }
                            }
                        }
                    }
                    for case_name in new_hc.cases.keys() {
                        if !old_hc.cases.contains_key(case_name) {
                            specific = true;
                            changes.push(SnapshotChange {
                                kind: "added_http_case".into(),
                                target: format!("{k}::{case_name}"),
                                detail: format!("New HTTP case `{case_name}` added to `{k}`"),
                            });
                        }
                    }
                    if !specific {
                        changes.push(SnapshotChange {
                            kind: "changed_http_contract".into(),
                            target: k.clone(),
                            detail: format!("HTTP contract `{k}` changed"),
                        });
                    }
                }
                _ => {}
            }
        }
        for k in current.http_contracts.keys() {
            if !self.http_contracts.contains_key(k) {
                changes.push(SnapshotChange {
                    kind: "added_http_contract".into(),
                    target: k.clone(),
                    detail: format!("New HTTP contract `{k}` added"),
                });
            }
        }

        for (k, old_st) in &self.stories {
            match current.stories.get(k) {
                None => changes.push(SnapshotChange {
                    kind: "removed_story".into(),
                    target: k.clone(),
                    detail: format!("User story `{k}` was removed"),
                }),
                Some(new_st) if old_st != new_st => {
                    let mut diffs = Vec::new();
                    if old_st.target != new_st.target || old_st.target_kind != new_st.target_kind {
                        diffs.push("target");
                    }
                    if old_st.role != new_st.role {
                        diffs.push("role");
                    }
                    if old_st.steps_json != new_st.steps_json || old_st.step_count != new_st.step_count {
                        diffs.push("steps");
                    }
                    if old_st.cleanup_json != new_st.cleanup_json
                        || old_st.cleanup_count != new_st.cleanup_count
                    {
                        diffs.push("cleanup");
                    }
                    if old_st.env_overrides != new_st.env_overrides {
                        diffs.push("env");
                    }
                    if old_st.props_json != new_st.props_json {
                        diffs.push("props");
                    }
                    if old_st.title != new_st.title {
                        diffs.push("title");
                    }
                    let summary = if diffs.is_empty() {
                        "definition".to_string()
                    } else {
                        diffs.join(", ")
                    };
                    changes.push(SnapshotChange {
                        kind: "changed_story".into(),
                        target: k.clone(),
                        detail: format!("User story `{k}` changed ({summary})"),
                    });
                }
                _ => {}
            }
        }
        for k in current.stories.keys() {
            if !self.stories.contains_key(k) {
                changes.push(SnapshotChange {
                    kind: "added_story".into(),
                    target: k.clone(),
                    detail: format!("New user story `{k}` added"),
                });
            }
        }

        for (k, old_lc) in &self.logic_cases {
            match current.logic_cases.get(k) {
                None => changes.push(SnapshotChange {
                    kind: "removed_logic_case".into(),
                    target: k.clone(),
                    detail: format!("Logic rule `@case {k}` was removed"),
                }),
                Some(new_lc) if old_lc != new_lc => changes.push(SnapshotChange {
                    kind: "changed_logic_case".into(),
                    target: k.clone(),
                    detail: format!("Logic rule `@case {k}` changed ({old_lc} -> {new_lc})"),
                }),
                _ => {}
            }
        }
        for k in current.logic_cases.keys() {
            if !self.logic_cases.contains_key(k) {
                changes.push(SnapshotChange {
                    kind: "added_logic_case".into(),
                    target: k.clone(),
                    detail: format!("New logic rule `@case {k}` added"),
                });
            }
        }

        for (k, old_ty) in &self.types {
            match current.types.get(k) {
                None => changes.push(SnapshotChange {
                    kind: "removed_type".into(),
                    target: k.clone(),
                    detail: format!("Type definition `{k}` was removed"),
                }),
                Some(new_ty) if old_ty != new_ty => changes.push(SnapshotChange {
                    kind: "changed_type".into(),
                    target: k.clone(),
                    detail: format!("Type definition `{k}` changed"),
                }),
                _ => {}
            }
        }
        for k in current.types.keys() {
            if !self.types.contains_key(k) {
                changes.push(SnapshotChange {
                    kind: "added_type".into(),
                    target: k.clone(),
                    detail: format!("New type definition `{k}` added"),
                });
            }
        }

        if changes.is_empty() {
            changes.push(SnapshotChange {
                kind: "changed_snapshot".into(),
                target: "snapshot".into(),
                detail: "Contract snapshot hash changed".into(),
            });
        }

        SnapshotDiff {
            identical: false,
            previous_hash: self.hash.clone(),
            current_hash: current.hash.clone(),
            changes,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::SourceLocation;
    use crate::types::*;

    fn sample_spec(line: usize, include_email_taken: bool) -> ProjectSpec {
        let mut outcomes = vec![
            OutcomeSpec { name: "ok".into(), fields: vec!["userId".into()], detail: None },
            OutcomeSpec { name: "weak_password".into(), fields: vec!["reason".into()], detail: None },
        ];
        if include_email_taken {
            outcomes.push(OutcomeSpec { name: "email_taken".into(), fields: vec![], detail: None });
        }
        ProjectSpec {
            project_name: "demo".into(),
            root_dir: "/tmp/a".into(),
            types: BTreeMap::new(),
            states: vec![],
            functions: vec![FunctionContract {
                name: "registerUser".into(),
                doc: Some("doc".into()),
                module_path: "src/lib/auth.ts".into(),
                is_async: true,
                is_stub: false,
                is_server_action: false,
                is_default_export: false,
                member_target: None,
                params: vec![],
                return_type: Some("RegisterResult".into()),
                throws: vec![ThrowSpec { error_type: None, condition: "password.length < 8".into() }],
                returns: Some(ReturnContract { is_async: true, within_ms: Some(2000), outcomes }),
                assumes: vec![],
                location: SourceLocation { file: "src/lib/auth.ts".into(), line, col: 1 },
            }],
            ui_components: vec![],
            pages: vec![],
            stylesheets: vec![],
            api_routes: vec![],
            http_contracts: vec![],
            env_vars: vec![],
            stories: vec![],
            logic_cases: vec![],
            runtime: None,
            skipped_files: vec![],
        }
    }

    #[test]
    fn snapshot_ignores_line_numbers_and_root_dir() {
        let mut s1 = sample_spec(10, true);
        let mut s2 = sample_spec(99, true);
        s1.root_dir = "C:/a".into();
        s2.root_dir = "D:/b".into();
        let snap1 = ContractSnapshot::from_spec(&s1);
        let snap2 = ContractSnapshot::from_spec(&s2);
        assert_eq!(snap1.hash, snap2.hash);
        assert!(snap1.diff(&snap2).identical);
    }

    #[test]
    fn snapshot_detects_removed_outcome() {
        let snap1 = ContractSnapshot::from_spec(&sample_spec(10, true));
        let snap2 = ContractSnapshot::from_spec(&sample_spec(10, false));
        let diff = snap1.diff(&snap2);
        assert!(!diff.identical);
        assert!(diff.changes.iter().any(|c| c.kind == "removed_outcome" && c.target == "registerUser.email_taken"));
    }

    #[test]
    fn snapshot_detects_story_cleanup_role_logic_and_http_field_weakening() {
        let mut s1 = sample_spec(10, true);
        s1.stories.push(UserStorySpec {
            id: "story_create_task".into(),
            title: "Create task".into(),
            feature: "Tasks".into(),
            description: None,
            target_kind: "page".into(),
            target: "/tasks".into(),
            target_file: Some("src/main.rs".into()),
            role: Some("admin".into()),
            env_overrides: BTreeMap::new(),
            props_json: None,
            steps: vec![StoryStep::Submit],
            cleanup: vec![CleanupStep::Api {
                method: "DELETE".into(),
                path: "/api/tasks/{{taskId}}".into(),
                body_json: None,
                expected_status: Some(204),
            }],
            location: SourceLocation {
                file: "src/main.rs".into(),
                line: 20,
                col: 1,
            },
        });
        s1.logic_cases.push(LogicCaseSpec {
            function_name: "calcTax".into(),
            module_path: "src/lib/tax.ts".into(),
            case_name: "standard".into(),
            args_json: "100".into(),
            expected_json: Some("19".into()),
            expected_throws: None,
            location: SourceLocation {
                file: "src/lib/tax.ts".into(),
                line: 5,
                col: 1,
            },
        });
        s1.http_contracts.push(HttpContract {
            name: "POST /api/tasks".into(),
            method: "POST".into(),
            path: "/api/tasks".into(),
            doc: None,
            within_ms: Some(2000),
            cases: vec![HttpCaseSpec {
                name: "ok".into(),
                expected_status: 201,
                request_body: Some(r#"{"title":"Ship"}"#.into()),
                request_content_type: Some("application/json".into()),
                expected_body_contains: vec!["Ship".into()],
                expected_json_fields: vec!["id".into(), "title".into()],
            }],
            location: SourceLocation {
                file: "src/main.rs".into(),
                line: 50,
                col: 1,
            },
        });

        let snap1 = ContractSnapshot::from_spec(&s1);

        // 1. Removing @cleanup must trigger SNAPSHOT_DRIFT with changed_story (cleanup)
        let mut s_no_cleanup = s1.clone();
        s_no_cleanup.stories[0].cleanup.clear();
        let diff_cleanup = snap1.diff(&ContractSnapshot::from_spec(&s_no_cleanup));
        assert!(!diff_cleanup.identical);
        assert!(
            diff_cleanup
                .changes
                .iter()
                .any(|c| c.kind == "changed_story" && c.detail.contains("cleanup")),
            "expected changed_story(cleanup), got {:?}",
            diff_cleanup.changes
        );

        // 2. Changing @as role must trigger changed_story (role)
        let mut s_role = s1.clone();
        s_role.stories[0].role = Some("guest".into());
        let diff_role = snap1.diff(&ContractSnapshot::from_spec(&s_role));
        assert!(!diff_role.identical);
        assert!(
            diff_role
                .changes
                .iter()
                .any(|c| c.kind == "changed_story" && c.detail.contains("role")),
            "expected changed_story(role), got {:?}",
            diff_role.changes
        );

        // 3. Softening @case expected value must report changed_logic_case (never changed_types)
        let mut s_logic = s1.clone();
        s_logic.logic_cases[0].expected_json = Some("0".into());
        let diff_logic = snap1.diff(&ContractSnapshot::from_spec(&s_logic));
        assert!(!diff_logic.identical);
        assert!(
            diff_logic
                .changes
                .iter()
                .any(|c| c.kind == "changed_logic_case" && c.target == "calcTax::standard"),
            "expected changed_logic_case, got {:?}",
            diff_logic.changes
        );
        assert!(!diff_logic.changes.iter().any(|c| c.kind == "changed_types"));

        // 4. Removing expected_json_fields from @http must report changed_http_case (fields)
        let mut s_http = s1.clone();
        s_http.http_contracts[0].cases[0].expected_json_fields.clear();
        let diff_http = snap1.diff(&ContractSnapshot::from_spec(&s_http));
        assert!(!diff_http.identical);
        assert!(
            diff_http
                .changes
                .iter()
                .any(|c| c.kind == "changed_http_case" && c.detail.contains("fields")),
            "expected changed_http_case(fields), got {:?}",
            diff_http.changes
        );

        // 5. Legacy snapshot JSON without new optional fields still deserializes cleanly
        let legacy_json = r#"{
            "schema_version": 1,
            "hash": "legacy",
            "types": {},
            "states": {},
            "functions": {},
            "ui_actions": {},
            "http_contracts": {
                "POST /api/tasks": {
                    "method": "POST",
                    "path": "/api/tasks",
                    "within_ms": 2000,
                    "cases": { "ok": 201 }
                }
            },
            "stories": {
                "story_create_task": {
                    "title": "Create task",
                    "target_kind": "page",
                    "target": "/tasks",
                    "env_overrides": {},
                    "step_count": 1,
                    "steps_json": "[{\"kind\":\"submit\"}]"
                }
            }
        }"#;
        let legacy: ContractSnapshot =
            serde_json::from_str(legacy_json).expect("legacy snapshot JSON must deserialize");
        assert!(legacy.stories["story_create_task"].cleanup_json.is_empty());
        assert!(legacy.http_contracts["POST /api/tasks"].case_assertions.is_empty());
    }
}
