use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};
use yanluo_driver_proto::{BranchExecutionResult, DriverVerificationReport};
use yanluo_ir::{
    domain::{is_critical_domain, is_generic_domain_label, resolve_domain},
    InvariantKind, UiComponentSpec,
};

use crate::{EngineError, FullCheckResult};

pub const MAP_MARKER_START: &str = "<!-- yanluo:map:start -->";
pub const MAP_MARKER_END: &str = "<!-- yanluo:map:end -->";

#[derive(Debug, Clone)]
pub struct MapOptions {
    /// Include runtime status, coverage percentages, top gaps, and failure triage info.
    /// Defaults to `false` so Git-tracked maps stay 100% deterministic.
    pub with_status: bool,
    /// Maximum number of coverage gaps included when `with_status` is true.
    pub max_gaps: usize,
    /// Whether `yanluo.snapshot.json` exists in the target project.
    pub snapshot_present: bool,
}

impl Default for MapOptions {
    fn default() -> Self {
        Self {
            with_status: false,
            max_gaps: 10,
            snapshot_present: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CodebaseMap {
    pub schema_version: u32,
    pub mode: String,
    pub project_name: String,
    pub runtime: MapRuntimeInfo,
    pub snapshot_present: bool,
    pub snapshot_hash: String,
    pub commands: MapCommands,
    pub summary: MapSummary,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub engines: Vec<MapEngineEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accounts: Vec<MapAccountEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hooks: Vec<MapHookEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub domains: Vec<MapDomainEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub invariants: Vec<MapInvariantEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stories: Vec<MapStoryEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub apis: Vec<MapApiEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub logic_modules: Vec<MapLogicModuleEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ui_contracts: Vec<MapUiContractEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub impact_rules: Vec<MapImpactRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub public_env_vars: Vec<MapEnvVarEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<MapHydratedStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MapRuntimeInfo {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub watch_paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MapCommands {
    pub check: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_snapshot: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verify_core: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verify_http: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verify_browser: Option<String>,
    pub verify_all: String,
    pub docs: String,
    pub map: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MapSummary {
    pub domains: usize,
    pub pages: usize,
    pub api_routes: usize,
    pub http_contracts: usize,
    pub ui_components: usize,
    pub interactive_components: usize,
    pub ui_actions: usize,
    pub stories: usize,
    pub logic_cases: usize,
    pub states: usize,
    pub invariants: usize,
    pub functions: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MapEngineEntry {
    pub id: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub browsers: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude_routes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MapAccountEntry {
    pub id: String,
    pub role: String,
    pub auth: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub include_routes: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude_routes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MapHookEntry {
    pub stage: String,
    pub command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MapDomainEntry {
    pub name: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub critical: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub api_routes: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ui_components: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stories: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub logic_modules: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub verify_commands: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coverage_percent: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MapInvariantEntry {
    pub state: String,
    pub kind: String,
    pub expression: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub within_ms: Option<u64>,
    pub location: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MapStoryEntry {
    pub id: String,
    pub title: String,
    pub domain: String,
    pub target_kind: String,
    pub target: String,
    pub file: String,
    pub role: String,
    pub has_cleanup: bool,
    pub step_count: usize,
    pub verify_command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MapApiEntry {
    pub route: String,
    pub methods: Vec<String>,
    pub file: String,
    pub domain: String,
    pub requires_auth: bool,
    pub has_http_contract: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MapLogicModuleEntry {
    pub module_path: String,
    pub domain: String,
    pub functions: Vec<String>,
    pub case_count: usize,
    pub verify_command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MapUiContractEntry {
    pub component: String,
    pub module_path: String,
    pub domain: String,
    pub triggers: Vec<String>,
    pub verify_command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MapImpactRule {
    pub pattern: String,
    pub rule: String,
    pub engine: String,
    pub command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MapEnvVarEntry {
    pub name: String,
    pub is_feature_flag: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub used_in: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MapHydratedStatus {
    pub spec_valid: bool,
    pub ui_static_valid: bool,
    pub overall_passed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_blame: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coverage_percent: Option<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dimensions: Vec<MapCoverageDimension>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub top_gaps: Vec<MapGapEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failures: Vec<MapFailureSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failures_log: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MapCoverageDimension {
    pub id: String,
    pub label: String,
    pub percent: u8,
    pub covered: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MapGapEntry {
    pub priority: String,
    pub category: String,
    pub domain: String,
    pub title: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MapFailureSummary {
    pub engine: String,
    pub blame: String,
    pub title: String,
    pub target: String,
    pub detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repro_command: Option<String>,
}

fn is_false(v: &bool) -> bool {
    !*v
}

fn is_interactive_component(c: &UiComponentSpec) -> bool {
    if !c.is_client || !c.is_exported {
        return false;
    }
    if !c.actions.is_empty() {
        return true;
    }
    let ex = &c.extracted_ui;
    !ex.inputs.is_empty()
        || !ex.fetch_calls.is_empty()
        || !ex.triggers.is_empty()
        || !ex.called_functions.is_empty()
}

fn strip_browser_suffix(id: &str) -> &str {
    for suffix in ["::chromium", "::firefox", "::webkit"] {
        if let Some(stripped) = id.strip_suffix(suffix) {
            return stripped;
        }
    }
    id
}

fn story_live_status(state: &FullCheckResult, story_id: &str) -> String {
    if let Some(br) = &state.browser_report {
        let mut saw_pass = false;
        for r in &br.results {
            let matches = r
                .scenario_id
                .strip_prefix("browser_story::")
                .map(|raw| strip_browser_suffix(raw) == story_id)
                .unwrap_or(false);
            if matches {
                if !r.passed {
                    return "failed".to_string();
                }
                saw_pass = true;
            }
        }
        if saw_pass {
            return "verified".to_string();
        }
    }
    if let Some(sr) = &state.story_report {
        if let Some(r) = sr.results.iter().find(|r| r.scenario_id == story_id) {
            return if r.passed { "verified" } else { "failed" }.to_string();
        }
    }
    "unchecked".to_string()
}

fn api_live_status(state: &FullCheckResult, route: &str) -> String {
    let mut matched: Vec<&BranchExecutionResult> = Vec::new();
    for rep in [state.api_report.as_ref(), state.http_report.as_ref()]
        .into_iter()
        .flatten()
    {
        for r in &rep.results {
            if r.observed.route == route
                || r.component.contains(route)
                || r.scenario_id.contains(route)
            {
                matched.push(r);
            }
        }
    }
    if matched.is_empty() {
        "unchecked".to_string()
    } else if matched.iter().all(|r| r.passed) {
        "verified".to_string()
    } else {
        "failed".to_string()
    }
}

fn build_impact_rules(runtime_id: &str, state: &FullCheckResult) -> Vec<MapImpactRule> {
    let samples: Vec<(&str, &str)> = match runtime_id {
        "nextjs-app-router" => vec![
            ("app/api/**/route.ts", "app/api/example/route.ts"),
            ("app/**/page.tsx", "app/example/page.tsx"),
            ("components/**/*.tsx", "components/Example.tsx"),
            ("lib/**/*.ts", "lib/example.ts"),
            ("services/**/*.ts", "services/example.ts"),
        ],
        "rust-web" => vec![
            ("src/routes/**/*.rs", "src/routes/example.rs"),
            ("src/**/*.rs", "src/main.rs"),
        ],
        "go-http" => vec![
            ("internal/api/**/*.go", "internal/api/handler.go"),
            ("handlers/**/*.go", "handlers/example.go"),
        ],
        "python-fastapi-django" => vec![
            ("app/routes/**/*.py", "app/routes/example.py"),
            ("app/**/*.py", "app/main.py"),
        ],
        "php-laravel" => vec![
            ("routes/api.php", "routes/api.php"),
            ("app/Http/Controllers/**/*.php", "app/Http/Controllers/ExampleController.php"),
        ],
        "elixir-phoenix" => vec![
            ("lib/*_web/controllers/**/*.ex", "lib/app_web/controllers/example_controller.ex"),
            ("lib/*_web/live/**/*.ex", "lib/app_web/live/example_live.ex"),
        ],
        "nodejs" => vec![
            ("src/routes/**/*.mjs", "src/routes/example.mjs"),
            ("src/**/*.mjs", "src/server.mjs"),
        ],
        _ => vec![
            ("src/api/**/*.ts", "src/api/example.ts"),
            ("src/components/**/*.tsx", "src/components/Example.tsx"),
            ("src/lib/**/*.ts", "src/lib/example.ts"),
        ],
    };

    let has_browser = !state.spec.pages.is_empty() || !state.spec.stories.is_empty();
    let has_http = !state.spec.api_routes.is_empty() || !state.spec.http_contracts.is_empty();
    let has_core = !state.spec.logic_cases.is_empty()
        || state.spec.ui_components.iter().any(|c| !c.actions.is_empty());

    let mut rules = Vec::new();
    let mut seen = BTreeSet::new();

    for (pattern, sample_path) in samples {
        let imp = yanluo_analyzer::runtimes::classify_watch_change(runtime_id, sample_path);
        let is_page_pattern = pattern.contains("page.tsx") || pattern.contains("live/");
        let (engine, command) = if is_page_pattern && has_browser {
            (
                "browser".to_string(),
                "yanluo verify . --driver browser --only-route <route>".to_string(),
            )
        } else {
            match imp.engine_filter.as_str() {
                "http-api" if has_http => (
                    "http-api".to_string(),
                    "yanluo verify . --driver http --ci".to_string(),
                ),
                "browser" if has_browser => (
                    "browser".to_string(),
                    "yanluo verify . --driver browser --only-route <route>".to_string(),
                ),
                "yanluo-core" if has_core => (
                    "yanluo-core".to_string(),
                    "yanluo verify . --driver code-ui --ci".to_string(),
                ),
                _ => ("check".to_string(), "yanluo check .".to_string()),
            }
        };

        if seen.insert((pattern.to_string(), engine.clone())) {
            rules.push(MapImpactRule {
                pattern: pattern.to_string(),
                rule: imp.rule,
                engine,
                command,
            });
        }
    }

    rules.push(MapImpactRule {
        pattern: "yanluo.config.json".to_string(),
        rule: "Configuration changed".to_string(),
        engine: "all".to_string(),
        command: "yanluo check . && yanluo verify . --driver all --ci".to_string(),
    });

    rules
}

/// Builds a structured, machine-readable `CodebaseMap` directly from `FullCheckResult`.
/// In default (`with_status = false`) mode, output is 100% deterministic and Git-diff stable.
pub fn build_codebase_map(state: &FullCheckResult, opts: &MapOptions) -> CodebaseMap {
    let spec = &state.spec;
    let config = &state.config;
    let domain_rules = config.domains.as_slice();

    let runtime = if let Some(rt) = &spec.runtime {
        MapRuntimeInfo {
            id: rt.id.clone(),
            name: rt.name.clone(),
            version: rt.version.clone(),
            watch_paths: rt
                .watch
                .as_ref()
                .map(|w| w.watch_paths.clone())
                .unwrap_or_default(),
        }
    } else {
        MapRuntimeInfo {
            id: "generic-ts".to_string(),
            name: "TypeScript / React (Generic)".to_string(),
            version: None,
            watch_paths: vec![],
        }
    };

    let engines: Vec<MapEngineEntry> = config
        .plugins
        .engines
        .iter()
        .filter(|e| e.enabled)
        .map(|e| MapEngineEntry {
            id: e.id.clone(),
            kind: e.kind.clone(),
            mode: e.mode.clone(),
            browsers: e.browsers.clone(),
            base_url: e.base_url.clone(),
            exclude_routes: e.exclude_routes.clone(),
        })
        .collect();

    let accounts: Vec<MapAccountEntry> = config
        .accounts
        .iter()
        .filter(|a| a.enabled)
        .map(|a| MapAccountEntry {
            id: a.id.clone(),
            role: a.role.clone(),
            auth: a.auth.clone(),
            include_routes: a.include_routes.clone(),
            exclude_routes: a.exclude_routes.clone(),
        })
        .collect();

    let mut hooks = Vec::new();
    for (stage, cmd_opt) in [
        ("before_suite", &config.hooks.before_suite),
        ("after_suite", &config.hooks.after_suite),
        ("before_story", &config.hooks.before_story),
        ("after_story", &config.hooks.after_story),
    ] {
        if let Some(cmd) = cmd_opt.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            hooks.push(MapHookEntry {
                stage: stage.to_string(),
                command: cmd.to_string(),
            });
        }
    }

    let has_core = !spec.logic_cases.is_empty()
        || spec.ui_components.iter().any(|c| !c.actions.is_empty());
    let has_http = !spec.api_routes.is_empty() || !spec.http_contracts.is_empty();
    let has_browser = !spec.pages.is_empty() || !spec.stories.is_empty();

    let commands = MapCommands {
        check: "yanluo check .".to_string(),
        check_snapshot: opts
            .snapshot_present
            .then(|| "yanluo check . --snapshot".to_string()),
        verify_core: has_core.then(|| "yanluo verify . --driver code-ui --ci".to_string()),
        verify_http: has_http.then(|| "yanluo verify . --driver http --ci".to_string()),
        verify_browser: has_browser.then(|| "yanluo verify . --driver browser --ci".to_string()),
        verify_all: "yanluo verify . --driver all --ci".to_string(),
        docs: "yanluo docs . --format md --out docs/product-spec.md".to_string(),
        map: "yanluo map . --format md".to_string(),
    };

    // Unify story @feature with its target page route (same rule as coverage.rs)
    let mut story_feature_by_page_route: HashMap<String, String> = HashMap::new();
    for st in &spec.stories {
        if st.target_kind == "page" && !is_generic_domain_label(&st.feature) {
            story_feature_by_page_route
                .entry(st.target.to_lowercase())
                .or_insert_with(|| st.feature.trim().to_string());
        }
    }

    #[derive(Default)]
    struct DomBucket {
        pages: BTreeSet<String>,
        api_routes: BTreeSet<String>,
        ui_components: BTreeSet<String>,
        ui_action_components: BTreeSet<String>,
        stories: BTreeSet<String>,
        logic_modules: BTreeSet<String>,
    }
    let mut domain_buckets: BTreeMap<String, DomBucket> = BTreeMap::new();

    let concrete_pages: Vec<_> = spec
        .pages
        .iter()
        .filter(|p| !p.route.contains("[..."))
        .collect();
    let mut page_route_by_file: HashMap<String, &str> = HashMap::new();
    for p in &concrete_pages {
        page_route_by_file.insert(p.file_path.replace('\\', "/").to_lowercase(), p.route.as_str());
        let story_feat = story_feature_by_page_route
            .get(&p.route.to_lowercase())
            .map(String::as_str);
        let dom = resolve_domain(Some(&p.route), Some(&p.file_path), story_feat, domain_rules);
        domain_buckets
            .entry(dom)
            .or_default()
            .pages
            .insert(p.route.clone());
    }

    let http_contract_paths: BTreeSet<String> = spec
        .http_contracts
        .iter()
        .map(|h| h.path.to_lowercase())
        .collect();

    let mut apis: Vec<MapApiEntry> = Vec::new();
    for a in &spec.api_routes {
        let dom = resolve_domain(Some(&a.route), Some(&a.file_path), None, domain_rules);
        domain_buckets
            .entry(dom.clone())
            .or_default()
            .api_routes
            .insert(a.route.clone());
        let mut methods = a.methods.clone();
        methods.sort();
        methods.dedup();
        apis.push(MapApiEntry {
            route: a.route.clone(),
            methods,
            file: a.file_path.clone(),
            domain: dom,
            requires_auth: a.requires_auth,
            has_http_contract: http_contract_paths.contains(&a.route.to_lowercase()),
            status: opts.with_status.then(|| api_live_status(state, &a.route)),
        });
    }
    // Include standalone @http contracts that weren't in discovered api_routes
    for hc in &spec.http_contracts {
        if !apis
            .iter()
            .any(|a| a.route.eq_ignore_ascii_case(&hc.path))
        {
            let dom = resolve_domain(Some(&hc.path), Some(&hc.location.file), None, domain_rules);
            domain_buckets
                .entry(dom.clone())
                .or_default()
                .api_routes
                .insert(hc.path.clone());
            apis.push(MapApiEntry {
                route: hc.path.clone(),
                methods: vec![hc.method.clone()],
                file: hc.location.file.clone(),
                domain: dom,
                requires_auth: false,
                has_http_contract: true,
                status: opts.with_status.then(|| api_live_status(state, &hc.path)),
            });
        }
    }
    apis.sort_by(|a, b| a.route.cmp(&b.route).then_with(|| a.file.cmp(&b.file)));

    let mut interactive_count = 0usize;
    let mut ui_actions_count = 0usize;
    let mut ui_contracts: Vec<MapUiContractEntry> = Vec::new();
    for c in &spec.ui_components {
        let interactive = is_interactive_component(c);
        if interactive {
            interactive_count += 1;
        }
        let comp_route = page_route_by_file
            .get(&c.module_path.replace('\\', "/").to_lowercase())
            .copied();
        let dom = resolve_domain(comp_route, Some(&c.module_path), None, domain_rules);
        if interactive {
            domain_buckets
                .entry(dom.clone())
                .or_default()
                .ui_components
                .insert(c.name.clone());
        }
        if !c.actions.is_empty() {
            ui_actions_count += c.actions.len();
            domain_buckets
                .entry(dom.clone())
                .or_default()
                .ui_action_components
                .insert(c.name.clone());
            let mut triggers: Vec<String> = c.actions.iter().map(|a| a.trigger.clone()).collect();
            triggers.sort();
            triggers.dedup();
            ui_contracts.push(MapUiContractEntry {
                component: c.name.clone(),
                module_path: c.module_path.clone(),
                domain: dom,
                triggers,
                verify_command: format!("yanluo verify . --driver code-ui --component {}", c.name),
            });
        }
    }
    ui_contracts.sort_by(|a, b| {
        a.component
            .cmp(&b.component)
            .then_with(|| a.module_path.cmp(&b.module_path))
    });

    let mut stories: Vec<MapStoryEntry> = Vec::new();
    for st in &spec.stories {
        let story_route = if st.target_kind == "page" {
            Some(st.target.as_str())
        } else {
            None
        };
        let story_file = st
            .target_file
            .as_deref()
            .unwrap_or(st.location.file.as_str());
        let dom = resolve_domain(story_route, Some(story_file), Some(&st.feature), domain_rules);
        domain_buckets
            .entry(dom.clone())
            .or_default()
            .stories
            .insert(st.id.clone());
        let verify_cmd = if st.target_kind == "page" {
            format!("yanluo verify . --driver browser --only-story {}", st.id)
        } else {
            format!("yanluo verify . --driver code-ui --component {}", st.target)
        };
        stories.push(MapStoryEntry {
            id: st.id.clone(),
            title: st.title.clone(),
            domain: dom,
            target_kind: st.target_kind.clone(),
            target: st.target.clone(),
            file: story_file.to_string(),
            role: st.role.clone().unwrap_or_else(|| "guest".to_string()),
            has_cleanup: !st.cleanup.is_empty(),
            step_count: st.steps.len(),
            verify_command: verify_cmd,
            status: opts.with_status.then(|| story_live_status(state, &st.id)),
        });
    }
    stories.sort_by(|a, b| a.domain.cmp(&b.domain).then_with(|| a.id.cmp(&b.id)));

    let mut logic_by_mod: BTreeMap<String, (BTreeSet<String>, usize)> = BTreeMap::new();
    for lc in &spec.logic_cases {
        let entry = logic_by_mod.entry(lc.module_path.clone()).or_default();
        entry.0.insert(lc.function_name.clone());
        entry.1 += 1;
    }
    let mut logic_modules: Vec<MapLogicModuleEntry> = Vec::new();
    for (module_path, (fns, case_count)) in logic_by_mod {
        let dom = resolve_domain(None, Some(&module_path), None, domain_rules);
        domain_buckets
            .entry(dom.clone())
            .or_default()
            .logic_modules
            .insert(module_path.clone());
        logic_modules.push(MapLogicModuleEntry {
            module_path,
            domain: dom,
            functions: fns.into_iter().collect(),
            case_count,
            verify_command: "yanluo verify . --driver code-ui --ci".to_string(),
        });
    }

    let mut invariants: Vec<MapInvariantEntry> = Vec::new();
    for st in &spec.states {
        for inv in &st.invariants {
            let kind = match inv.kind {
                InvariantKind::Always => "always",
                InvariantKind::Eventually => "eventually",
            };
            invariants.push(MapInvariantEntry {
                state: st.name.clone(),
                kind: kind.to_string(),
                expression: inv.expression.clone(),
                within_ms: inv.within_ms,
                location: format!("{}:{}", inv.location.file, inv.location.line),
            });
        }
    }
    for f in &spec.functions {
        for a in &f.assumes {
            invariants.push(MapInvariantEntry {
                state: f.name.clone(),
                kind: "assumes".to_string(),
                expression: a.clone(),
                within_ms: None,
                location: format!("{}:{}", f.location.file, f.location.line),
            });
        }
    }
    invariants.sort_by(|a, b| {
        a.state
            .cmp(&b.state)
            .then_with(|| a.kind.cmp(&b.kind))
            .then_with(|| a.expression.cmp(&b.expression))
    });

    let cov_by_domain: HashMap<&str, u8> = if opts.with_status {
        state
            .coverage
            .as_ref()
            .map(|c| {
                c.domains
                    .iter()
                    .map(|d| (d.domain.as_str(), d.overall_percent))
                    .collect()
            })
            .unwrap_or_default()
    } else {
        HashMap::new()
    };

    let domains: Vec<MapDomainEntry> = domain_buckets
        .into_iter()
        .map(|(name, bucket)| {
            let mut verify_commands: Vec<String> = Vec::new();
            if let Some(first_story) = bucket.stories.iter().next() {
                verify_commands.push(format!(
                    "yanluo verify . --driver browser --only-story {first_story}"
                ));
            }
            if let Some(first_comp) = bucket.ui_action_components.iter().next() {
                verify_commands.push(format!(
                    "yanluo verify . --driver code-ui --component {first_comp}"
                ));
            } else if !bucket.logic_modules.is_empty() {
                verify_commands.push("yanluo verify . --driver code-ui --ci".to_string());
            }
            if bucket.stories.is_empty() {
                if let Some(first_page) = bucket.pages.iter().next() {
                    verify_commands.push(format!(
                        "yanluo verify . --driver browser --only-route {first_page}"
                    ));
                }
            }
            if !bucket.api_routes.is_empty() {
                verify_commands.push("yanluo verify . --driver http --ci".to_string());
            }
            if verify_commands.is_empty() {
                verify_commands.push("yanluo check .".to_string());
            }

            let coverage_percent = if opts.with_status {
                cov_by_domain.get(name.as_str()).copied()
            } else {
                None
            };

            MapDomainEntry {
                critical: is_critical_domain(&name, domain_rules),
                name,
                pages: bucket.pages.into_iter().collect(),
                api_routes: bucket.api_routes.into_iter().collect(),
                ui_components: bucket.ui_components.into_iter().collect(),
                stories: bucket.stories.into_iter().collect(),
                logic_modules: bucket.logic_modules.into_iter().collect(),
                verify_commands,
                coverage_percent,
            }
        })
        .collect();

    let public_env_vars: Vec<MapEnvVarEntry> = spec
        .env_vars
        .iter()
        .filter(|e| !e.is_secret && (e.is_feature_flag || e.is_public))
        .map(|e| MapEnvVarEntry {
            name: e.name.clone(),
            is_feature_flag: e.is_feature_flag,
            default_value: e.default_value.clone(),
            used_in: e.used_in.clone(),
        })
        .collect();

    let impact_rules = build_impact_rules(&runtime.id, state);

    let status = if opts.with_status {
        Some(build_hydrated_status(state, opts.max_gaps))
    } else {
        None
    };

    let summary = MapSummary {
        domains: domains.len(),
        pages: concrete_pages.len(),
        api_routes: apis.len(),
        http_contracts: spec.http_contracts.len(),
        ui_components: spec.ui_components.len(),
        interactive_components: interactive_count,
        ui_actions: ui_actions_count,
        stories: stories.len(),
        logic_cases: spec.logic_cases.len(),
        states: spec.states.len(),
        invariants: invariants.len(),
        functions: spec.functions.len(),
    };

    let snap_hash = if state.snapshot.hash.len() >= 12 {
        state.snapshot.hash[..12].to_string()
    } else {
        state.snapshot.hash.clone()
    };

    CodebaseMap {
        schema_version: 1,
        mode: if opts.with_status {
            "hydrated".to_string()
        } else {
            "static".to_string()
        },
        project_name: spec.project_name.clone(),
        runtime,
        snapshot_present: opts.snapshot_present,
        snapshot_hash: snap_hash,
        commands,
        summary,
        engines,
        accounts,
        hooks,
        domains,
        invariants,
        stories,
        apis,
        logic_modules,
        ui_contracts,
        impact_rules,
        public_env_vars,
        status,
    }
}

fn build_hydrated_status(state: &FullCheckResult, max_gaps: usize) -> MapHydratedStatus {
    let dimensions = state
        .coverage
        .as_ref()
        .map(|c| {
            c.dimensions
                .iter()
                .map(|d| MapCoverageDimension {
                    id: d.id.clone(),
                    label: d.label.clone(),
                    percent: d.percent,
                    covered: d.covered,
                    total: d.total,
                })
                .collect()
        })
        .unwrap_or_default();

    let top_gaps = state
        .coverage
        .as_ref()
        .map(|c| {
            c.gaps
                .iter()
                .take(max_gaps)
                .map(|g| MapGapEntry {
                    priority: g.priority.clone(),
                    category: g.category.clone(),
                    domain: g.domain.clone(),
                    title: g.title.clone(),
                    path: g.path.clone(),
                })
                .collect()
        })
        .unwrap_or_default();

    let mut failures: Vec<MapFailureSummary> = Vec::new();
    for d in &state.model_report.diagnostics {
        if d.severity == yanluo_ir::Severity::Error {
            failures.push(MapFailureSummary {
                engine: "model-checker".to_string(),
                blame: d.blame.to_string(),
                title: d.code.clone(),
                target: d
                    .location
                    .as_ref()
                    .map(|l| format!("{}:{}", l.file, l.line))
                    .unwrap_or_default(),
                detail: d.message.clone(),
                repro_command: Some("yanluo check . --json".to_string()),
            });
        }
    }

    let reports: [(&str, Option<&DriverVerificationReport>); 7] = [
        ("yanluo-core", state.logic_report.as_ref()),
        ("http-api", state.api_report.as_ref()),
        ("story", state.story_report.as_ref()),
        ("yanluo-core", state.driver_report.as_ref()),
        ("browser", state.browser_report.as_ref()),
        ("http-api", state.http_report.as_ref()),
        ("external", state.external_report.as_ref()),
    ];
    for (eng, rep_opt) in reports {
        if let Some(rep) = rep_opt {
            for r in &rep.results {
                if !r.passed {
                    let detail = r
                        .checks
                        .iter()
                        .filter(|c| !c.passed)
                        .map(|c| format!("{}: {}", c.label, c.detail))
                        .collect::<Vec<_>>()
                        .join(" | ");
                    let repro = if eng == "browser" {
                        if let Some(sid) = r.scenario_id.strip_prefix("browser_story::") {
                            let clean = strip_browser_suffix(sid);
                            Some(format!("yanluo verify . --driver browser --only-story {clean}"))
                        } else if !r.observed.route.is_empty() {
                            Some(format!(
                                "yanluo verify . --driver browser --only-route {}",
                                r.observed.route
                            ))
                        } else {
                            None
                        }
                    } else if eng == "http-api" {
                        Some("yanluo verify . --driver http --ci".to_string())
                    } else if eng == "yanluo-core" || eng == "story" {
                        Some("yanluo verify . --driver code-ui --ci".to_string())
                    } else {
                        None
                    };
                    failures.push(MapFailureSummary {
                        engine: eng.to_string(),
                        blame: r
                            .blame
                            .map(|b| b.to_string())
                            .unwrap_or_else(|| "FAIL".to_string()),
                        title: format!("{} ({})", r.component, r.outcome),
                        target: r.observed.route.clone(),
                        detail,
                        repro_command: repro,
                    });
                }
            }
        }
    }

    let logs_rel = state
        .config
        .storage
        .logs_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("{}/failures.md", s.trim_end_matches('/')))
        .unwrap_or_else(|| {
            format!(
                "{}/logs/failures.md",
                state.config.storage.dir.trim().trim_end_matches('/')
            )
        });

    MapHydratedStatus {
        spec_valid: state.model_report.spec_valid,
        ui_static_valid: state.model_report.ui_static_valid,
        overall_passed: state.overall_passed && failures.is_empty(),
        primary_blame: state.primary_blame.map(|b| b.to_string()),
        coverage_percent: state.coverage.as_ref().map(|c| c.overall_percent),
        dimensions,
        top_gaps,
        failures,
        failures_log: state.config.storage.logs_enabled.then_some(logs_rel),
    }
}

/// Renders the machine-readable JSON representation of `CodebaseMap`.
pub fn generate_machine_json(map: &CodebaseMap) -> String {
    let mut json = serde_json::to_string_pretty(map).unwrap_or_else(|_| "{}".to_string());
    json.push('\n');
    json
}

/// Renders a compact, token-efficient Markdown map designed for AI coding agents and `AGENTS.md`.
pub fn generate_agent_markdown(map: &CodebaseMap) -> String {
    let mut out = String::new();
    let rt_ver = map
        .runtime
        .version
        .as_deref()
        .map(|v| format!(" v{v}"))
        .unwrap_or_default();

    let _ = writeln!(out, "# Codebase Map — `{}`\n", map.project_name);
    let _ = writeln!(
        out,
        "- **Runtime:** `{}` ({}{rt_ver}) · **Mode:** `{}` · **Snapshot:** `{}`{}",
        map.runtime.id,
        map.runtime.name,
        map.mode,
        map.snapshot_hash,
        if map.snapshot_present {
            " (`yanluo.snapshot.json` active)"
        } else {
            ""
        }
    );
    let _ = writeln!(
        out,
        "- **Inventory:** {} domains · {} pages · {} APIs ({} `@http`) · {} `@story` · {} `@case` · {} `@ui.action` · {} invariants",
        map.summary.domains,
        map.summary.pages,
        map.summary.api_routes,
        map.summary.http_contracts,
        map.summary.stories,
        map.summary.logic_cases,
        map.summary.ui_actions,
        map.summary.invariants,
    );
    if !map.runtime.watch_paths.is_empty() {
        let _ = writeln!(
            out,
            "- **Source Roots:** {}",
            map.runtime
                .watch_paths
                .iter()
                .map(|p| format!("`{p}`"))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    if !map.accounts.is_empty() {
        let accs = map
            .accounts
            .iter()
            .map(|a| format!("`{}` ({}/{})", a.id, a.role, a.auth))
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(out, "- **Test Accounts:** {accs}");
    }
    out.push('\n');

    // Verification Commands
    out.push_str("## Verification Commands\n\n");
    if let Some(ref snap_cmd) = map.commands.check_snapshot {
        let _ = writeln!(out, "- **Static + Snapshot Gate:** `{snap_cmd}`");
    } else {
        let _ = writeln!(out, "- **Static Check:** `{}`", map.commands.check);
    }
    if let Some(ref cmd) = map.commands.verify_core {
        let _ = writeln!(out, "- **Core (`@case` / `@ui.action`):** `{cmd}`");
    }
    if let Some(ref cmd) = map.commands.verify_http {
        let _ = writeln!(out, "- **HTTP / API:** `{cmd}`");
    }
    if let Some(ref cmd) = map.commands.verify_browser {
        let _ = writeln!(out, "- **Browser E2E:** `{cmd}`");
    }
    let _ = writeln!(out, "- **Full Suite:** `{}`", map.commands.verify_all);
    if !map.hooks.is_empty() {
        let hook_summary = map
            .hooks
            .iter()
            .map(|h| format!("`{}`: `{}`", h.stage, h.command))
            .collect::<Vec<_>>()
            .join(" · ");
        let _ = writeln!(out, "- **Lifecycle Hooks:** {hook_summary}");
    }
    out.push('\n');

    // Domain & Impact Map
    if !map.domains.is_empty() {
        out.push_str("## Domains & Targeted Verification\n\n");
        let hydrated = map.status.is_some();
        if hydrated {
            out.push_str("| Domain | Pages | APIs | UI | Stories | Cov | Fast Verify |\n|---|---:|---:|---:|---:|---:|---|\n");
        } else {
            out.push_str("| Domain | Pages | APIs | UI | Stories | Fast Verify |\n|---|---:|---:|---:|---:|---|\n");
        }
        for d in &map.domains {
            let label = if d.critical {
                format!("**{}** ★", d.name)
            } else {
                format!("**{}**", d.name)
            };
            let fast_cmd = d
                .verify_commands
                .first()
                .map(|c| format!("`{c}`"))
                .unwrap_or_else(|| "`yanluo check .`".to_string());
            if hydrated {
                let cov = d
                    .coverage_percent
                    .map(|p| format!("{p}%"))
                    .unwrap_or_else(|| "—".to_string());
                let _ = writeln!(
                    out,
                    "| {label} | {} | {} | {} | {} | {cov} | {fast_cmd} |",
                    d.pages.len(),
                    d.api_routes.len(),
                    d.ui_components.len(),
                    d.stories.len(),
                );
            } else {
                let _ = writeln!(
                    out,
                    "| {label} | {} | {} | {} | {} | {fast_cmd} |",
                    d.pages.len(),
                    d.api_routes.len(),
                    d.ui_components.len(),
                    d.stories.len(),
                );
            }
        }
        out.push('\n');
    }

    // Formal Invariants
    if !map.invariants.is_empty() {
        out.push_str("## System Invariants (Do Not Violate)\n\n");
        for inv in &map.invariants {
            let within = inv
                .within_ms
                .map(|ms| format!(" (within {ms}ms)"))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "- `[{}]` **{}**: `{}`{within} (`{}`)",
                inv.kind, inv.state, inv.expression, inv.location
            );
        }
        out.push('\n');
    }

    // Change Impact Rules
    if !map.impact_rules.is_empty() {
        out.push_str("## Change Impact Rules\n\n");
        out.push_str("| Changed Path | Verification Command |\n|---|---|\n");
        for r in &map.impact_rules {
            let _ = writeln!(out, "| `{}` | `{}` |", r.pattern, r.command);
        }
        out.push('\n');
    }

    // Compact Stories Index
    if !map.stories.is_empty() {
        out.push_str("## Co-Located Stories (`@story`)\n\n");
        let hydrated = map.status.is_some();
        if hydrated {
            out.push_str("| ID | Domain | Target | Role | Cleanup | Status | Command |\n|---|---|---|---|---|---|---|\n");
        } else {
            out.push_str("| ID | Domain | Target | Role | Cleanup | Command |\n|---|---|---|---|---|---|\n");
        }
        for s in &map.stories {
            let cl = if s.has_cleanup { "yes" } else { "no" };
            if hydrated {
                let st = s.status.as_deref().unwrap_or("unchecked");
                let _ = writeln!(
                    out,
                    "| `{}` | {} | `{}` | `{}` | {cl} | `{st}` | `{}` |",
                    s.id, s.domain, s.target, s.role, s.verify_command
                );
            } else {
                let _ = writeln!(
                    out,
                    "| `{}` | {} | `{}` | `{}` | {cl} | `{}` |",
                    s.id, s.domain, s.target, s.role, s.verify_command
                );
            }
        }
        out.push('\n');
    }

    // Compact Contracts Index (APIs, Logic, UI)
    if !map.apis.is_empty() || !map.logic_modules.is_empty() || !map.ui_contracts.is_empty() {
        out.push_str("## Contract Surface\n\n");
        if !map.apis.is_empty() {
            let preview: Vec<String> = map
                .apis
                .iter()
                .take(15)
                .map(|a| {
                    let flags = match (a.requires_auth, a.has_http_contract) {
                        (true, true) => " [auth, @http]",
                        (true, false) => " [auth]",
                        (false, true) => " [@http]",
                        (false, false) => "",
                    };
                    format!("`{} {}`{flags}", a.methods.join("/"), a.route)
                })
                .collect();
            let extra = if map.apis.len() > 15 {
                format!(" (+{} more in `--format json`)", map.apis.len() - 15)
            } else {
                String::new()
            };
            let _ = writeln!(out, "- **APIs ({}):** {}{extra}", map.apis.len(), preview.join(", "));
        }
        if !map.logic_modules.is_empty() {
            let mods = map
                .logic_modules
                .iter()
                .map(|m| format!("`{}` ({} `@case`)", m.module_path, m.case_count))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(out, "- **Logic (`@case`):** {mods}");
        }
        if !map.ui_contracts.is_empty() {
            let comps = map
                .ui_contracts
                .iter()
                .map(|u| format!("`{}` (`{}`)", u.component, u.module_path))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(out, "- **UI Contracts (`@ui.action`):** {comps}");
        }
        if !map.public_env_vars.is_empty() {
            let envs = map
                .public_env_vars
                .iter()
                .map(|e| format!("`{}`", e.name))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(out, "- **Public / Feature Env:** {envs}");
        }
        out.push('\n');
    }

    // Hydrated Status & Gaps (only when --with-status)
    if let Some(st) = &map.status {
        out.push_str("## Latest Verification Status\n\n");
        let overall = if st.overall_passed { "PASS" } else { "FAIL" };
        let cov_str = st
            .coverage_percent
            .map(|p| format!(" · **Coverage:** {p}%"))
            .unwrap_or_default();
        let blame_str = st
            .primary_blame
            .as_deref()
            .map(|b| format!(" · **Primary Blame:** `{b}`"))
            .unwrap_or_default();
        let _ = writeln!(out, "- **Overall:** `{overall}`{blame_str}{cov_str}");
        if let Some(ref log_path) = st.failures_log {
            let _ = writeln!(out, "- **Triage Log:** `{log_path}`");
        }
        if !st.failures.is_empty() {
            out.push_str("\n### Active Failures\n\n");
            for f in st.failures.iter().take(10) {
                let repro = f
                    .repro_command
                    .as_deref()
                    .map(|c| format!(" · Repro: `{c}`"))
                    .unwrap_or_default();
                let _ = writeln!(
                    out,
                    "- `[{}]` **{}** (`{}`): {}{repro}",
                    f.blame, f.title, f.target, f.detail
                );
            }
        }
        if !st.top_gaps.is_empty() {
            out.push_str("\n### Top Coverage Gaps\n\n");
            for g in &st.top_gaps {
                let _ = writeln!(
                    out,
                    "- `[{}]` **{}** ({}) — {} (`{}`)",
                    g.priority, g.domain, g.category, g.title, g.path
                );
            }
        }
        out.push('\n');
    }

    out
}

/// Inserts or updates a generated Markdown block between `<!-- yanluo:map:start -->` and
/// `<!-- yanluo:map:end -->` in `target_path`, preserving all surrounding content.
pub fn inject_markdown_into_file(target_path: &Path, markdown: &str) -> Result<(), EngineError> {
    let wrapped = format!(
        "{MAP_MARKER_START}\n{}\n{MAP_MARKER_END}",
        markdown.trim_end()
    );

    if !target_path.exists() {
        if let Some(parent) = target_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        std::fs::write(target_path, format!("{wrapped}\n"))?;
        return Ok(());
    }

    let existing = std::fs::read_to_string(target_path)?;
    let start_pos = existing.find(MAP_MARKER_START);
    let end_pos = existing.find(MAP_MARKER_END);

    let updated = match (start_pos, end_pos) {
        (Some(s), Some(e)) if s < e => {
            let before = &existing[..s];
            let after = &existing[e + MAP_MARKER_END.len()..];
            format!("{before}{wrapped}{after}")
        }
        (None, None) => {
            if existing.trim().is_empty() {
                format!("{wrapped}\n")
            } else {
                format!("{}\n\n{wrapped}\n", existing.trim_end())
            }
        }
        _ => {
            return Err(EngineError::Driver(format!(
                "Malformed map markers in {}: expected `{MAP_MARKER_START}` before `{MAP_MARKER_END}`",
                target_path.display()
            )));
        }
    };

    std::fs::write(target_path, updated)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn static_map_is_deterministic_and_excludes_secrets_and_status() {
        let mut spec = yanluo_ir::ProjectSpec {
            project_name: "acme".into(),
            root_dir: "/tmp/machine-specific-path".into(),
            types: BTreeMap::new(),
            states: vec![yanluo_ir::StateContract {
                name: "Session".into(),
                doc: None,
                fields: vec![],
                invariants: vec![yanluo_ir::InvariantRule {
                    kind: InvariantKind::Always,
                    expression: "route == \"/dashboard\" => user != null".into(),
                    within_ms: None,
                    location: yanluo_ir::SourceLocation {
                        file: "src/auth.ts".into(),
                        line: 12,
                        col: 1,
                    },
                }],
                location: yanluo_ir::SourceLocation {
                    file: "src/auth.ts".into(),
                    line: 10,
                    col: 1,
                },
            }],
            functions: vec![],
            ui_components: vec![],
            pages: vec![yanluo_ir::PageRoute {
                route: "/tasks".into(),
                file_path: "src/main.rs".into(),
                component_name: None,
                imported_components: vec![],
                dynamic_imports: vec![],
                dynamic_params: vec![],
                is_async_rsc: false,
                is_client: false,
            }],
            stylesheets: vec![],
            api_routes: vec![yanluo_ir::ApiRouteSpec {
                route: "/api/tasks".into(),
                file_path: "src/main.rs".into(),
                methods: vec!["GET".into(), "POST".into()],
                observed_statuses: vec![200, 201],
                observed_error_codes: vec![],
                observed_json_keys: vec![],
                requires_auth: true,
                has_rate_limit: false,
                uses_validation: false,
                method_schemas: vec![],
                location: yanluo_ir::SourceLocation {
                    file: "src/main.rs".into(),
                    line: 1,
                    col: 1,
                },
            }],
            http_contracts: vec![],
            env_vars: vec![
                yanluo_ir::EnvVarSpec {
                    name: "FEATURE_DARK_MODE".into(),
                    is_public: false,
                    is_feature_flag: true,
                    is_secret: false,
                    default_value: Some("true".into()),
                    used_in: vec!["src/app.ts".into()],
                },
                yanluo_ir::EnvVarSpec {
                    name: "STRIPE_SECRET_KEY".into(),
                    is_public: false,
                    is_feature_flag: false,
                    is_secret: true,
                    default_value: None,
                    used_in: vec!["src/billing.ts".into()],
                },
            ],
            stories: vec![],
            logic_cases: vec![],
            runtime: None,
            skipped_files: vec![],
        };
        let state_a = FullCheckResult {
            manifest: crate::manifest::build_manifest(&spec),
            model_report: yanluo_model_checker::check_project(&spec),
            snapshot: yanluo_ir::ContractSnapshot::from_spec(&spec),
            snapshot_diff: None,
            config: yanluo_ir::YanluoProjectConfig::default(),
            active_env: BTreeMap::new(),
            spec: spec.clone(),
            driver_report: None,
            logic_report: None,
            story_report: None,
            api_report: None,
            http_report: None,
            browser_report: None,
            external_report: None,
            coverage: Some(crate::coverage::compute_coverage(&spec, None, None, None, None, None)),
            overall_passed: true,
            primary_blame: None,
        };
        spec.root_dir = "C:/different/host/path".into();
        let mut state_b = state_a.clone();
        state_b.spec = spec;

        let map_a = build_codebase_map(&state_a, &MapOptions::default());
        let map_b = build_codebase_map(&state_b, &MapOptions::default());
        assert_eq!(map_a, map_b, "static map must be host-path independent");
        assert_eq!(map_a.mode, "static");
        assert!(map_a.status.is_none());
        assert_eq!(map_a.public_env_vars.len(), 1);
        assert_eq!(map_a.public_env_vars[0].name, "FEATURE_DARK_MODE");

        let json_a = generate_machine_json(&map_a);
        assert!(!json_a.contains("STRIPE_SECRET_KEY"));
        assert!(!json_a.contains("machine-specific-path"));

        let md = generate_agent_markdown(&map_a);
        assert!(md.contains("Codebase Map — `acme`"));
        assert!(md.contains("route == \"/dashboard\" => user != null"));
        assert!(md.contains("**Tasks**"));
        assert!(!md.contains("Latest Verification Status"));

        // Hydrated mode populates status and top gaps
        let hydrated = build_codebase_map(
            &state_a,
            &MapOptions {
                with_status: true,
                max_gaps: 5,
                snapshot_present: true,
            },
        );
        assert_eq!(hydrated.mode, "hydrated");
        assert!(hydrated.status.is_some());
        assert_eq!(
            hydrated.commands.check_snapshot.as_deref(),
            Some("yanluo check . --snapshot")
        );
        let md_h = generate_agent_markdown(&hydrated);
        assert!(md_h.contains("## Latest Verification Status"));
    }

    #[test]
    fn inject_markdown_creates_appends_updates_idempotently_and_rejects_malformed() {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let file = std::env::temp_dir().join(format!("yanluo_map_inject_{ts}.md"));

        // 1. Append to existing user-authored file
        std::fs::write(&file, "# Team Rules\n\nKeep PRs small.\n").unwrap();
        inject_markdown_into_file(&file, "# Map v1\n").unwrap();
        let after_first = std::fs::read_to_string(&file).unwrap();
        assert!(after_first.contains("# Team Rules"));
        assert!(after_first.contains("# Map v1"));
        assert!(after_first.contains(MAP_MARKER_START));
        assert!(after_first.contains(MAP_MARKER_END));

        // 2. Replace cleanly in-place without losing surrounding text
        let with_footer = format!("{after_first}\n## Footer\nKeep this.\n");
        std::fs::write(&file, with_footer).unwrap();
        inject_markdown_into_file(&file, "# Map v2\n").unwrap();
        let after_second = std::fs::read_to_string(&file).unwrap();
        assert!(after_second.contains("# Team Rules"));
        assert!(after_second.contains("# Map v2"));
        assert!(!after_second.contains("# Map v1"));
        assert!(after_second.contains("## Footer\nKeep this."));

        // 3. Reject malformed markers
        std::fs::write(&file, format!("Header\n{MAP_MARKER_START}\nNo end marker")).unwrap();
        assert!(inject_markdown_into_file(&file, "# Map v3").is_err());

        let _ = std::fs::remove_file(&file);
    }
}
