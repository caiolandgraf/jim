use anyhow::{Context, Result, bail};
use jim_config::GeneratorConfig;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Command;
use thiserror::Error;
use which::which;

#[derive(Debug, Error)]
pub enum PluginError {
    #[error("plugin `{0}` not found on PATH (expected executable `jim-{0}`)")]
    NotFound(String),
    #[error("plugin `{name}` manifest failed: {details}")]
    Manifest { name: String, details: String },
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginManifest {
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub generators: Vec<PluginGenerator>,
    #[serde(default)]
    pub commands: Vec<PluginCommand>,
    #[serde(default)]
    pub discovery: Vec<PluginDiscovery>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginGenerator {
    pub name: String,
    pub stub: String,
    pub output: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginCommand {
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginDiscovery {
    pub kind: String,
    pub command: String,
}

#[derive(Debug, Clone)]
pub struct LoadedPlugin {
    pub binary: PathBuf,
    pub manifest: PluginManifest,
}

pub fn plugin_binary_name(name: &str) -> String {
    if name.starts_with("jim-") {
        name.to_string()
    } else {
        format!("jim-{name}")
    }
}

pub fn resolve_plugin(name: &str) -> Result<PathBuf, PluginError> {
    let bin = plugin_binary_name(name);
    which(&bin).map_err(|_| PluginError::NotFound(name.trim_start_matches("jim-").to_string()))
}

pub fn load_manifest(name: &str) -> Result<LoadedPlugin, PluginError> {
    let binary = resolve_plugin(name)?;
    let output = Command::new(&binary).arg("jim-plugin-manifest").output()?;

    if !output.status.success() {
        return Err(PluginError::Manifest {
            name: name.to_string(),
            details: String::from_utf8_lossy(&output.stderr).to_string(),
        });
    }

    let manifest: PluginManifest = serde_json::from_slice(&output.stdout)?;
    Ok(LoadedPlugin { binary, manifest })
}

pub fn load_plugins(names: &[String]) -> Vec<LoadedPlugin> {
    let mut loaded = Vec::new();
    for name in names {
        match load_manifest(name) {
            Ok(plugin) => loaded.push(plugin),
            Err(err) => jim_ui::warn(format!("skipping plugin `{name}`: {err}")),
        }
    }
    loaded
}

pub fn install_plugin(name: &str) -> Result<()> {
    let bin = plugin_binary_name(name);
    if which(&bin).is_ok() {
        jim_ui::info(format!("plugin `{name}` already available as `{bin}`"));
        return Ok(());
    }

    jim_ui::run_step(format!("cargo install {bin}"));
    let status = Command::new("cargo")
        .args(["install", &bin])
        .status()
        .with_context(|| format!("spawn cargo install {bin}"))?;

    if status.success() {
        jim_ui::done(format!("installed `{bin}`"));
        Ok(())
    } else {
        bail!(
            "could not install `{bin}` via cargo. Place an executable named `{bin}` on PATH, \
             or publish/install the plugin crate manually."
        );
    }
}

pub fn list_available(names: &[String]) -> Vec<(String, Result<LoadedPlugin, String>)> {
    names
        .iter()
        .map(|name| {
            let result = load_manifest(name).map_err(|e| e.to_string());
            (name.clone(), result)
        })
        .collect()
}

pub fn generators_from_plugins(plugins: &[LoadedPlugin]) -> Vec<(String, GeneratorConfig)> {
    let mut out = Vec::new();
    for plugin in plugins {
        for generator in &plugin.manifest.generators {
            out.push((
                generator.name.clone(),
                GeneratorConfig::single(generator.stub.clone(), generator.output.clone()),
            ));
        }
    }
    out
}

pub fn remove_plugin_note(name: &str) -> String {
    format!(
        "Jim does not uninstall binaries. Remove `{}` from PATH and drop `{name}` from Jimfile plugins.",
        plugin_binary_name(name)
    )
}
