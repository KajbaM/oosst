//! Third-party licences and the SBOM (distribution-packaging, NFR-INST-007).
//! Works offline: the Rust crates come from `cargo metadata` (the normal
//! dependencies of `oosst-station` and `oosst-wasm`, so test and build
//! tools are not listed), and the web packages from the production entries
//! of `web/package-lock.json` with the licence of each installed
//! `node_modules/<name>/package.json`.
//!
//! - `cargo xtask licenses` writes `THIRD_PARTY_LICENSES.txt`.
//! - `cargo xtask sbom` writes `dist/oosst.cdx.json` (CycloneDX 1.5).

use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Component {
    pub ecosystem: &'static str,
    pub name: String,
    pub version: String,
    pub license: String,
}

/// The crates that the shipped binaries link: the normal-dependency closure
/// of the roots in a `cargo metadata` document, without the workspace crates.
pub fn rust_components(metadata: &Value, roots: &[&str]) -> Vec<Component> {
    let packages: BTreeMap<&str, &Value> = metadata["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|package| Some((package["id"].as_str()?, package)))
        .collect();
    let workspace: BTreeSet<&str> = metadata["workspace_members"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let nodes: BTreeMap<&str, &Value> = metadata["resolve"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|node| Some((node["id"].as_str()?, node)))
        .collect();
    let mut stack: Vec<&str> = packages
        .iter()
        .filter(|(_, package)| roots.contains(&package["name"].as_str().unwrap_or_default()))
        .map(|(id, _)| *id)
        .collect();
    let mut seen = BTreeSet::new();
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        for dep in nodes
            .get(id)
            .and_then(|node| node["deps"].as_array())
            .into_iter()
            .flatten()
        {
            let normal = dep["dep_kinds"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|kind| kind["kind"].is_null());
            if normal {
                if let Some(child) = dep["pkg"].as_str() {
                    stack.push(child);
                }
            }
        }
    }
    let mut out: Vec<Component> = seen
        .into_iter()
        .filter(|id| !workspace.contains(id))
        .filter_map(|id| packages.get(id))
        .map(|package| Component {
            ecosystem: "cargo",
            name: package["name"].as_str().unwrap_or_default().to_owned(),
            version: package["version"].as_str().unwrap_or_default().to_owned(),
            license: package["license"].as_str().unwrap_or("UNKNOWN").to_owned(),
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The production packages of a package-lock document; `license_of` gives
/// the licence of an installed package path (`node_modules/x`).
pub fn npm_components(lock: &Value, license_of: impl Fn(&str) -> Option<String>) -> Vec<Component> {
    let mut out: Vec<Component> = lock["packages"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(path, entry)| {
            !path.is_empty()
                && !entry["dev"].as_bool().unwrap_or(false)
                && !entry["devOptional"].as_bool().unwrap_or(false)
        })
        .map(|(path, entry)| Component {
            ecosystem: "npm",
            name: path
                .rsplit("node_modules/")
                .next()
                .unwrap_or(path)
                .to_owned(),
            version: entry["version"].as_str().unwrap_or_default().to_owned(),
            license: entry["license"]
                .as_str()
                .map(str::to_owned)
                .or_else(|| license_of(path))
                .unwrap_or_else(|| "UNKNOWN".to_owned()),
        })
        .collect();
    out.sort();
    out
}

fn components(root: &Path) -> Result<Vec<Component>, String> {
    let output = Command::new("cargo")
        .current_dir(root)
        .args(["metadata", "--format-version", "1", "--locked"])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let metadata: Value = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    let mut all = rust_components(&metadata, &["oosst-station", "oosst-wasm"]);
    let lock: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("web/package-lock.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    all.extend(npm_components(&lock, |path| {
        let text =
            std::fs::read_to_string(root.join("web").join(path).join("package.json")).ok()?;
        let value: Value = serde_json::from_str(&text).ok()?;
        value["license"].as_str().map(str::to_owned)
    }));
    Ok(all)
}

pub fn licenses(root: &Path) -> Result<(), String> {
    let all = components(root)?;
    let unknown: Vec<String> = all
        .iter()
        .filter(|item| item.license == "UNKNOWN")
        .map(|item| format!("{} {}", item.name, item.version))
        .collect();
    let mut text = String::from(
        "OOSST third-party components\n\
         ============================\n\n\
         OOSST is licensed under AGPL-3.0-or-later. The release binaries include\n\
         the components below, under their own licences (SPDX expressions).\n\
         Generated by `cargo xtask licenses`; do not edit by hand.\n\n",
    );
    for ecosystem in ["cargo", "npm"] {
        text.push_str(if ecosystem == "cargo" {
            "Rust crates\n-----------\n"
        } else {
            "\nWeb packages\n------------\n"
        });
        for item in all.iter().filter(|item| item.ecosystem == ecosystem) {
            text.push_str(&format!(
                "{} {} — {}\n",
                item.name, item.version, item.license
            ));
        }
    }
    std::fs::write(root.join("THIRD_PARTY_LICENSES.txt"), text).map_err(|e| e.to_string())?;
    eprintln!(
        "xtask licenses: {} components in THIRD_PARTY_LICENSES.txt",
        all.len()
    );
    if unknown.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "components without a licence: {}",
            unknown.join(", ")
        ))
    }
}

/// The `allow` list of the `[licenses]` section of `deny.toml`. The web
/// packages use the same list as the Rust crates (NFR-SEC-005).
pub fn allowed_licenses(deny_toml: &str) -> BTreeSet<String> {
    let section = deny_toml
        .split("\n[licenses]")
        .nth(1)
        .unwrap_or_default()
        .split("\n[")
        .next()
        .unwrap_or_default();
    let list = section
        .split("allow = [")
        .nth(1)
        .and_then(|rest| rest.split(']').next())
        .unwrap_or_default();
    list.lines()
        .map(|line| line.split('#').next().unwrap_or_default())
        .flat_map(|line| line.split(','))
        .map(|item| item.trim().trim_matches('"').to_owned())
        .filter(|item| !item.is_empty())
        .collect()
}

/// True when an SPDX expression is allowed: one `OR` alternative has only
/// allowed licences (each `AND` part, with its `WITH` exception).
pub fn license_allowed(expression: &str, allowed: &BTreeSet<String>) -> bool {
    let clean = expression.replace(['(', ')'], " ");
    clean.split(" OR ").any(|alternative| {
        alternative.split(" AND ").all(|part| {
            allowed.contains(
                part.split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .as_str(),
            )
        })
    })
}

/// `cargo xtask web` gate (NFR-SEC-005): each production web package has a
/// licence of the `deny.toml` allow list. `cargo deny check` does the same
/// for the Rust crates.
pub fn web_licenses_check(root: &Path) -> Result<(), String> {
    let allowed = allowed_licenses(
        &std::fs::read_to_string(root.join("deny.toml")).map_err(|e| e.to_string())?,
    );
    if allowed.is_empty() {
        return Err("deny.toml has no [licenses] allow list".to_owned());
    }
    let lock: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("web/package-lock.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let packages = npm_components(&lock, |path| {
        let text =
            std::fs::read_to_string(root.join("web").join(path).join("package.json")).ok()?;
        let value: Value = serde_json::from_str(&text).ok()?;
        value["license"].as_str().map(str::to_owned)
    });
    let refused: Vec<String> = packages
        .iter()
        .filter(|item| !license_allowed(&item.license, &allowed))
        .map(|item| format!("{} {} ({})", item.name, item.version, item.license))
        .collect();
    if refused.is_empty() {
        eprintln!(
            "xtask web licences: {} production web packages, all allowed",
            packages.len()
        );
        Ok(())
    } else {
        Err(format!(
            "web packages with a licence outside the deny.toml allow list: {}",
            refused.join(", ")
        ))
    }
}

/// A CycloneDX 1.5 document of the components.
pub fn sbom_document(version: &str, all: &[Component]) -> Value {
    let items: Vec<Value> = all
        .iter()
        .map(|item| {
            let purl = format!(
                "pkg:{}/{}@{}",
                item.ecosystem,
                item.name.replace('@', "%40"),
                item.version
            );
            json!({
                "type": "library",
                "bom-ref": purl,
                "name": item.name,
                "version": item.version,
                "purl": purl,
                "licenses": [{"expression": item.license}],
            })
        })
        .collect();
    json!({
        "bomFormat": "CycloneDX",
        "specVersion": "1.5",
        "version": 1,
        "metadata": {
            "component": {
                "type": "application",
                "bom-ref": format!("pkg:generic/oosst@{version}"),
                "name": "oosst",
                "version": version,
                "licenses": [{"expression": "AGPL-3.0-or-later"}],
            }
        },
        "components": items,
    })
}

pub fn sbom(root: &Path) -> Result<(), String> {
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).map_err(|e| e.to_string())?;
    let version = crate::release::workspace_version(&manifest).ok_or("no workspace version")?;
    let document = sbom_document(&version, &components(root)?);
    std::fs::create_dir_all(root.join("dist")).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(&document).map_err(|e| e.to_string())?;
    std::fs::write(root.join("dist/oosst.cdx.json"), text + "\n").map_err(|e| e.to_string())?;
    eprintln!("xtask sbom: dist/oosst.cdx.json");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nfr_inst_007_rust_closure_skips_dev_dependencies_and_workspace() {
        let metadata = json!({
            "workspace_members": ["ws"],
            "packages": [
                {"id": "ws", "name": "oosst-station", "version": "1.0.0", "license": "AGPL-3.0-or-later"},
                {"id": "a", "name": "alpha", "version": "1.2.0", "license": "MIT"},
                {"id": "b", "name": "beta", "version": "0.3.0", "license": "Apache-2.0"},
                {"id": "t", "name": "testonly", "version": "9.0.0", "license": "MIT"}
            ],
            "resolve": {"nodes": [
                {"id": "ws", "deps": [
                    {"pkg": "a", "dep_kinds": [{"kind": null}]},
                    {"pkg": "t", "dep_kinds": [{"kind": "dev"}]}
                ]},
                {"id": "a", "deps": [{"pkg": "b", "dep_kinds": [{"kind": null}]}]},
                {"id": "b", "deps": []},
                {"id": "t", "deps": []}
            ]}
        });
        let names: Vec<String> = rust_components(&metadata, &["oosst-station"])
            .into_iter()
            .map(|c| c.name)
            .collect();
        assert_eq!(names, vec!["alpha", "beta"]);
    }

    #[test]
    fn nfr_sec_005_web_licences_use_the_deny_allow_list() {
        let deny = "[advisories]\nallow = [\"X\"]\n\n[licenses]\nversion = 2\nallow = [\n    \"MIT\",\n    \"Apache-2.0\", # note\n    \"Apache-2.0 WITH LLVM-exception\",\n]\n\n[bans]\n";
        let allowed = allowed_licenses(deny);
        assert_eq!(allowed.len(), 3, "{allowed:?}");
        assert!(license_allowed("MIT", &allowed));
        assert!(license_allowed("(MIT OR GPL-3.0)", &allowed));
        assert!(license_allowed("MIT AND Apache-2.0", &allowed));
        assert!(license_allowed("Apache-2.0 WITH LLVM-exception", &allowed));
        assert!(!license_allowed("GPL-3.0", &allowed));
        assert!(!license_allowed("MIT AND GPL-3.0", &allowed));
        assert!(!license_allowed("UNKNOWN", &allowed));
        assert!(!allowed.contains("X"), "only the [licenses] section counts");
    }

    #[test]
    fn nfr_sec_005_repository_web_packages_pass() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        if root.join("web/node_modules").is_dir() {
            web_licenses_check(&root).expect("web licences");
        }
    }

    #[test]
    fn nfr_inst_007_npm_production_packages_and_sbom() {
        let lock = json!({"packages": {
            "": {"name": "web"},
            "node_modules/react": {"version": "18.3.1"},
            "node_modules/vite": {"version": "6.0.0", "dev": true}
        }});
        let found = npm_components(&lock, |_| Some("MIT".to_owned()));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].license, "MIT");
        let sbom = sbom_document("1.0.0", &found);
        assert_eq!(sbom["specVersion"], "1.5");
        assert_eq!(sbom["components"][0]["purl"], "pkg:npm/react@18.3.1");
    }
}
