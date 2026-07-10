use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("yaml error: {0}")]
    Yaml(#[from] serde_yaml::Error),
    #[error("jimfile not found (looked for .jim/Jimfile.yaml and Jimfile.yaml)")]
    NotFound,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Jimfile {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub generators: IndexMap<String, GeneratorConfig>,
    #[serde(default)]
    pub tasks: IndexMap<String, TaskConfig>,
    #[serde(default)]
    pub discovery: DiscoveryConfig,
    #[serde(default)]
    pub plugins: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratorConfig {
    /// Single-file generator (legacy / shorthand).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stub: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    /// Explicit multi-file outputs for this generator.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<GeneratorFile>,
    /// Also run these named generators (composition).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub includes: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub after: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratorFile {
    pub stub: String,
    pub output: String,
}

impl GeneratorConfig {
    pub fn single(stub: impl Into<String>, output: impl Into<String>) -> Self {
        Self {
            stub: Some(stub.into()),
            output: Some(output.into()),
            files: Vec::new(),
            includes: Vec::new(),
            after: Vec::new(),
        }
    }

    /// Files defined directly on this generator (not includes).
    pub fn direct_files(&self) -> Result<Vec<GeneratorFile>, String> {
        if !self.files.is_empty() {
            return Ok(self.files.clone());
        }
        match (&self.stub, &self.output) {
            (Some(stub), Some(output)) => Ok(vec![GeneratorFile {
                stub: stub.clone(),
                output: output.clone(),
            }]),
            (None, None) if !self.includes.is_empty() => Ok(Vec::new()),
            _ => Err("generator needs `stub`+`output`, `files:`, and/or `includes:`".into()),
        }
    }

    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if let Ok(files) = self.direct_files() {
            match files.as_slice() {
                [] => {}
                [one] => parts.push(format!("{} → {}", one.stub, one.output)),
                many => parts.push(format!("{} files", many.len())),
            }
        }
        if !self.includes.is_empty() {
            parts.push(format!("includes: {}", self.includes.join(", ")));
        }
        if parts.is_empty() {
            "(empty)".into()
        } else {
            parts.join(" · ")
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TaskConfig {
    Steps(Vec<TaskStep>),
    Detailed {
        #[serde(default)]
        parallel: bool,
        steps: Vec<TaskStep>,
    },
}

impl TaskConfig {
    pub fn steps(&self) -> &[TaskStep] {
        match self {
            TaskConfig::Steps(steps) => steps,
            TaskConfig::Detailed { steps, .. } => steps,
        }
    }

    pub fn parallel(&self) -> bool {
        match self {
            TaskConfig::Steps(_) => false,
            TaskConfig::Detailed { parallel, .. } => *parallel,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TaskStep {
    Command(String),
    Detailed {
        run: String,
        #[serde(default)]
        dir: Option<String>,
        #[serde(default)]
        env: IndexMap<String, String>,
    },
}

impl TaskStep {
    pub fn command(&self) -> &str {
        match self {
            TaskStep::Command(cmd) => cmd,
            TaskStep::Detailed { run, .. } => run,
        }
    }

    pub fn dir(&self) -> Option<&str> {
        match self {
            TaskStep::Command(_) => None,
            TaskStep::Detailed { dir, .. } => dir.as_deref(),
        }
    }

    pub fn env(&self) -> IndexMap<String, String> {
        match self {
            TaskStep::Command(_) => IndexMap::new(),
            TaskStep::Detailed { env, .. } => env.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DiscoveryConfig {
    #[serde(default)]
    pub tests: IndexMap<String, DiscoveryOverride>,
    #[serde(default)]
    pub formatting: IndexMap<String, DiscoveryOverride>,
    #[serde(default)]
    pub lint: IndexMap<String, DiscoveryOverride>,
    #[serde(default)]
    pub build: IndexMap<String, DiscoveryOverride>,
    #[serde(default)]
    pub docker: DiscoveryToggle,
    #[serde(default)]
    pub migrations: DiscoveryToggle,
    #[serde(default)]
    pub backend: DiscoveryToggle,
    #[serde(default)]
    pub frontend: DiscoveryToggle,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DiscoveryOverride {
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub command: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DiscoveryToggle {
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub command: Option<String>,
}

impl DiscoveryToggle {
    pub fn is_enabled(&self) -> bool {
        self.enabled.unwrap_or(true)
    }
}

#[derive(Debug, Clone)]
pub struct LoadedConfig {
    pub root: PathBuf,
    pub path: PathBuf,
    pub file: Jimfile,
}

pub fn find_jimfile(start: &Path) -> Option<PathBuf> {
    let mut current = start.to_path_buf();
    loop {
        let nested = current.join(".jim").join("Jimfile.yaml");
        if nested.is_file() {
            return Some(nested);
        }
        let root = current.join("Jimfile.yaml");
        if root.is_file() {
            return Some(root);
        }
        if !current.pop() {
            break;
        }
    }
    None
}

pub fn project_root_from_jimfile(jimfile: &Path) -> PathBuf {
    let parent = jimfile.parent().unwrap_or_else(|| Path::new("."));
    if parent.file_name().and_then(|s| s.to_str()) == Some(".jim") {
        parent
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf()
    } else {
        parent.to_path_buf()
    }
}

pub fn load_from(start: &Path) -> Result<LoadedConfig, ConfigError> {
    let path = find_jimfile(start).ok_or(ConfigError::NotFound)?;
    let root = project_root_from_jimfile(&path);
    let contents = fs::read_to_string(&path)?;
    let mut file: Jimfile = serde_yaml::from_str(&contents)?;
    merge_defaults(&mut file);
    Ok(LoadedConfig { root, path, file })
}

pub fn load_or_defaults(start: &Path) -> LoadedConfig {
    match load_from(start) {
        Ok(loaded) => loaded,
        Err(_) => LoadedConfig {
            root: start.to_path_buf(),
            path: start.join(".jim").join("Jimfile.yaml"),
            file: default_jimfile(),
        },
    }
}

pub fn default_jimfile() -> Jimfile {
    let mut file = Jimfile::default();
    merge_defaults(&mut file);
    file
}

pub fn merge_defaults(file: &mut Jimfile) {
    let defaults = builtin_generators();
    for (name, generator) in defaults {
        file.generators.entry(name).or_insert(generator);
    }
}

fn builtin_generators() -> IndexMap<String, GeneratorConfig> {
    let mut map = IndexMap::new();
    let builtins = [
        (
            "model",
            ".jim/stubs/model.stub",
            "src/models/{{ Name | snake }}.rs",
        ),
        (
            "controller",
            ".jim/stubs/controller.stub",
            "src/controllers/{{ Name | snake }}.rs",
        ),
        (
            "repository",
            ".jim/stubs/repository.stub",
            "src/repositories/{{ Name | snake }}.rs",
        ),
        (
            "service",
            ".jim/stubs/service.stub",
            "src/services/{{ Name | snake }}.rs",
        ),
        (
            "event",
            ".jim/stubs/event.stub",
            "src/events/{{ Name | snake }}.rs",
        ),
        (
            "test",
            ".jim/stubs/test.stub",
            "tests/{{ Name | snake }}_test.rs",
        ),
        (
            "migration",
            ".jim/stubs/migration.stub",
            "migrations/{{ Name }}.sql",
        ),
    ];
    for (name, stub, output) in builtins {
        map.insert(name.to_string(), GeneratorConfig::single(stub, output));
    }
    map
}

pub fn write_jimfile(path: &Path, file: &Jimfile) -> Result<(), ConfigError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let yaml = serde_yaml::to_string(file)?;
    fs::write(path, yaml)?;
    Ok(())
}

pub fn jim_dir(root: &Path) -> PathBuf {
    root.join(".jim")
}

pub fn stubs_dir(root: &Path) -> PathBuf {
    jim_dir(root).join("stubs")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn parses_generators_and_tasks() {
        let yaml = r#"
name: demo
generators:
  resource:
    stub: .jim/stubs/resource.stub
    output: "internal/resources/{{ Name | snake }}.go"
tasks:
  start:
    - docker compose up -d
discovery:
  tests:
    go:
      command: gotestsum ./...
"#;
        let file: Jimfile = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(file.name.as_deref(), Some("demo"));
        assert!(file.generators.contains_key("resource"));
        assert_eq!(file.tasks.get("start").unwrap().steps().len(), 1);
        assert_eq!(
            file.discovery.tests.get("go").unwrap().command.as_deref(),
            Some("gotestsum ./...")
        );
    }

    #[test]
    fn parses_composite_generator() {
        let yaml = r#"
generators:
  resource:
    includes:
      - model
      - controller
    files:
      - stub: .jim/stubs/resource.stub
        output: "internal/resources/{{ Name | snake }}.go"
"#;
        let file: Jimfile = serde_yaml::from_str(yaml).unwrap();
        let resource = file.generators.get("resource").unwrap();
        assert_eq!(resource.includes, vec!["model", "controller"]);
        assert_eq!(resource.files.len(), 1);
        assert!(resource.summary().contains("includes"));
    }

    #[test]
    fn finds_nested_jimfile() {
        let dir = std::env::temp_dir().join(format!("jim-config-test-{}", std::process::id()));
        let jim = dir.join(".jim");
        std::fs::create_dir_all(&jim).unwrap();
        let path = jim.join("Jimfile.yaml");
        let mut f = std::fs::File::create(&path).unwrap();
        writeln!(f, "name: tmp").unwrap();
        let found = find_jimfile(&dir).unwrap();
        assert_eq!(found, path);
        assert_eq!(project_root_from_jimfile(&found), dir);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
