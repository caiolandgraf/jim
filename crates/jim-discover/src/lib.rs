use jim_cache::{self, CachedHit, DiscoveryCache};
use jim_config::{DiscoveryConfig, DiscoveryOverride, DiscoveryToggle};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use thiserror::Error;

const JIM_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Error)]
pub enum DiscoverError {
    #[error(transparent)]
    Cache(#[from] jim_cache::CacheError),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiscoveryHit {
    pub kind: String,
    pub command: String,
    pub source: String,
    pub confidence: u8,
}

#[derive(Debug, Clone)]
pub struct DiscoveryResult {
    pub hits: Vec<DiscoveryHit>,
    pub from_cache: bool,
}

pub fn discover(
    root: &Path,
    config: &DiscoveryConfig,
    use_cache: bool,
) -> Result<DiscoveryResult, DiscoverError> {
    let fingerprint_paths = fingerprint_inputs(root);
    let path_refs: Vec<&Path> = fingerprint_paths.iter().map(PathBuf::as_path).collect();
    let fingerprint = jim_cache::fingerprint(&path_refs)?;

    if use_cache
        && let Some(cache) = jim_cache::load_discovery(root)?
        && cache.fingerprint == fingerprint
        && cache.jim_version == JIM_VERSION
    {
        let hits = cache
            .hits
            .into_iter()
            .map(|h| DiscoveryHit {
                kind: h.kind,
                command: h.command,
                source: h.source,
                confidence: 100,
            })
            .collect();
        return Ok(DiscoveryResult {
            hits,
            from_cache: true,
        });
    }

    let mut hits = Vec::new();
    detect_stack(root, config, &mut hits);
    detect_docker(root, config, &mut hits);
    detect_migrations(root, config, &mut hits);
    detect_backend(root, config, &mut hits);
    detect_frontend(root, config, &mut hits);

    let cache = DiscoveryCache {
        jim_version: JIM_VERSION.to_string(),
        fingerprint,
        hits: hits
            .iter()
            .map(|h| CachedHit {
                kind: h.kind.clone(),
                command: h.command.clone(),
                source: h.source.clone(),
            })
            .collect(),
    };
    let _ = jim_cache::save_discovery(root, &cache);

    Ok(DiscoveryResult {
        hits,
        from_cache: false,
    })
}

fn fingerprint_inputs(root: &Path) -> Vec<PathBuf> {
    [
        "Cargo.toml",
        "go.mod",
        "package.json",
        "pnpm-lock.yaml",
        "yarn.lock",
        "package-lock.json",
        "pyproject.toml",
        "pytest.ini",
        "compose.yaml",
        "compose.yml",
        "docker-compose.yml",
        "docker-compose.yaml",
        ".jim/Jimfile.yaml",
        "Jimfile.yaml",
    ]
    .into_iter()
    .map(|p| root.join(p))
    .collect()
}

fn detect_stack(root: &Path, config: &DiscoveryConfig, hits: &mut Vec<DiscoveryHit>) {
    if root.join("Cargo.toml").is_file() {
        push_lang(
            hits,
            "rust",
            "tests",
            "cargo test",
            "Cargo.toml",
            config.tests.get("rust"),
        );
        push_lang(
            hits,
            "rust",
            "formatting",
            "cargo fmt",
            "Cargo.toml",
            config.formatting.get("rust"),
        );
        push_lang(
            hits,
            "rust",
            "lint",
            "cargo clippy -- -D warnings",
            "Cargo.toml",
            config.lint.get("rust"),
        );
        push_lang(
            hits,
            "rust",
            "build",
            "cargo build",
            "Cargo.toml",
            config.build.get("rust"),
        );
    }

    if root.join("go.mod").is_file() {
        push_lang(
            hits,
            "go",
            "tests",
            "go test ./...",
            "go.mod",
            config.tests.get("go"),
        );
        push_lang(
            hits,
            "go",
            "formatting",
            "gofmt -w .",
            "go.mod",
            config.formatting.get("go"),
        );
        push_lang(
            hits,
            "go",
            "lint",
            "golangci-lint run",
            "go.mod",
            config.lint.get("go"),
        );
        push_lang(
            hits,
            "go",
            "build",
            "go build ./...",
            "go.mod",
            config.build.get("go"),
        );
    }

    if root.join("package.json").is_file() {
        let runner = node_runner(root);
        push_lang(
            hits,
            "node",
            "tests",
            &format!("{runner} test"),
            "package.json",
            config.tests.get("node"),
        );
        push_lang(
            hits,
            "node",
            "formatting",
            "npx prettier --write .",
            "package.json",
            config.formatting.get("node"),
        );
        push_lang(
            hits,
            "node",
            "lint",
            &format!("{runner} run lint"),
            "package.json",
            config.lint.get("node"),
        );
        push_lang(
            hits,
            "node",
            "build",
            &format!("{runner} run build"),
            "package.json",
            config.build.get("node"),
        );
    }

    if root.join("pyproject.toml").is_file() || root.join("pytest.ini").is_file() {
        push_lang(
            hits,
            "python",
            "tests",
            "pytest",
            "pyproject.toml/pytest.ini",
            config.tests.get("python"),
        );
        push_lang(
            hits,
            "python",
            "formatting",
            "black .",
            "pyproject.toml",
            config.formatting.get("python"),
        );
        push_lang(
            hits,
            "python",
            "lint",
            "ruff check .",
            "pyproject.toml",
            config.lint.get("python"),
        );
        push_lang(
            hits,
            "python",
            "build",
            "python -m build",
            "pyproject.toml",
            config.build.get("python"),
        );
    }
}

fn node_runner(root: &Path) -> &'static str {
    if root.join("pnpm-lock.yaml").is_file() {
        "pnpm"
    } else if root.join("yarn.lock").is_file() {
        "yarn"
    } else {
        "npm"
    }
}

fn push_lang(
    hits: &mut Vec<DiscoveryHit>,
    lang: &str,
    area: &str,
    default_cmd: &str,
    source: &str,
    override_cfg: Option<&DiscoveryOverride>,
) {
    if let Some(cfg) = override_cfg {
        if cfg.enabled == Some(false) {
            return;
        }
        if let Some(cmd) = &cfg.command {
            hits.push(DiscoveryHit {
                kind: format!("{area}.{lang}"),
                command: cmd.clone(),
                source: format!("jimfile:{area}.{lang}"),
                confidence: 100,
            });
            return;
        }
    }
    hits.push(DiscoveryHit {
        kind: format!("{area}.{lang}"),
        command: default_cmd.to_string(),
        source: source.to_string(),
        confidence: 80,
    });
}

fn detect_docker(root: &Path, config: &DiscoveryConfig, hits: &mut Vec<DiscoveryHit>) {
    apply_toggle(hits, "docker", &config.docker, || {
        let has_compose = [
            "compose.yaml",
            "compose.yml",
            "docker-compose.yml",
            "docker-compose.yaml",
        ]
        .iter()
        .any(|f| root.join(f).is_file());
        if !has_compose {
            return None;
        }
        Some((
            "docker compose up -d".to_string(),
            "compose file".to_string(),
        ))
    });
}

fn detect_migrations(_root: &Path, config: &DiscoveryConfig, hits: &mut Vec<DiscoveryHit>) {
    // No built-in migrator — only surface migrations when the Jimfile sets a command.
    apply_toggle(hits, "migrations", &config.migrations, || None);
}

fn detect_backend(root: &Path, config: &DiscoveryConfig, hits: &mut Vec<DiscoveryHit>) {
    apply_toggle(hits, "backend", &config.backend, || {
        if root.join("Cargo.toml").is_file() {
            if which::which("cargo-watch").is_ok() {
                return Some(("cargo watch -x run".to_string(), "Cargo.toml".to_string()));
            }
            return Some(("cargo run".to_string(), "Cargo.toml".to_string()));
        }
        if root.join("go.mod").is_file() {
            if which::which("air").is_ok() {
                return Some(("air".to_string(), "go.mod".to_string()));
            }
            return Some(("go run .".to_string(), "go.mod".to_string()));
        }
        None
    });
}

fn detect_frontend(root: &Path, config: &DiscoveryConfig, hits: &mut Vec<DiscoveryHit>) {
    apply_toggle(hits, "frontend", &config.frontend, || {
        if !root.join("package.json").is_file() {
            return None;
        }
        let runner = node_runner(root);
        Some((format!("{runner} run dev"), "package.json".to_string()))
    });
}

fn apply_toggle<F>(hits: &mut Vec<DiscoveryHit>, kind: &str, toggle: &DiscoveryToggle, detect: F)
where
    F: FnOnce() -> Option<(String, String)>,
{
    if !toggle.is_enabled() {
        return;
    }
    if let Some(cmd) = &toggle.command {
        hits.push(DiscoveryHit {
            kind: kind.to_string(),
            command: cmd.clone(),
            source: format!("jimfile:{kind}"),
            confidence: 100,
        });
        return;
    }
    if let Some((command, source)) = detect() {
        hits.push(DiscoveryHit {
            kind: kind.to_string(),
            command,
            source,
            confidence: 80,
        });
    }
}

pub fn find_by_kind<'a>(hits: &'a [DiscoveryHit], kind: &str) -> Option<&'a DiscoveryHit> {
    hits.iter().find(|h| h.kind == kind)
}

pub fn find_area<'a>(hits: &'a [DiscoveryHit], area: &str) -> Vec<&'a DiscoveryHit> {
    hits.iter()
        .filter(|h| h.kind == area || h.kind.starts_with(&format!("{area}.")))
        .collect()
}

pub fn clear_cache(root: &Path) -> Result<(), DiscoverError> {
    Ok(jim_cache::clear(root)?)
}
