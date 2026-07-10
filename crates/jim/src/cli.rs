use crate::help::{
    print_help, print_make_help, print_plugin_help, print_setup_help, print_task_help,
    print_view_help,
};
use anyhow::{Context, Result, bail};
use clap::{ArgAction, Parser, Subcommand};
use jim_config::{jim_dir, write_jimfile};
use jim_core::{CommandOrigin, JimApp, default_setup_jimfile};
use jim_generate::scaffold_stubs;
use jim_plugin::{install_plugin, list_available, remove_plugin_note};
use std::env;
use std::path::{Path, PathBuf};

#[derive(Debug, Parser)]
#[command(
    name = "jim",
    version,
    about = "Transform any architecture into a modern DX experience",
    disable_help_flag = true,
    disable_help_subcommand = true
)]
pub struct Cli {
    /// Show help
    #[arg(short = 'h', long = "help", global = true, action = ArgAction::SetTrue)]
    pub help: bool,

    #[arg(short, long, global = true)]
    pub verbose: bool,

    #[arg(long, global = true)]
    pub dry_run: bool,

    #[arg(long, global = true, value_name = "DIR")]
    pub cwd: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Option<Commands>,

    /// Task, discovery shortcut, or make:generator (when no subcommand)
    pub target: Option<String>,

    /// Extra args (e.g. name for make:*)
    pub args: Vec<String>,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Scaffold .jim/, Jimfile, and default stubs
    Setup {
        #[arg(long)]
        force: bool,
    },

    /// List all effective commands for this project
    View,

    /// Manage plugins
    Plugin {
        #[command(subcommand)]
        action: Option<PluginAction>,
    },

    /// Run a named task from Jimfile
    Task { name: Option<String> },

    /// Generate code from a stub
    Make {
        generator: Option<String>,
        name: Option<String>,
        #[arg(long)]
        force: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum PluginAction {
    /// Install a plugin (cargo install jim-<name>)
    Install { name: String },
    /// List plugins declared in Jimfile
    List,
    /// Explain how to remove a plugin
    Remove { name: String },
}

pub fn run(cli: Cli) -> Result<()> {
    let cwd = cli
        .cwd
        .clone()
        .unwrap_or_else(|| env::current_dir().expect("cwd"));

    if cli.help {
        return show_contextual_help(&cli);
    }

    match cli.command {
        None if cli.target.is_none() => {
            print_help();
            Ok(())
        }
        Some(Commands::Setup { force }) => cmd_setup(&cwd, force),
        Some(Commands::View) => cmd_view(&cwd),
        Some(Commands::Plugin { action: None }) => {
            print_plugin_help();
            Ok(())
        }
        Some(Commands::Plugin {
            action: Some(action),
        }) => cmd_plugin(&cwd, action),
        Some(Commands::Task { name: None }) => {
            print_task_help();
            Ok(())
        }
        Some(Commands::Task { name: Some(name) }) => {
            let app = JimApp::load(&cwd)?;
            app.run_task(&name, cli.dry_run, cli.verbose)
        }
        Some(Commands::Make {
            generator: None, ..
        }) => {
            print_make_help();
            Ok(())
        }
        Some(Commands::Make {
            generator: Some(generator),
            name,
            force,
        }) => {
            let name = name.context("usage: jim make <generator> <Name>")?;
            let app = JimApp::load(&cwd)?;
            app.generate(&generator, &name, force, cli.dry_run)?;
            Ok(())
        }
        None => {
            let target = cli.target.as_deref().unwrap_or("help");
            dispatch_target(&cwd, target, &cli.args, cli.dry_run, cli.verbose)
        }
    }
}

fn show_contextual_help(cli: &Cli) -> Result<()> {
    match &cli.command {
        Some(Commands::Setup { .. }) => print_setup_help(),
        Some(Commands::View) => print_view_help(),
        Some(Commands::Plugin { .. }) => print_plugin_help(),
        Some(Commands::Make { .. }) => print_make_help(),
        Some(Commands::Task { .. }) => print_task_help(),
        None => print_help(),
    }
    Ok(())
}

fn dispatch_target(
    cwd: &Path,
    target: &str,
    args: &[String],
    dry_run: bool,
    verbose: bool,
) -> Result<()> {
    if matches!(target, "help" | "--help" | "-h") {
        print_help();
        return Ok(());
    }
    if target == "view" {
        return cmd_view(cwd);
    }
    if target == "setup" {
        return cmd_setup(cwd, false);
    }

    let app = JimApp::load(cwd)?;

    if let Some(generator) = target.strip_prefix("make:") {
        let name = args.first().context("usage: jim make:<generator> <Name>")?;
        let force = args.iter().any(|a| a == "--force");
        app.generate(generator, name, force, dry_run)?;
        return Ok(());
    }

    match app.resolve_invocation(target) {
        jim_core::Invocation::Task => app.run_task(target, dry_run, verbose),
        jim_core::Invocation::Generator(generator) => {
            let name = args.first().context("usage: jim make:<generator> <Name>")?;
            app.generate(&generator, name, false, dry_run)?;
            Ok(())
        }
        jim_core::Invocation::ComposedStart => {
            if app.jimfile().tasks.contains_key(target) {
                app.run_task(target, dry_run, verbose)
            } else {
                app.run_composed_start(dry_run, verbose)
            }
        }
        jim_core::Invocation::Discovery(area) => {
            if app.jimfile().tasks.contains_key(target) {
                app.run_task(target, dry_run, verbose)
            } else {
                app.run_discovery_area(&area, dry_run, verbose)
            }
        }
        jim_core::Invocation::Clean => {
            jim_ui::page("INFO", "Cleaning");
            if app.jimfile().tasks.contains_key("clean") {
                app.run_task("clean", dry_run, verbose)?;
            }
            jim_discover::clear_cache(app.root())?;
            jim_ui::done(".jim/cache");
            jim_ui::blank();
            jim_ui::banner("DONE", "Clean finished");
            jim_ui::blank();
            Ok(())
        }
        jim_core::Invocation::Unknown => {
            bail!("unknown command `{target}` — run `jim view` to see what is available")
        }
    }
}

fn cmd_setup(cwd: &Path, force: bool) -> Result<()> {
    let jim = jim_dir(cwd);
    let jimfile_path = jim.join("Jimfile.yaml");
    if jimfile_path.exists() && !force {
        bail!(".jim/Jimfile.yaml already exists (use --force to overwrite stubs/config carefully)");
    }

    jim_ui::page("INFO", "Setting up Jim");

    std::fs::create_dir_all(jim.join("stubs"))?;
    std::fs::create_dir_all(jim.join("tasks"))?;
    std::fs::create_dir_all(jim.join("cache"))?;

    let name = cwd
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("app")
        .to_string();

    let file = default_setup_jimfile(&name);
    write_jimfile(&jimfile_path, &file)?;
    scaffold_stubs(cwd)?;

    jim_ui::create(jim_ui::relative_display(cwd, &jimfile_path));
    jim_ui::create(".jim/stubs/");
    jim_ui::create(".jim/tasks/");
    jim_ui::blank();
    jim_ui::section("Next steps");
    jim_ui::command_hint("jim view");
    jim_ui::command_hint("jim start");
    jim_ui::command_hint("jim make:model User");
    jim_ui::blank();
    jim_ui::banner("DONE", "Jim is ready");
    jim_ui::blank();
    Ok(())
}

fn cmd_view(cwd: &Path) -> Result<()> {
    let app = JimApp::load(cwd)?;
    let entries = app.view_entries();

    jim_ui::page("INFO", "Project commands");
    jim_ui::muted(format!("root       {}", app.root().display()));
    if app.has_jimfile_on_disk() {
        jim_ui::muted(format!("config     {}", app.config.path.display()));
    } else {
        jim_ui::muted("config     (defaults — run `jim setup`)");
    }
    if app.discovery.from_cache {
        jim_ui::muted("discovery  cache hit");
    }

    let mut current_kind = String::new();
    let mut sorted = entries;
    sorted.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.name.cmp(&b.name)));

    for entry in sorted {
        if entry.kind != current_kind {
            current_kind = entry.kind.clone();
            jim_ui::section(current_kind.to_uppercase());
        }
        let origin = match entry.origin {
            CommandOrigin::Jimfile => "jimfile",
            CommandOrigin::Builtin => "builtin",
            CommandOrigin::Discovery => "auto",
            CommandOrigin::Plugin => "plugin",
        };
        jim_ui::view_row(&entry.name, origin, &entry.detail);
    }
    jim_ui::blank();
    Ok(())
}

fn cmd_plugin(cwd: &Path, action: PluginAction) -> Result<()> {
    match action {
        PluginAction::Install { name } => {
            jim_ui::page("INFO", format!("Installing plugin `{name}`"));
            install_plugin(&name)?;
            jim_ui::blank();
            jim_ui::section("Next steps");
            jim_ui::muted(format!("Add `{name}` to plugins: in your Jimfile"));
            jim_ui::blank();
            Ok(())
        }
        PluginAction::List => {
            let app = JimApp::load(cwd)?;
            jim_ui::page("INFO", "Plugins");
            if app.jimfile().plugins.is_empty() {
                jim_ui::warn("no plugins declared in Jimfile");
                jim_ui::blank();
                return Ok(());
            }
            for (name, result) in list_available(&app.jimfile().plugins) {
                match result {
                    Ok(plugin) => jim_ui::status(
                        "ok",
                        format!(
                            "{name}  v{}  ({} generators, {} commands)",
                            plugin.manifest.version,
                            plugin.manifest.generators.len(),
                            plugin.manifest.commands.len()
                        ),
                    ),
                    Err(err) => jim_ui::status("error", format!("{name}  {err}")),
                }
            }
            jim_ui::blank();
            Ok(())
        }
        PluginAction::Remove { name } => {
            jim_ui::page("INFO", format!("Remove plugin `{name}`"));
            jim_ui::info(remove_plugin_note(&name));
            jim_ui::blank();
            Ok(())
        }
    }
}
