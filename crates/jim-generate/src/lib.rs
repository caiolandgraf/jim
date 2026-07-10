use anyhow::{Context, Result, bail};
use indexmap::IndexMap;
use jim_config::{GeneratorConfig, GeneratorFile};
use jim_template::TemplateEngine;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum GenerateError {
    #[error("generator `{0}` not found — add it to Jimfile or install a plugin")]
    NotFound(String),
    #[error("stub not found: {0}")]
    StubMissing(PathBuf),
    #[error("output already exists: {0} (use --force)")]
    AlreadyExists(PathBuf),
    #[error("invalid generator `{name}`: {details}")]
    Invalid { name: String, details: String },
    #[error("cyclic generator includes involving `{0}`")]
    Cycle(String),
    #[error(transparent)]
    Template(#[from] jim_template::TemplateError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone)]
pub struct GenerateOptions {
    pub name: String,
    pub force: bool,
    pub dry_run: bool,
}

pub struct GeneratorEngine<'a> {
    pub root: &'a Path,
}

impl<'a> GeneratorEngine<'a> {
    pub fn generate(
        &self,
        generator_name: &str,
        config: &GeneratorConfig,
        opts: &GenerateOptions,
    ) -> Result<Vec<PathBuf>, GenerateError> {
        let mut registry = IndexMap::new();
        registry.insert(generator_name.to_string(), config.clone());
        self.generate_with_registry(generator_name, &registry, opts)
    }

    pub fn generate_with_registry(
        &self,
        generator_name: &str,
        registry: &IndexMap<String, GeneratorConfig>,
        opts: &GenerateOptions,
    ) -> Result<Vec<PathBuf>, GenerateError> {
        let files = resolve_files(generator_name, registry, &mut HashSet::new())?;
        if files.is_empty() {
            return Err(GenerateError::Invalid {
                name: generator_name.to_string(),
                details: "no files to generate".into(),
            });
        }

        jim_ui::page("INFO", format!("Generating `make:{generator_name}`"));

        let mut created = Vec::new();
        for (idx, file) in files.iter().enumerate() {
            let path = self.write_one(&format!("{generator_name}:{idx}"), file, opts)?;
            created.push(path);
        }

        jim_ui::blank();
        if opts.dry_run {
            jim_ui::banner(
                "DONE",
                format!(
                    "Dry-run `make:{generator_name}` — {} file(s)",
                    created.len()
                ),
            );
        } else {
            jim_ui::banner(
                "DONE",
                format!(
                    "Generated `make:{generator_name}` — {} file(s)",
                    created.len()
                ),
            );
        }
        jim_ui::blank();
        Ok(created)
    }

    fn write_one(
        &self,
        template_id: &str,
        file: &GeneratorFile,
        opts: &GenerateOptions,
    ) -> Result<PathBuf, GenerateError> {
        let stub_path = resolve_path(self.root, &file.stub);
        if !stub_path.is_file() {
            return Err(GenerateError::StubMissing(stub_path));
        }
        let stub = fs::read_to_string(&stub_path)?;

        let mut vars = HashMap::new();
        vars.insert("Name".to_string(), json!(opts.name));
        vars.insert("name".to_string(), json!(opts.name));

        let mut engine = TemplateEngine::new()?;
        let rendered = engine.render_str(&format!("stub:{template_id}"), &stub, &vars)?;
        let output_rel = engine.render_str(&format!("out:{template_id}"), &file.output, &vars)?;
        let output_path = resolve_path(self.root, &output_rel);

        if output_path.exists() && !opts.force {
            return Err(GenerateError::AlreadyExists(output_path));
        }

        if opts.dry_run {
            jim_ui::dry_run(jim_ui::relative_display(self.root, &output_path));
            return Ok(output_path);
        }

        if let Some(parent) = output_path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&output_path, rendered)?;
        jim_ui::create(jim_ui::relative_display(self.root, &output_path));
        Ok(output_path)
    }
}

/// Flatten `files` + recursive `includes` into an ordered list of stub/output pairs.
pub fn resolve_files(
    name: &str,
    registry: &IndexMap<String, GeneratorConfig>,
    visiting: &mut HashSet<String>,
) -> Result<Vec<GeneratorFile>, GenerateError> {
    if !visiting.insert(name.to_string()) {
        return Err(GenerateError::Cycle(name.to_string()));
    }

    let config = registry
        .get(name)
        .ok_or_else(|| GenerateError::NotFound(name.to_string()))?;
    let mut out = Vec::new();

    for include in &config.includes {
        out.extend(resolve_files(include, registry, visiting)?);
    }

    let direct = config
        .direct_files()
        .map_err(|details| GenerateError::Invalid {
            name: name.to_string(),
            details,
        })?;
    out.extend(direct);

    visiting.remove(name);
    Ok(out)
}

fn resolve_path(root: &Path, rel: &str) -> PathBuf {
    let path = PathBuf::from(rel);
    if path.is_absolute() {
        path
    } else {
        root.join(path)
    }
}

pub fn ensure_stub_exists(root: &Path, stub_rel: &str, contents: &str) -> Result<()> {
    let path = resolve_path(root, stub_rel);
    if path.exists() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    fs::write(&path, contents).with_context(|| format!("write {}", path.display()))?;
    Ok(())
}

pub fn default_stubs() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            ".jim/stubs/model.stub",
            r#"// Generated by Jim
pub struct {{ Name | pascal }} {
    pub id: i64,
}
"#,
        ),
        (
            ".jim/stubs/controller.stub",
            r#"// Generated by Jim
pub struct {{ Name | pascal }};

impl {{ Name | pascal }} {
    pub fn new() -> Self {
        Self
    }
}
"#,
        ),
        (
            ".jim/stubs/repository.stub",
            r#"// Generated by Jim
pub struct {{ Name | pascal }};

impl {{ Name | pascal }} {
    pub fn new() -> Self {
        Self
    }
}
"#,
        ),
        (
            ".jim/stubs/service.stub",
            r#"// Generated by Jim
pub struct {{ Name | pascal }};

impl {{ Name | pascal }} {
    pub fn new() -> Self {
        Self
    }
}
"#,
        ),
        (
            ".jim/stubs/event.stub",
            r#"// Generated by Jim
pub struct {{ Name | pascal }} {
    pub occurred_at: String,
}
"#,
        ),
        (
            ".jim/stubs/test.stub",
            r#"#[cfg(test)]
mod tests {
    #[test]
    fn {{ Name | snake }}_works() {
        assert!(true);
    }
}
"#,
        ),
        (
            ".jim/stubs/migration.stub",
            r#"-- Migration: {{ Name }}
-- Generated by Jim

-- +migrate Up

-- +migrate Down
"#,
        ),
        (
            ".jim/stubs/resource.stub",
            r#"// Generated by Jim
package resources

type {{ Name | pascal }} struct {
	ID string `json:"id"`
}
"#,
        ),
        (
            ".jim/stubs/aggregate.stub",
            r#"// Generated by Jim
package {{ Name | snake }}

type Aggregate struct {
	ID string
}
"#,
        ),
        (
            ".jim/stubs/usecase.stub",
            r#"// Generated by Jim
package {{ Name | snake }}

type UseCase struct{}

func (u UseCase) Execute() error {
	return nil
}
"#,
        ),
    ]
}

pub fn scaffold_stubs(root: &Path) -> Result<()> {
    for (path, contents) in default_stubs() {
        ensure_stub_exists(root, path, contents)?;
    }
    Ok(())
}

pub fn parse_make_target(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("make:") {
        if rest.is_empty() {
            bail!("generator name missing after make:");
        }
        return Ok(rest.to_string());
    }
    bail!("expected make:<generator>, got `{trimmed}`");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_includes_and_files() {
        let mut registry = IndexMap::new();
        registry.insert(
            "model".into(),
            GeneratorConfig::single(".jim/stubs/model.stub", "src/models/{{ Name | snake }}.rs"),
        );
        registry.insert(
            "controller".into(),
            GeneratorConfig::single(
                ".jim/stubs/controller.stub",
                "src/controllers/{{ Name | snake }}.rs",
            ),
        );
        registry.insert(
            "resource".into(),
            GeneratorConfig {
                stub: None,
                output: None,
                files: vec![GeneratorFile {
                    stub: ".jim/stubs/resource.stub".into(),
                    output: "internal/resources/{{ Name | snake }}.go".into(),
                }],
                includes: vec!["model".into(), "controller".into()],
                after: Vec::new(),
            },
        );

        let files = resolve_files("resource", &registry, &mut HashSet::new()).unwrap();
        assert_eq!(files.len(), 3);
        assert!(files[0].stub.contains("model"));
        assert!(files[1].stub.contains("controller"));
        assert!(files[2].stub.contains("resource"));
    }
}
