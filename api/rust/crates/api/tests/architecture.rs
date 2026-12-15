//! Architecture gate. Cargo enforces the crate edges; this gate states the rules, names the violations, and proves each
//! rule fires on a planted violation. The real-tree test runs the same checks on the workspace.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

/// Infrastructure crates that the core (kit, domain, application, errcode, bus, testkit) may never depend on.
const INFRA_EXACT: &[&str] = &[
    "sqlx",
    "axum",
    "hyper",
    "tower",
    "async-graphql",
    "async-graphql-axum",
    "tokio-postgres",
    "reqwest",
    "tonic",
    "rmcp",
    "tracing-opentelemetry",
    "jsonwebtoken",
];
const INFRA_PREFIX: &[&str] = &["opentelemetry"];
const CORE: &[&str] = &["kit", "domain", "application", "errcode", "bus", "testkit"];
const ADAPTER_PRIMARY: &[&str] = &["graphql", "mcp", "server"];

/// Allowed normal and build dependencies of each workspace crate. `api` (the composition root) may depend on all.
const EDGES: &[(&str, &[&str])] = &[
    ("kit", &[]),
    ("domain", &["kit"]),
    ("application", &["kit", "domain"]),
    ("errcode", &["kit", "domain", "application"]),
    ("bus", &["kit"]),
    ("auth", &["kit"]),
    ("testkit", &["kit", "domain", "application"]),
    ("storage", &["kit", "domain", "application"]),
    ("graphql", &["kit", "application", "errcode"]),
    ("mcp", &["kit", "application", "errcode"]),
    (
        "server",
        &["kit", "application", "errcode", "graphql", "mcp", "auth", "telemetry"],
    ),
    ("telemetry", &["kit", "errcode"]),
];

const FORBIDDEN_FOLDERS: &[&str] = &[
    "models",
    "controllers",
    "services",
    "usecases",
    "utils",
    "helpers",
    "common",
];
const CLOCK_AND_IDS: &[&str] = &[
    "SystemTime::now",
    "Instant::now",
    "Utc::now",
    "OffsetDateTime::now_utc",
    "Uuid::new_v4",
];
const NOT_USE_CASES: &[&str] = &["testing", "tests"];

fn is_infra(name: &str) -> bool {
    INFRA_EXACT.contains(&name) || INFRA_PREFIX.iter().any(|prefix| name.starts_with(prefix))
}

/// Whether `package` may not depend on `dependency` at all.
fn forbidden_dependency(package: &str, dependency: &str) -> bool {
    if CORE.contains(&package) {
        return is_infra(dependency);
    }
    if package == "auth" {
        return is_infra(dependency) && dependency != "jsonwebtoken";
    }
    if ADAPTER_PRIMARY.contains(&package) {
        return dependency == "sqlx";
    }
    false
}

fn is_gerund(name: &str) -> bool {
    name.len() > 3 && name.ends_with("ing") && name.bytes().all(|byte| byte.is_ascii_lowercase())
}

/// Checks the `cargo metadata --no-deps` document: infrastructure in the core, and the workspace edges.
fn check_dependencies(metadata: &Value) -> Vec<String> {
    let packages = metadata["packages"].as_array().cloned().unwrap_or_default();
    let members: Vec<&str> = packages.iter().filter_map(|pkg| pkg["name"].as_str()).collect();
    let mut violations = Vec::new();
    for pkg in &packages {
        let name = pkg["name"].as_str().unwrap_or_default();
        if name == "api" {
            continue;
        }
        let Some((_, allowed)) = EDGES.iter().find(|(crate_name, _)| *crate_name == name) else {
            violations.push(format!(
                "{name}: not in the allowed-edges table; add it to EDGES in tests/architecture.rs"
            ));
            continue;
        };
        for dep in pkg["dependencies"].as_array().into_iter().flatten() {
            let dep_name = dep["name"].as_str().unwrap_or_default();
            if forbidden_dependency(name, dep_name) {
                violations.push(format!("{name} must not depend on infrastructure crate {dep_name}"));
            }
            let is_dev = dep["kind"].as_str() == Some("dev");
            if members.contains(&dep_name) && !is_dev && !allowed.contains(&dep_name) {
                violations.push(format!(
                    "{name} must not depend on {dep_name}: the dependency direction forbids it"
                ));
            }
        }
    }
    violations
}

/// A use-case module must not import another use case.
fn check_use_case_isolation(file: &str, text: &str, other_use_cases: &[&str]) -> Vec<String> {
    other_use_cases
        .iter()
        .filter(|other| text.contains(&format!("crate::{other}")))
        .map(|other| format!("{file} imports use case {other}: use cases share through domain/ or kit/ only"))
        .collect()
}

/// Time and ids are injected: domain and kit never read the clock or make random ids.
fn check_pure_source(file: &str, text: &str) -> Vec<String> {
    CLOCK_AND_IDS
        .iter()
        .filter(|call| text.contains(*call))
        .map(|call| format!("{file} calls {call}: inject the clock or the id generator instead"))
        .collect()
}

/// Storage may read through the finding read ports only.
fn check_storage_source(file: &str, text: &str) -> Vec<String> {
    text.match_indices("application::")
        .filter_map(|(index, _)| {
            let rest = &text[index + "application::".len()..];
            let module: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            (module != "finding")
                .then(|| format!("{file} uses application::{module}: storage may only use application::finding"))
        })
        .collect()
}

fn check_folder_names(dirs: &[String]) -> Vec<String> {
    dirs.iter()
        .filter(|dir| FORBIDDEN_FOLDERS.contains(&dir.rsplit('/').next().unwrap_or_default()))
        .map(|dir| format!("{dir}/ is a forbidden folder name: group by use case (a gerund) or by layer"))
        .collect()
}

fn check_gerund_modules(names: &[String]) -> Vec<String> {
    names
        .iter()
        .filter(|name| !NOT_USE_CASES.contains(&name.as_str()) && !is_gerund(name))
        .map(|name| format!("application/{name}/ is not a gerund: use case modules are named like creating/"))
        .collect()
}

fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .flat_map(|entry| {
            let path = entry.path();
            if path.is_dir() {
                rust_files(&path)
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                vec![path]
            } else {
                Vec::new()
            }
        })
        .collect()
}

fn sub_dirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect()
}

fn dir_names_below(dir: &Path, prefix: &str) -> Vec<String> {
    let mut names = Vec::new();
    for sub in sub_dirs(dir) {
        let name = sub.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_owned();
        let relative = format!("{prefix}{name}");
        names.push(relative.clone());
        names.extend(dir_names_below(&sub, &format!("{relative}/")));
    }
    names
}

fn check_sources(root: &Path) -> Vec<String> {
    let crates = root.join("crates");
    let mut violations = check_folder_names(
        &sub_dirs(&crates)
            .iter()
            .flat_map(|krate| dir_names_below(&krate.join("src"), ""))
            .collect::<Vec<_>>(),
    );

    let application = crates.join("application/src");
    let use_cases: Vec<String> = sub_dirs(&application)
        .iter()
        .filter_map(|dir| dir.file_name()?.to_str().map(str::to_owned))
        .collect();
    violations.extend(check_gerund_modules(&use_cases));
    let use_case_names: Vec<&str> = use_cases
        .iter()
        .map(String::as_str)
        .filter(|name| !NOT_USE_CASES.contains(name))
        .collect();
    for use_case in &use_case_names {
        let others: Vec<&str> = use_case_names
            .iter()
            .copied()
            .filter(|other| other != use_case)
            .collect();
        for file in rust_files(&application.join(use_case)) {
            let text = fs::read_to_string(&file).unwrap_or_default();
            violations.extend(check_use_case_isolation(&file.display().to_string(), &text, &others));
        }
    }

    for krate in ["domain", "kit"] {
        for file in rust_files(&crates.join(krate).join("src")) {
            let text = fs::read_to_string(&file).unwrap_or_default();
            violations.extend(check_pure_source(&file.display().to_string(), &text));
        }
    }

    for file in rust_files(&crates.join("storage/src")) {
        let text = fs::read_to_string(&file).unwrap_or_default();
        violations.extend(check_storage_source(&file.display().to_string(), &text));
    }
    violations
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn cargo_metadata(root: &Path) -> Value {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let output = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(root)
        .output()
        .expect("cargo metadata runs");
    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("metadata is JSON")
}

fn package(name: &str, deps: &[(&str, &str)]) -> Value {
    let dependencies: Vec<Value> = deps
        .iter()
        .map(|(dep, kind)| json!({ "name": dep, "kind": if kind.is_empty() { Value::Null } else { json!(kind) } }))
        .collect();
    json!({ "name": name, "dependencies": dependencies })
}

fn metadata(packages: Vec<Value>) -> Value {
    json!({ "packages": Value::Array(packages) })
}

fn clean_graph() -> Value {
    metadata(vec![
        package("kit", &[("async-trait", "")]),
        package("domain", &[("kit", ""), ("uuid", "")]),
        package("application", &[("kit", ""), ("domain", ""), ("testkit", "dev")]),
        package("testkit", &[("kit", ""), ("domain", ""), ("application", "")]),
        package("errcode", &[("kit", ""), ("domain", ""), ("application", "")]),
        package("bus", &[("kit", ""), ("tokio", "dev")]),
        package("auth", &[("kit", ""), ("jsonwebtoken", "")]),
        package("api", &[("sqlx", ""), ("application", "")]),
    ])
}

#[test]
fn a_clean_graph_passes_the_dependency_rules() {
    assert_eq!(check_dependencies(&clean_graph()), Vec::<String>::new());
}

#[test]
fn the_core_may_not_depend_on_infrastructure() {
    let graph = metadata(vec![package("domain", &[("kit", ""), ("sqlx", "")])]);
    let violations = check_dependencies(&graph);
    assert!(
        violations
            .iter()
            .any(|v| v.contains("domain must not depend on infrastructure crate sqlx")),
        "{violations:?}"
    );
}

#[test]
fn the_core_may_not_depend_on_opentelemetry_even_in_dev_dependencies() {
    let graph = metadata(vec![package("kit", &[("opentelemetry_sdk", "dev")])]);
    assert!(!check_dependencies(&graph).is_empty());
}

#[test]
fn auth_may_use_only_the_token_library() {
    assert!(check_dependencies(&metadata(vec![package("auth", &[("jsonwebtoken", "")])])).is_empty());
    let violations = check_dependencies(&metadata(vec![package("auth", &[("sqlx", "")])]));
    assert!(
        violations
            .iter()
            .any(|v| v.contains("auth must not depend on infrastructure crate sqlx"))
    );
}

#[test]
fn an_edge_outside_the_allowed_direction_is_refused() {
    let graph = metadata(vec![
        package("domain", &[("application", "")]),
        package("application", &[]),
    ]);
    let violations = check_dependencies(&graph);
    assert!(
        violations
            .iter()
            .any(|v| v.contains("domain must not depend on application")),
        "{violations:?}"
    );
}

#[test]
fn a_test_only_edge_is_not_a_production_edge() {
    let graph = metadata(vec![
        package("application", &[("testkit", "dev")]),
        package("testkit", &[]),
    ]);
    assert!(check_dependencies(&graph).is_empty());
}

#[test]
fn an_adapter_may_not_reach_storage_or_sqlx() {
    let graph = metadata(vec![
        package("graphql", &[("application", ""), ("storage", "")]),
        package("storage", &[("application", "")]),
        package("application", &[]),
    ]);
    assert!(
        check_dependencies(&graph)
            .iter()
            .any(|v| v.contains("graphql must not depend on storage"))
    );
    assert!(
        check_dependencies(&metadata(vec![package("mcp", &[("sqlx", "")])]))
            .iter()
            .any(|v| v.contains("sqlx"))
    );
}

#[test]
fn a_crate_missing_from_the_allowed_table_is_refused() {
    let violations = check_dependencies(&metadata(vec![package("widgets", &[])]));
    assert!(
        violations
            .iter()
            .any(|v| v.contains("widgets: not in the allowed-edges table"))
    );
}

#[test]
fn a_use_case_may_not_import_another_use_case() {
    let violations = check_use_case_isolation("creating/mod.rs", "use crate::finding::CourseById;", &["finding"]);
    assert_eq!(violations.len(), 1);
    assert!(check_use_case_isolation("creating/mod.rs", "use domain::Course;", &["finding"]).is_empty());
}

#[test]
fn domain_and_kit_may_not_read_the_clock_or_make_random_ids() {
    assert!(!check_pure_source("domain/x.rs", "let now = SystemTime::now();").is_empty());
    assert!(!check_pure_source("kit/x.rs", "let id = Uuid::new_v4();").is_empty());
    assert!(check_pure_source("domain/x.rs", "let at = self.clock.now();").is_empty());
}

#[test]
fn storage_may_use_only_the_finding_read_ports() {
    assert!(!check_storage_source("storage/x.rs", "use application::creating::CreateCourseCommand;").is_empty());
    assert!(check_storage_source("storage/x.rs", "use application::finding::CourseReader;").is_empty());
}

#[test]
fn forbidden_folder_names_are_refused_at_any_depth() {
    let violations = check_folder_names(&["domain/utils".to_owned(), "application/creating".to_owned()]);
    assert_eq!(violations.len(), 1);
    assert!(violations[0].starts_with("domain/utils/"));
}

#[test]
fn application_modules_must_be_gerunds_except_test_folders() {
    let violations = check_gerund_modules(&["creating".into(), "finder".into(), "testing".into()]);
    assert_eq!(violations.len(), 1);
    assert!(violations[0].contains("finder"));
}

#[test]
fn the_real_workspace_obeys_the_architecture() {
    let root = workspace_root();
    let mut violations = check_dependencies(&cargo_metadata(&root));
    violations.extend(check_sources(&root));
    assert!(
        violations.is_empty(),
        "architecture violations:\n{}",
        violations.join("\n")
    );
}
