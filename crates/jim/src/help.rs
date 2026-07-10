//! Styled help pages — same visual language as every other Jim command.

pub fn print_help() {
    jim_ui::page("HELP", "jim — developer experience CLI");
    jim_ui::muted("Transform any architecture into a modern DX experience.");
    jim_ui::muted("Convention over configuration. Configuration always wins.");

    jim_ui::section("Usage");
    jim_ui::help_row("jim <command>", "Builtin, task, or discovery shortcut");
    jim_ui::help_row("jim make:<gen> <Name>", "Generate files from stubs");
    jim_ui::help_row("jim --help", "Show this help");

    jim_ui::section("Commands");
    jim_ui::help_row("setup", "Scaffold .jim/, Jimfile, and stubs");
    jim_ui::help_row("view", "List effective commands for this project");
    jim_ui::help_row("make:<gen> <Name>", "Generate code from stubs");
    jim_ui::help_row("plugin", "Install, list, or remove plugins");
    jim_ui::help_row("help", "Show this help");

    jim_ui::section("Tasks & discovery");
    jim_ui::help_row("<task>", "Run a Jimfile task (e.g. jim start)");
    jim_ui::help_row("task <name>", "Same as above, explicit form");
    jim_ui::help_row("start / dev", "Compose docker → migrations → apps");
    jim_ui::help_row("test", "Run discovered test command(s)");
    jim_ui::help_row("fmt", "Run discovered formatter(s)");
    jim_ui::help_row("lint", "Run discovered linter(s)");
    jim_ui::help_row("build", "Run discovered build command(s)");
    jim_ui::help_row("clean", "Clear Jim cache (+ optional clean task)");

    jim_ui::section("Options");
    jim_ui::help_row("-h, --help", "Show help");
    jim_ui::help_row("-V, --version", "Show version");
    jim_ui::help_row("-v, --verbose", "Verbose output");
    jim_ui::help_row("--dry-run", "Print actions without executing");
    jim_ui::help_row("--cwd <DIR>", "Run as if started in DIR");

    jim_ui::section("Examples");
    jim_ui::command_hint("jim setup");
    jim_ui::command_hint("jim view");
    jim_ui::command_hint("jim make:resource User");
    jim_ui::command_hint("jim make model User");
    jim_ui::command_hint("jim start");
    jim_ui::command_hint("jim task start");
    jim_ui::command_hint("jim --dry-run test");

    jim_ui::blank();
    jim_ui::muted("Tip: run `jim view` inside a project to see what is available.");
    jim_ui::blank();
}

pub fn print_setup_help() {
    jim_ui::page("HELP", "jim setup");
    jim_ui::muted("Scaffold `.jim/`, Jimfile.yaml, and default stubs.");
    jim_ui::section("Usage");
    jim_ui::help_row("jim setup", "Create Jim project files");
    jim_ui::help_row("jim setup --force", "Overwrite existing Jimfile");
    jim_ui::blank();
}

pub fn print_view_help() {
    jim_ui::page("HELP", "jim view");
    jim_ui::muted("List all effective commands: tasks, generators, discovery, plugins.");
    jim_ui::section("Usage");
    jim_ui::help_row("jim view", "Show the project command map");
    jim_ui::blank();
}

pub fn print_make_help() {
    jim_ui::page("HELP", "jim make");
    jim_ui::muted("Generate files from configurable stubs.");
    jim_ui::section("Usage");
    jim_ui::help_row("jim make:<gen> <Name>", "Primary form (Artisan-style)");
    jim_ui::help_row("jim make <gen> <Name>", "Equivalent subcommand form");
    jim_ui::help_row("--force", "Overwrite existing files");
    jim_ui::help_row("--dry-run", "Preview without writing");
    jim_ui::section("Examples");
    jim_ui::command_hint("jim make:model User");
    jim_ui::command_hint("jim make:resource Order");
    jim_ui::command_hint("jim make model User --force");
    jim_ui::blank();
    jim_ui::muted("Composite generators can use `includes:` and `files:` in Jimfile.");
    jim_ui::blank();
}

pub fn print_task_help() {
    jim_ui::page("HELP", "jim task");
    jim_ui::muted("Run a named recipe from your Jimfile.");
    jim_ui::section("Usage");
    jim_ui::help_row("jim <name>", "Primary form — run task by name");
    jim_ui::help_row("jim task <name>", "Explicit form");
    jim_ui::section("Examples");
    jim_ui::command_hint("jim start");
    jim_ui::command_hint("jim task start");
    jim_ui::command_hint("jim --dry-run test");
    jim_ui::blank();
    jim_ui::muted("If the name is not a Jimfile task, Jim may resolve it via discovery.");
    jim_ui::blank();
}

pub fn print_plugin_help() {
    jim_ui::page("HELP", "jim plugin");
    jim_ui::muted("Manage Jim plugins (executables named jim-<name>).");
    jim_ui::section("Usage");
    jim_ui::help_row("jim plugin install <name>", "Install via cargo");
    jim_ui::help_row("jim plugin list", "List Jimfile plugins");
    jim_ui::help_row("jim plugin remove <name>", "How to uninstall");
    jim_ui::blank();
}
