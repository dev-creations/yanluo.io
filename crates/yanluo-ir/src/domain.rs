use crate::config::{matches_route_pattern, DomainRuleConfig};

pub const DEFAULT_DOMAIN: &str = "App / Other";
pub const DEFAULT_FEATURE: &str = "App";

/// Returns true when a domain/feature label is a generic placeholder rather than an explicit name.
pub fn is_generic_domain_label(label: &str) -> bool {
    let norm = label.trim().to_ascii_lowercase();
    norm.is_empty()
        || matches!(
            norm.as_str(),
            "general" | "app" | "app / other" | "other" | "default" | "misc"
        )
}

/// Returns true if `domain` is marked `critical: true` in `rules` (case-insensitive).
pub fn is_critical_domain(domain: &str, rules: &[DomainRuleConfig]) -> bool {
    let target = domain.trim();
    if target.is_empty() {
        return false;
    }
    rules
        .iter()
        .any(|r| r.critical && r.name.trim().eq_ignore_ascii_case(target))
}

/// Matches a relative file/module path (e.g. `src/components/billing/PlanCard.tsx`) against a glob/prefix pattern
/// (e.g. `src/billing/**`, `components/billing/*`, `app/Http/Controllers/OrderController.php`, or `src/billing`).
pub fn matches_path_pattern(path: &str, pattern: &str) -> bool {
    let norm = |s: &str| -> String {
        let mut t = s.replace('\\', "/").trim().to_ascii_lowercase();
        while let Some(rest) = t.strip_prefix("./") {
            t = rest.to_string();
        }
        t.trim_matches('/').to_string()
    };

    let pat = norm(pattern);
    if pat.is_empty() {
        return false;
    }
    if pat == "*" || pat == "**" {
        return true;
    }
    let p = norm(path);
    if p.is_empty() {
        return false;
    }
    if p == pat || p.starts_with(&format!("{pat}/")) {
        return true;
    }

    let p_segs: Vec<&str> = p.split('/').filter(|s| !s.is_empty()).collect();
    let pat_segs: Vec<&str> = pat.split('/').filter(|s| !s.is_empty()).collect();

    fn match_seg_wildcard(text: &str, pat: &str) -> bool {
        if pat == "*" {
            return true;
        }
        if !pat.contains('*') {
            return text == pat;
        }
        let parts: Vec<&str> = pat.split('*').collect();
        let mut cursor = 0usize;
        for (idx, part) in parts.iter().enumerate() {
            if part.is_empty() {
                continue;
            }
            if idx == 0 && !pat.starts_with('*') {
                if !text.starts_with(part) {
                    return false;
                }
                cursor = part.len();
            } else if idx == parts.len() - 1 && !pat.ends_with('*') {
                if cursor > text.len() || !text[cursor..].ends_with(part) {
                    return false;
                }
                cursor = text.len();
            } else if let Some(found) = text[cursor..].find(part) {
                cursor += found + part.len();
            } else {
                return false;
            }
        }
        true
    }

    fn match_segs(path: &[&str], pat: &[&str]) -> bool {
        if pat.is_empty() {
            return path.is_empty();
        }
        let head = pat[0];
        if head == "**" {
            if pat.len() == 1 {
                return true;
            }
            for skip in 0..=path.len() {
                if match_segs(&path[skip..], &pat[1..]) {
                    return true;
                }
            }
            return false;
        }
        if head == "*" && pat.len() == 1 {
            return !path.is_empty();
        }
        if path.is_empty() {
            return false;
        }
        if match_seg_wildcard(path[0], head) {
            return match_segs(&path[1..], &pat[1..]);
        }
        false
    }

    match_segs(&p_segs, &pat_segs)
}

/// Finds the first configured `DomainRuleConfig` matching `route` or `file_path`.
pub fn match_configured_domain<'a>(
    route: Option<&str>,
    file_path: Option<&str>,
    rules: &'a [DomainRuleConfig],
) -> Option<&'a DomainRuleConfig> {
    let route_clean = route.map(str::trim).filter(|s| !s.is_empty());
    let path_clean = file_path.map(str::trim).filter(|s| !s.is_empty());

    for rule in rules {
        let name = rule.name.trim();
        if name.is_empty() {
            continue;
        }
        if let Some(r) = route_clean {
            if rule.routes.iter().any(|pat| matches_route_pattern(r, pat)) {
                return Some(rule);
            }
        }
        if let Some(fp) = path_clean {
            if rule.paths.iter().any(|pat| matches_path_pattern(fp, pat)) {
                return Some(rule);
            }
        }
    }
    None
}

/// Resolves a project-agnostic domain name using a deterministic 3-tier strategy:
/// 1. Explicit `yanluo.config.json -> domains` rules (matching `route` or `file_path`).
/// 2. Explicit `@feature` annotation (when non-empty and not a generic placeholder).
/// 3. Generic route-segment or file-path derivation (no app-specific hardcoded keywords).
pub fn resolve_domain(
    route: Option<&str>,
    file_path: Option<&str>,
    explicit_feature: Option<&str>,
    rules: &[DomainRuleConfig],
) -> String {
    if let Some(rule) = match_configured_domain(route, file_path, rules) {
        return rule.name.trim().to_string();
    }

    if let Some(feat) = explicit_feature.map(str::trim).filter(|s| !is_generic_domain_label(s)) {
        return feat.to_string();
    }

    if let Some(r) = route.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(derived) = derive_from_route(r) {
            return derived;
        }
    }

    if let Some(fp) = file_path.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(derived) = derive_from_file_path(fp) {
            return derived;
        }
    }

    DEFAULT_DOMAIN.to_string()
}

/// Convenience helper for analyzers inferring a default `@feature` on stories that omit `@feature`.
/// Uses the exact same rules and generic segment derivation as `resolve_domain`, falling back to `"App"`.
pub fn infer_feature_from_route_or_path(
    target: &str,
    rel_path: &str,
    rules: &[DomainRuleConfig],
) -> String {
    let route = target.trim();
    let route_opt = if route.starts_with('/') {
        Some(route)
    } else {
        None
    };
    let res = resolve_domain(route_opt, Some(rel_path), None, rules);
    if res == DEFAULT_DOMAIN {
        if !route.is_empty() && !route.starts_with('/') {
            if let Some(stem) = clean_symbol_or_stem(route) {
                return humanize_segment(&stem);
            }
        }
        DEFAULT_FEATURE.to_string()
    } else {
        res
    }
}

fn is_dynamic_segment(seg: &str) -> bool {
    (seg.starts_with('[') && seg.ends_with(']'))
        || (seg.starts_with('{') && seg.ends_with('}'))
        || (seg.starts_with('<') && seg.ends_with('>'))
        || (seg.starts_with(':') && seg.len() > 1)
        || seg == "*"
        || seg == "**"
}

fn is_route_group(seg: &str) -> bool {
    seg.starts_with('(') && seg.ends_with(')') && seg.len() > 2
}

fn is_generic_route_group(inner_lower: &str) -> bool {
    matches!(
        inner_lower,
        "app"
            | "main"
            | "root"
            | "site"
            | "web"
            | "public"
            | "private"
            | "protected"
            | "authed"
            | "authenticated"
            | "unauthed"
            | "layout"
            | "withlayout"
            | "with-layout"
            | "nolayout"
            | "no-layout"
            | "marketing"
            | "default"
            | "pages"
            | "routes"
    )
}

fn is_locale_segment(seg: &str) -> bool {
    let lower = seg.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "en" | "de"
            | "fr"
            | "es"
            | "it"
            | "pt"
            | "nl"
            | "ja"
            | "ko"
            | "zh"
            | "ru"
            | "pl"
            | "sv"
            | "da"
            | "fi"
            | "no"
            | "nb"
            | "tr"
            | "ar"
            | "he"
            | "uk"
            | "cs"
            | "hu"
            | "ro"
            | "el"
            | "th"
            | "vi"
            | "id"
            | "ms"
            | "hi"
    ) {
        return true;
    }
    // BCP-47 short locale like `en-us`, `zh-cn`, `pt-br`
    if let Some((lang, region)) = lower.split_once('-') {
        return lang.len() == 2
            && region.len() == 2
            && lang.chars().all(|c| c.is_ascii_alphabetic())
            && region.chars().all(|c| c.is_ascii_alphabetic());
    }
    false
}

fn is_version_segment(seg: &str) -> bool {
    let lower = seg.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix('v') {
        !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit() || c == '.')
    } else {
        false
    }
}

fn is_api_wrapper_segment(seg: &str) -> bool {
    let lower = seg.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "api" | "rest" | "rpc" | "trpc" | "internal" | "public" | "external"
    ) || is_version_segment(&lower)
}

fn derive_from_route(route: &str) -> Option<String> {
    let no_query = route.split('?').next().unwrap_or(route).trim();
    if no_query.is_empty() {
        return None;
    }
    let normalized = no_query.replace('\\', "/");
    let raw_segs: Vec<&str> = normalized.split('/').filter(|s| !s.is_empty()).collect();

    if raw_segs.is_empty() {
        return Some("Home".to_string());
    }

    let mut route_group_fallback: Option<String> = None;
    let mut saw_api_wrapper = false;
    let mut concrete: Vec<&str> = Vec::new();

    for (idx, seg) in raw_segs.iter().enumerate() {
        if is_dynamic_segment(seg) {
            continue;
        }
        if is_route_group(seg) {
            let inner = &seg[1..seg.len() - 1];
            let inner_low = inner.to_ascii_lowercase();
            if route_group_fallback.is_none() && !is_generic_route_group(&inner_low) {
                route_group_fallback = Some(humanize_segment(inner));
            }
            continue;
        }
        if idx == 0 && is_locale_segment(seg) {
            continue;
        }
        if is_api_wrapper_segment(seg) {
            saw_api_wrapper = true;
            continue;
        }
        concrete.push(*seg);
    }

    if let Some(first) = concrete.first() {
        let stripped = strip_file_extension(first);
        if !stripped.is_empty() {
            return Some(humanize_segment(stripped));
        }
    }

    if let Some(grp) = route_group_fallback {
        return Some(grp);
    }

    if saw_api_wrapper {
        return Some("API".to_string());
    }

    // Route had only `/` or locale/dynamic root segments (e.g. `/[lang]`, `/en`)
    Some("Home".to_string())
}

fn is_generic_dir(seg: &str) -> bool {
    let lower = seg.to_ascii_lowercase();
    if lower.starts_with('_') || is_dynamic_segment(seg) || is_locale_segment(&lower) {
        return true;
    }
    if is_route_group(seg) {
        let inner = &lower[1..lower.len() - 1];
        return is_generic_route_group(inner);
    }
    if lower.ends_with("_web") || lower.ends_with("-web") {
        return true;
    }
    matches!(
        lower.as_str(),
        "src"
            | "app"
            | "apps"
            | "web"
            | "frontend"
            | "backend"
            | "server"
            | "client"
            | "pages"
            | "page"
            | "routes"
            | "route"
            | "api"
            | "apis"
            | "components"
            | "component"
            | "ui"
            | "lib"
            | "libs"
            | "utils"
            | "util"
            | "shared"
            | "common"
            | "core"
            | "modules"
            | "module"
            | "features"
            | "feature"
            | "domains"
            | "domain"
            | "services"
            | "service"
            | "controllers"
            | "controller"
            | "handlers"
            | "handler"
            | "views"
            | "view"
            | "live"
            | "http"
            | "internal"
            | "pkg"
            | "cmd"
            | "templates"
            | "layouts"
            | "hooks"
            | "context"
            | "store"
            | "stores"
            | "public"
            | "private"
            | "protected"
    ) || is_version_segment(&lower)
}

fn strip_file_extension(seg: &str) -> &str {
    let Some((stem, ext)) = seg.rsplit_once('.') else {
        return seg;
    };
    let ext_low = ext.to_ascii_lowercase();
    if matches!(
        ext_low.as_str(),
        "ts" | "tsx"
            | "js"
            | "jsx"
            | "mjs"
            | "cjs"
            | "rs"
            | "go"
            | "py"
            | "php"
            | "ex"
            | "exs"
            | "rb"
            | "vue"
            | "svelte"
            | "html"
            | "json"
    ) {
        stem
    } else {
        seg
    }
}

fn clean_symbol_or_stem(raw: &str) -> Option<String> {
    let stem = strip_file_extension(raw).trim();
    if stem.is_empty() {
        return None;
    }
    let lower = stem.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "page"
            | "route"
            | "routes"
            | "router"
            | "index"
            | "layout"
            | "loading"
            | "error"
            | "not-found"
            | "not_found"
            | "template"
            | "default"
            | "main"
            | "mod"
            | "lib"
            | "app"
            | "server"
            | "handler"
            | "handlers"
            | "controller"
            | "controllers"
            | "views"
            | "urls"
            | "web"
            | "api"
    ) {
        return None;
    }

    // Strip common architectural suffixes when a meaningful stem precedes them
    const SUFFIXES: &[&str] = &[
        "_controller",
        "-controller",
        "Controller",
        "_handler",
        "-handler",
        "Handler",
        "_service",
        "-service",
        "Service",
        "_router",
        "-router",
        "Router",
        "_routes",
        "-routes",
        "Routes",
        "_live",
        "-live",
        "Live",
        "_page",
        "-page",
        "Page",
        "_view",
        "-view",
        "View",
        "_form",
        "-form",
        "Form",
        "_modal",
        "-modal",
        "Modal",
        "_dialog",
        "-dialog",
        "Dialog",
        "_client",
        "-client",
        "Client",
        "_component",
        "-component",
        "Component",
    ];
    let mut trimmed = stem;
    for suf in SUFFIXES {
        if let Some(prefix) = trimmed.strip_suffix(suf) {
            if prefix.len() >= 2 {
                trimmed = prefix;
                break;
            }
        }
    }
    let trimmed = trimmed.trim_matches(|c| c == '_' || c == '-');
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn derive_from_file_path(file_path: &str) -> Option<String> {
    let normalized = file_path.replace('\\', "/");
    let segs: Vec<&str> = normalized
        .split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .collect();
    if segs.is_empty() {
        return None;
    }

    let (dirs, file) = if segs.len() > 1 {
        (&segs[..segs.len() - 1], segs[segs.len() - 1])
    } else {
        (&[][..], segs[0])
    };

    for dir in dirs {
        if is_generic_dir(dir) {
            continue;
        }
        let cleaned = if is_route_group(dir) {
            &dir[1..dir.len() - 1]
        } else {
            *dir
        };
        if !cleaned.is_empty() {
            return Some(humanize_segment(cleaned));
        }
    }

    clean_symbol_or_stem(file).map(|s| humanize_segment(&s))
}

/// Formats a route/path token (`user-settings`, `api_keys`, `PlanSelector`) into a clean display label.
pub fn humanize_segment(raw: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = raw.chars().collect();

    for (i, &ch) in chars.iter().enumerate() {
        if ch == '-' || ch == '_' || ch == '/' || ch == '.' || ch.is_whitespace() {
            if !cur.is_empty() {
                words.push(std::mem::take(&mut cur));
            }
            continue;
        }
        // Split camelCase / PascalCase boundaries (`PlanSelector` -> `Plan`, `Selector`; `OAuthClient` -> `OAuth`, `Client`)
        if ch.is_ascii_uppercase() && !cur.is_empty() {
            let prev_lower = chars
                .get(i.saturating_sub(1))
                .map(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                .unwrap_or(false);
            let next_lower = chars
                .get(i + 1)
                .map(|c| c.is_ascii_lowercase())
                .unwrap_or(false);
            if prev_lower || (next_lower && cur.chars().all(|c| c.is_ascii_uppercase()) && cur.len() > 1) {
                words.push(std::mem::take(&mut cur));
            }
        }
        cur.push(ch);
    }
    if !cur.is_empty() {
        words.push(cur);
    }

    words
        .into_iter()
        .map(|w| {
            let lower = w.to_ascii_lowercase();
            match lower.as_str() {
                "api" => "API".to_string(),
                "ui" => "UI".to_string(),
                "ux" => "UX".to_string(),
                "db" => "DB".to_string(),
                "id" => "ID".to_string(),
                "url" => "URL".to_string(),
                "http" => "HTTP".to_string(),
                "json" => "JSON".to_string(),
                "jwt" => "JWT".to_string(),
                "sso" => "SSO".to_string(),
                "oauth" => "OAuth".to_string(),
                "cli" => "CLI".to_string(),
                "sdk" => "SDK".to_string(),
                "seo" => "SEO".to_string(),
                "faq" => "FAQ".to_string(),
                "cms" => "CMS".to_string(),
                "crm" => "CRM".to_string(),
                "rbac" => "RBAC".to_string(),
                "pdf" => "PDF".to_string(),
                "csv" => "CSV".to_string(),
                "sql" => "SQL".to_string(),
                "graphql" => "GraphQL".to_string(),
                _ => {
                    let mut it = lower.chars();
                    match it.next() {
                        Some(first) => format!("{}{}", first.to_uppercase(), it.as_str()),
                        None => String::new(),
                    }
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_generic_routes_without_app_specific_hardcoding() {
        assert_eq!(resolve_domain(Some("/tasks"), None, None, &[]), "Tasks");
        assert_eq!(resolve_domain(Some("/api/tasks"), None, None, &[]), "Tasks");
        assert_eq!(resolve_domain(Some("/api/v1/monitors/[id]"), None, None, &[]), "Monitors");
        assert_eq!(resolve_domain(Some("/api/internal/crawler/jobs"), None, None, &[]), "Crawler");
        assert_eq!(resolve_domain(Some("/[lang]/orders/[orderId]"), None, None, &[]), "Orders");
        assert_eq!(resolve_domain(Some("/en/user-settings"), None, None, &[]), "User Settings");
        assert_eq!(resolve_domain(Some("/api/api_keys"), None, None, &[]), "API Keys");
        assert_eq!(resolve_domain(Some("/[lang]/(auth)/login"), None, None, &[]), "Login");
        assert_eq!(resolve_domain(Some("/"), None, None, &[]), "Home");
        assert_eq!(resolve_domain(Some("/[lang]"), None, None, &[]), "Home");
        assert_eq!(resolve_domain(Some("/en"), None, None, &[]), "Home");
        assert_eq!(resolve_domain(Some("/api/health"), None, None, &[]), "Health");
    }

    #[test]
    fn resolves_generic_file_paths_across_ecosystems() {
        assert_eq!(
            resolve_domain(None, Some("src/components/billing/PlanSelector.tsx"), None, &[]),
            "Billing"
        );
        assert_eq!(
            resolve_domain(None, Some("src/app/register/RegisterForm.tsx"), None, &[]),
            "Register"
        );
        assert_eq!(
            resolve_domain(None, Some("components/NewsletterForm.tsx"), None, &[]),
            "Newsletter"
        );
        assert_eq!(
            resolve_domain(None, Some("app/Http/Controllers/OrderController.php"), None, &[]),
            "Order"
        );
        assert_eq!(
            resolve_domain(None, Some("lib/demo_web/live/tasks_live.ex"), None, &[]),
            "Tasks"
        );
        assert_eq!(
            resolve_domain(None, Some("src/main.rs"), None, &[]),
            DEFAULT_DOMAIN
        );
    }

    #[test]
    fn honors_config_domains_and_explicit_feature_priority() {
        let rules = vec![
            DomainRuleConfig {
                name: "Auth".into(),
                routes: vec!["/login".into(), "/register".into(), "/api/auth/*".into()],
                paths: vec!["src/auth/**".into(), "components/auth/*".into()],
                critical: true,
            },
            DomainRuleConfig {
                name: "Billing".into(),
                routes: vec!["/pricing".into(), "/api/stripe/*".into()],
                paths: vec!["src/components/billing/**".into()],
                critical: false,
            },
        ];

        assert_eq!(resolve_domain(Some("/login"), None, None, &rules), "Auth");
        assert_eq!(
            resolve_domain(Some("/api/auth/sign-in/email"), None, None, &rules),
            "Auth"
        );
        assert_eq!(
            resolve_domain(None, Some("src/auth/session.ts"), None, &rules),
            "Auth"
        );
        assert_eq!(
            resolve_domain(Some("/pricing"), None, Some("Pricing"), &rules),
            "Billing"
        );
        assert!(is_critical_domain("Auth", &rules));
        assert!(!is_critical_domain("Billing", &rules));

        // Explicit @feature wins when no config rule matches
        assert_eq!(
            resolve_domain(Some("/checkout"), None, Some("Revenue Flow"), &rules),
            "Revenue Flow"
        );
        // Generic placeholders are ignored so fallback runs
        assert_eq!(
            resolve_domain(Some("/checkout"), None, Some("General"), &rules),
            "Checkout"
        );
    }

    #[test]
    fn matches_path_patterns_with_globs_and_prefixes() {
        assert!(matches_path_pattern("src/billing/checkout.ts", "src/billing/**"));
        assert!(matches_path_pattern("src/billing/sub/invoice.ts", "src/billing/**"));
        assert!(matches_path_pattern("src/billing/checkout.ts", "src/billing"));
        assert!(matches_path_pattern("components/auth/LoginForm.tsx", "components/auth/*"));
        assert!(!matches_path_pattern("components/orders/OrderForm.tsx", "components/auth/*"));
        assert!(matches_path_pattern("app/Http/Controllers/OrderController.php", "**/OrderController.php"));
    }
}
