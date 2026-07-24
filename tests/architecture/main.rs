//! Structural enforcement of two rules that matter enough to check in
//! code, not just in review:
//!
//! 1. Layering: `domain` never imports a transport/infrastructure crate
//!    or reaches into `infrastructure`/`interfaces`/`app`; `application`
//!    never imports a transport/infrastructure crate directly or
//!    reaches into `infrastructure`/`interfaces` (it may only depend on
//!    `domain` and its own `ports::output` traits).
//! 2. The hard boundary: nothing in the wire contract or the decision
//!    domain carries a field that could be mistaken for a position size,
//!    leverage, or risk approval — those are the Trading Core's (Go)
//!    alone to decide.
//!
//! This is a source-text scan, not a real dependency-graph analysis —
//! weaker than (e.g.) Go's `go list -json` check, and could in principle
//! be defeated by a `use`-and-realias trick. It catches the mistakes
//! that actually happen in practice, which is what it's for. A line can
//! opt out of the layering check with a same-line or immediately-
//! preceding-line `arch-allow` comment marker; every use of that marker
//! in this codebase is expected to carry its own justification (see
//! `application::usecase::run_backtest` for the one existing case).

use std::fs;
use std::path::{Path, PathBuf};

fn crate_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn rust_files_under(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

/// Lines matching a forbidden pattern are ignored when the line itself,
/// or any contiguous run of comment lines immediately above it, contains
/// `arch-allow`.
fn find_violations(path: &Path, patterns: &[&str]) -> Vec<String> {
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let lines: Vec<&str> = content.lines().collect();
    let mut violations = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") {
            continue; // full-line comments never count, allowlisted or not
        }
        let mut allowed = line.contains("arch-allow");
        let mut look_back = i;
        while !allowed && look_back > 0 {
            look_back -= 1;
            let prev = lines[look_back].trim_start();
            if !prev.starts_with("//") {
                break;
            }
            if prev.contains("arch-allow") {
                allowed = true;
            }
        }
        if allowed {
            continue;
        }
        for pattern in patterns {
            if line.contains(pattern) {
                violations.push(format!(
                    "{}:{}: forbidden pattern '{}' in: {}",
                    path.display(),
                    i + 1,
                    pattern,
                    line.trim()
                ));
            }
        }
    }
    violations
}

const TRANSPORT_AND_INFRA_CRATES: &[&str] = &[
    "tokio::",
    "tonic::",
    "prost::",
    "async_nats::",
    "axum::",
    "sqlx::",
    "opentelemetry",
    "arrow::",
    "parquet::",
    "ort::",
];

#[test]
fn domain_never_imports_transport_or_infrastructure_crates() {
    let root = crate_root().join("src/domain");
    let mut violations = Vec::new();
    for file in rust_files_under(&root) {
        violations.extend(find_violations(&file, TRANSPORT_AND_INFRA_CRATES));
        violations.extend(find_violations(
            &file,
            &[
                "crate::infrastructure",
                "crate::interfaces",
                "crate::app::",
                "crate::config::",
            ],
        ));
    }
    assert!(
        violations.is_empty(),
        "domain layer purity violations:\n{}",
        violations.join("\n")
    );
}

#[test]
fn application_never_imports_transport_or_infrastructure_crates_directly() {
    let root = crate_root().join("src/application");
    let mut violations = Vec::new();
    for file in rust_files_under(&root) {
        violations.extend(find_violations(&file, TRANSPORT_AND_INFRA_CRATES));
        violations.extend(find_violations(
            &file,
            &["crate::infrastructure", "crate::interfaces"],
        ));
    }
    assert!(
        violations.is_empty(),
        "application layer purity violations:\n{}",
        violations.join("\n")
    );
}

#[test]
fn std_env_is_confined_to_the_config_module() {
    let root = crate_root().join("src");
    let mut violations = Vec::new();
    for file in rust_files_under(&root) {
        if file.starts_with(root.join("config")) {
            continue;
        }
        // `env!`/`option_env!` are compile-time macros reading Cargo
        // metadata, not `std::env` runtime access — not what this check
        // is for.
        violations.extend(find_violations(
            &file,
            &["std::env::var", "std::env::set_var", "std::env::remove_var"],
        ));
    }
    // Test modules build fixtures with env vars in a few places (e.g.
    // `config::mod`'s own `loads_without_any_config_files_present`);
    // those are inside `#[cfg(test)]` blocks in `src/config` itself, so
    // the `starts_with(root.join("config"))` skip above already excludes
    // them. Anything left over here is a real, non-test violation.
    assert!(
        violations.is_empty(),
        "std::env access outside src/config:\n{}",
        violations.join("\n")
    );
}

const FORBIDDEN_EXECUTION_FIELD_SUBSTRINGS: &[&str] = &[
    "position_size",
    "leverage",
    "risk_approved",
    "risk_approval",
    "order_size",
    "approved_size",
    "final_size",
    "execute_order",
    "place_order",
    "risk_limit",
];

#[test]
fn the_proto_contract_never_carries_a_position_sizing_or_execution_field() {
    let proto_dir = crate_root().join("proto");
    let mut violations = Vec::new();
    let mut stack = vec![proto_dir];
    let mut proto_files = Vec::new();
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|e| e.to_str()) == Some("proto") {
                proto_files.push(path);
            }
        }
    }
    for file in proto_files {
        violations.extend(find_violations(&file, FORBIDDEN_EXECUTION_FIELD_SUBSTRINGS));
    }
    assert!(
        violations.is_empty(),
        "proto contract carries a forbidden execution/sizing field:\n{}",
        violations.join("\n")
    );
}

#[test]
fn the_decision_domain_never_carries_a_position_sizing_or_execution_field() {
    let root = crate_root().join("src/domain/decision");
    let mut violations = Vec::new();
    for file in rust_files_under(&root) {
        violations.extend(find_violations(&file, FORBIDDEN_EXECUTION_FIELD_SUBSTRINGS));
    }
    assert!(
        violations.is_empty(),
        "domain::decision carries a forbidden execution/sizing field:\n{}",
        violations.join("\n")
    );
}

#[test]
fn no_broker_or_exchange_sdk_is_referenced_anywhere_in_the_crate() {
    // A denylist of common exchange/broker SDK crate name fragments —
    // this crate must structurally be unable to reach an exchange.
    const FORBIDDEN_CRATE_FRAGMENTS: &[&str] =
        &["binance", "ccxt", "coinbase", "bybit", "okx", "kraken-sdk"];
    let cargo_toml = fs::read_to_string(crate_root().join("Cargo.toml")).unwrap_or_default();
    let mut violations = Vec::new();
    for fragment in FORBIDDEN_CRATE_FRAGMENTS {
        if cargo_toml.to_lowercase().contains(fragment) {
            violations.push(format!(
                "Cargo.toml references a forbidden exchange/broker SDK fragment '{fragment}'"
            ));
        }
    }
    assert!(violations.is_empty(), "{}", violations.join("\n"));
}
