//! Every Android (method, path) must be an agent route. iOS is the spec the
//! app was aligned to; this test fails when a screen calls a path the agent
//! does not serve.

use std::path::PathBuf;

#[test]
fn android_calls_match_agent_routes() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repo = root.parent().expect("repo root");
    let server = std::fs::read_to_string(root.join("src/server.rs")).expect("server.rs");
    let mut routes = Vec::new();
    for line in server.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("(&Method::") else {
            continue;
        };
        let Some((method, after)) = rest.split_once(',') else {
            continue;
        };
        let Some(start) = after.find('"') else {
            continue;
        };
        let after = &after[start + 1..];
        let Some(end) = after.find('"') else { continue };
        routes.push((method.trim().to_ascii_uppercase(), after[..end].to_string()));
    }
    assert!(routes.len() > 100, "parsed only {} routes", routes.len());

    let android = repo.join("mobile/android/OpenU60/app/src/main/java");
    let mut calls = Vec::new();
    visit(&android, &mut calls);
    assert!(!calls.is_empty(), "found no Android API calls");

    let mut mismatches = Vec::new();
    for (method, path, file) in &calls {
        if matches(method, path, &routes) {
            continue;
        }
        mismatches.push(format!("{method} {path} ({file})"));
    }
    mismatches.sort();
    mismatches.dedup();
    assert!(
        mismatches.is_empty(),
        "{} Android calls match no agent route:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}

fn matches(method: &str, path: &str, routes: &[(String, String)]) -> bool {
    let pattern: Vec<&str> = path.split('/').collect();
    routes.iter().any(|(route_method, route_path)| {
        if route_method != method {
            return false;
        }
        if !path.contains('$') {
            return route_path == path;
        }
        let route_parts: Vec<&str> = route_path.split('/').collect();
        if route_parts.len() != pattern.len() {
            return false;
        }
        pattern
            .iter()
            .zip(route_parts.iter())
            .all(|(want, got)| want.starts_with('$') || want == got)
    })
}

fn visit(dir: &std::path::Path, calls: &mut Vec<(String, String, String)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            visit(&path, calls);
            continue;
        }
        if path.extension().and_then(|ext| ext.to_str()) != Some("kt") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let file = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_string();
        for (needle, method) in [
            ("getJSONArray(\"", "GET"),
            ("getJSON(\"", "GET"),
            ("postJSON(\"", "POST"),
            ("putJSON(\"", "PUT"),
            ("deleteJSON(\"", "DELETE"),
        ] {
            let mut rest = text.as_str();
            while let Some(index) = rest.find(needle) {
                rest = &rest[index + needle.len()..];
                let Some(end) = rest.find('"') else { break };
                let api = &rest[..end];
                if api.starts_with("/api/") {
                    calls.push((method.to_string(), api.to_string(), file.clone()));
                }
                rest = &rest[end..];
            }
        }
    }
}
