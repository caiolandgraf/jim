use anyhow::{Result, bail};
use indexmap::IndexMap;
use jim_config::{GeneratorConfig, Jimfile, LoadedConfig, load_or_defaults};
use jim_discover::{self, DiscoveryHit, DiscoveryResult};
use jim_generate::{GenerateOptions, GeneratorEngine};
use jim_plugin::{LoadedPlugin, generators_from_plugins, load_plugins};
use jim_tasks::TaskRunner;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandOrigin {
    Jimfile,
    Builtin,
    Discovery,
    Plugin,
}

#[derive(Debug, Clone, Serialize)]
pub struct ViewEntry {
    pub name: String,
    pub kind: String,
    pub origin: CommandOrigin,
    pub detail: String,
}

#[derive(Debug)]
pub struct JimApp {
    pub config: LoadedConfig,
    pub plugins: Vec<LoadedPlugin>,
    pub discovery: DiscoveryResult,
}

impl JimApp {
    pub fn load(cwd: &Path) -> Result<Self> {
        let config = load_or_defaults(cwd);
        let plugins = load_plugins(&config.file.plugins);
        let discovery = jim_discover::discover(&config.root, &config.file.discovery, true)?;
        Ok(Self {
            config,
            plugins,
            discovery,
        })
    }

    pub fn root(&self) -> &Path {
        &self.config.root
    }

    pub fn jimfile(&self) -> &Jimfile {
        &self.config.file
    }

    pub fn has_jimfile_on_disk(&self) -> bool {
        self.config.path.is_file()
    }

    pub fn all_generators(&self) -> IndexMap<String, (GeneratorConfig, CommandOrigin)> {
        let mut map = IndexMap::new();
        for (name, generator) in generators_from_plugins(&self.plugins) {
            map.insert(name, (generator, CommandOrigin::Plugin));
        }
        for (name, generator) in &self.config.file.generators {
            let origin = if is_builtin_generator(name) && !self.has_jimfile_on_disk() {
                CommandOrigin::Builtin
            } else {
                CommandOrigin::Jimfile
            };
            map.insert(name.clone(), (generator.clone(), origin));
        }
        map
    }

    pub fn view_entries(&self) -> Vec<ViewEntry> {
        let mut entries = Vec::new();

        for (name, task) in &self.config.file.tasks {
            let detail = task
                .steps()
                .iter()
                .map(|s| s.command().to_string())
                .collect::<Vec<_>>()
                .join(" && ");
            entries.push(ViewEntry {
                name: name.clone(),
                kind: "task".into(),
                origin: CommandOrigin::Jimfile,
                detail,
            });
        }

        for (name, (generator, origin)) in self.all_generators() {
            entries.push(ViewEntry {
                name: format!("make:{name}"),
                kind: "generator".into(),
                origin,
                detail: generator.summary(),
            });
        }

        for hit in &self.discovery.hits {
            entries.push(ViewEntry {
                name: view_name_for_hit(hit),
                kind: "discovery".into(),
                origin: if hit.source.starts_with("jimfile:") {
                    CommandOrigin::Jimfile
                } else {
                    CommandOrigin::Discovery
                },
                detail: format!("{} ({})", hit.command, hit.source),
            });
        }

        for plugin in &self.plugins {
            for cmd in &plugin.manifest.commands {
                entries.push(ViewEntry {
                    name: cmd.name.clone(),
                    kind: "plugin-command".into(),
                    origin: CommandOrigin::Plugin,
                    detail: format!("{} — {}", plugin.manifest.name, cmd.description),
                });
            }
        }

        // Built-in meta commands
        for (name, detail) in [
            ("help", "show help"),
            ("setup", "scaffold .jim/ and Jimfile"),
            ("view", "list effective project commands"),
            ("plugin", "install / list / remove plugins"),
        ] {
            entries.push(ViewEntry {
                name: name.into(),
                kind: "builtin".into(),
                origin: CommandOrigin::Builtin,
                detail: detail.into(),
            });
        }

        entries
    }

    pub fn run_task(&self, name: &str, dry_run: bool, verbose: bool) -> Result<()> {
        let Some(task) = self.config.file.tasks.get(name) else {
            bail!("task `{name}` not found — run `jim view`");
        };
        let runner = TaskRunner {
            root: self.root(),
            dry_run,
            verbose,
        };
        runner.run(name, task)?;
        Ok(())
    }

    pub fn run_discovery_area(&self, area: &str, dry_run: bool, verbose: bool) -> Result<()> {
        let hits = jim_discover::find_area(&self.discovery.hits, area);
        if hits.is_empty() {
            bail!("nothing discovered for `{area}` — configure it in Jimfile or run `jim setup`");
        }
        let commands: Vec<String> = hits.iter().map(|h| h.command.clone()).collect();
        let runner = TaskRunner {
            root: self.root(),
            dry_run,
            verbose,
        };
        runner.run_commands(area, &commands)?;
        Ok(())
    }

    pub fn run_composed_start(&self, dry_run: bool, verbose: bool) -> Result<()> {
        let mut commands = Vec::new();
        for kind in ["docker", "migrations", "backend", "frontend"] {
            if let Some(hit) = jim_discover::find_by_kind(&self.discovery.hits, kind) {
                commands.push(hit.command.clone());
            }
        }
        if commands.is_empty() {
            bail!("could not compose `start` — no docker/migrations/backend/frontend discovered");
        }
        let runner = TaskRunner {
            root: self.root(),
            dry_run,
            verbose,
        };
        runner.run_commands("start", &commands)?;
        Ok(())
    }

    pub fn generate(
        &self,
        generator: &str,
        name: &str,
        force: bool,
        dry_run: bool,
    ) -> Result<Vec<PathBuf>> {
        let generators = self.all_generators();
        let Some((config, _)) = generators.get(generator) else {
            bail!("generator `{generator}` not found — add it under generators: in Jimfile");
        };

        let registry: IndexMap<String, GeneratorConfig> = generators
            .iter()
            .map(|(n, (cfg, _))| (n.clone(), cfg.clone()))
            .collect();

        let engine = GeneratorEngine { root: self.root() };
        let paths = engine.generate_with_registry(
            generator,
            &registry,
            &GenerateOptions {
                name: name.to_string(),
                force,
                dry_run,
            },
        )?;

        // Prefer after-hooks from the top-level generator that was invoked.
        if !dry_run && !config.after.is_empty() {
            let runner = TaskRunner {
                root: self.root(),
                dry_run: false,
                verbose: false,
            };
            runner.run_commands("after", &config.after)?;
        }
        Ok(paths)
    }

    pub fn resolve_invocation(&self, name: &str) -> Invocation {
        if self.config.file.tasks.contains_key(name) {
            return Invocation::Task;
        }
        if let Some(generator) = name.strip_prefix("make:")
            && self.all_generators().contains_key(generator)
        {
            return Invocation::Generator(generator.to_string());
        }
        match name {
            "start" | "dev" => Invocation::ComposedStart,
            "test" => Invocation::Discovery("tests".into()),
            "fmt" | "format" => Invocation::Discovery("formatting".into()),
            "lint" => Invocation::Discovery("lint".into()),
            "build" => Invocation::Discovery("build".into()),
            "clean" => Invocation::Clean,
            _ => Invocation::Unknown,
        }
    }
}

#[derive(Debug)]
pub enum Invocation {
    Task,
    Generator(String),
    ComposedStart,
    Discovery(String),
    Clean,
    Unknown,
}

fn view_name_for_hit(hit: &DiscoveryHit) -> String {
    if let Some((area, _)) = hit.kind.split_once('.') {
        match area {
            "tests" => "test".into(),
            "formatting" => "fmt".into(),
            other => other.to_string(),
        }
    } else {
        hit.kind.clone()
    }
}

fn is_builtin_generator(name: &str) -> bool {
    matches!(
        name,
        "model" | "controller" | "repository" | "service" | "event" | "test" | "migration"
    )
}

pub fn default_setup_jimfile(project_name: &str) -> Jimfile {
    let mut file = jim_config::default_jimfile();
    file.name = Some(project_name.to_string());
    file.generators.insert(
        "resource".into(),
        GeneratorConfig {
            stub: None,
            output: None,
            files: vec![jim_config::GeneratorFile {
                stub: ".jim/stubs/resource.stub".into(),
                output: "internal/resources/{{ Name | snake }}.go".into(),
            }],
            includes: vec![
                "model".into(),
                "controller".into(),
                "repository".into(),
                "service".into(),
                "test".into(),
            ],
            after: Vec::new(),
        },
    );
    file.generators.insert(
        "aggregate".into(),
        GeneratorConfig::single(
            ".jim/stubs/aggregate.stub",
            "domain/{{ Name | snake }}/aggregate.go",
        ),
    );
    file.generators.insert(
        "usecase".into(),
        GeneratorConfig::single(
            ".jim/stubs/usecase.stub",
            "application/{{ Name | snake }}/usecase.go",
        ),
    );
    file
}
