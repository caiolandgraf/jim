use owo_colors::OwoColorize;
use std::fmt::Display;
use std::io::{self, IsTerminal, Write};
use std::path::Path;

const LABEL_WIDTH: usize = 12;
const CMD_WIDTH: usize = 28;

fn color_enabled() -> bool {
    if std::env::var_os("NO_COLOR").is_some() {
        return false;
    }
    if std::env::var_os("JIM_FORCE_COLOR").is_some() {
        return true;
    }
    io::stdout().is_terminal()
}

fn paint_label(label: &str, kind: LabelKind) -> String {
    let padded = format!("{label:>LABEL_WIDTH$}");
    if !color_enabled() {
        return padded;
    }
    match kind {
        LabelKind::Create | LabelKind::Done | LabelKind::Ok => padded.bright_green().to_string(),
        LabelKind::Run | LabelKind::Info => padded.bright_cyan().to_string(),
        LabelKind::DryRun | LabelKind::Warn | LabelKind::Force => {
            padded.bright_yellow().to_string()
        }
        LabelKind::Error => padded.bright_red().to_string(),
        LabelKind::Skip | LabelKind::Dim => padded.dimmed().to_string(),
        LabelKind::Section => padded.bright_magenta().to_string(),
    }
}

#[derive(Clone, Copy)]
enum LabelKind {
    Create,
    Done,
    Ok,
    Run,
    Info,
    DryRun,
    Warn,
    Force,
    Error,
    Skip,
    Dim,
    Section,
}

/// Rails-style: `      create  path/to/file`
pub fn status(label: &str, message: impl Display) {
    let kind = match label {
        "create" | "created" => LabelKind::Create,
        "done" => LabelKind::Done,
        "ok" => LabelKind::Ok,
        "run" | "exec" => LabelKind::Run,
        "info" => LabelKind::Info,
        "dry-run" | "dry_run" => LabelKind::DryRun,
        "warn" | "warning" | "note" => LabelKind::Warn,
        "force" => LabelKind::Force,
        "error" | "fail" | "failed" => LabelKind::Error,
        "skip" | "identical" => LabelKind::Skip,
        "section" => LabelKind::Section,
        _ => LabelKind::Dim,
    };
    println!("{}  {}", paint_label(label, kind), message);
}

pub fn create(path: impl Display) {
    status("create", path);
}

pub fn dry_run(message: impl Display) {
    status("dry-run", message);
}

pub fn run_step(message: impl Display) {
    status("run", message);
}

pub fn done(message: impl Display) {
    status("done", message);
}

pub fn skip(message: impl Display) {
    status("skip", message);
}

pub fn warn(message: impl Display) {
    status("warn", message);
}

pub fn info(message: impl Display) {
    status("info", message);
}

/// Laravel-style banner: `  INFO  message`
pub fn banner(kind: &str, message: impl Display) {
    let key = kind.to_ascii_uppercase();
    let label = format!("  {key}  ");
    let painted = if !color_enabled() {
        label
    } else {
        match key.as_str() {
            "INFO" => label.black().on_bright_cyan().to_string(),
            "DONE" | "OK" => label.black().on_bright_green().to_string(),
            "WARN" | "WARNING" => label.black().on_bright_yellow().to_string(),
            "ERROR" | "FAIL" => label.black().on_bright_red().to_string(),
            "HELP" => label.black().on_bright_magenta().to_string(),
            _ => label.black().on_bright_white().to_string(),
        }
    };
    println!("{painted} {message}");
}

/// Standard page opening used by every command.
pub fn page(kind: &str, title: impl Display) {
    blank();
    banner(kind, title);
    blank();
}

pub fn section(title: impl Display) {
    println!();
    let title = title.to_string();
    if color_enabled() {
        println!("  {}", title.bold().bright_white());
    } else {
        println!("  {title}");
    }
}

pub fn blank() {
    println!();
}

pub fn muted(message: impl Display) {
    if color_enabled() {
        println!("  {}", message.to_string().dimmed());
    } else {
        println!("  {message}");
    }
}

pub fn command_hint(cmd: impl Display) {
    if color_enabled() {
        println!("    {}", cmd.to_string().bright_cyan());
    } else {
        println!("    {cmd}");
    }
}

/// Help/list row: colored command + dim description.
pub fn help_row(name: &str, description: &str) {
    let name_col = format!("    {name:<CMD_WIDTH$}");
    if color_enabled() {
        println!("{}{}", name_col.bright_cyan(), description.dimmed());
    } else {
        println!("{name_col}{description}");
    }
}

pub fn view_row(name: &str, origin: &str, detail: &str) {
    let name_col = format!("{name:<22}");
    let origin_col = format!("{origin:<8}");
    if color_enabled() {
        println!(
            "  {}  {}  {}",
            name_col.bright_green(),
            origin_col.dimmed(),
            detail.bright_white()
        );
    } else {
        println!("  {name_col}  {origin_col}  {detail}");
    }
}

pub fn error_line(message: impl Display) {
    let mut stderr = io::stderr().lock();
    let use_color = (io::stderr().is_terminal() || std::env::var_os("JIM_FORCE_COLOR").is_some())
        && std::env::var_os("NO_COLOR").is_none();
    let prefix = if use_color {
        "  ERROR  ".black().on_bright_red().to_string()
    } else {
        "  ERROR  ".to_string()
    };
    let _ = writeln!(stderr, "{prefix} {message}");
}

pub fn relative_display(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| path.display().to_string())
}

pub fn paint_title(text: &str) -> String {
    if color_enabled() {
        text.bold().bright_green().to_string()
    } else {
        text.to_string()
    }
}

pub fn paint_dim(text: &str) -> String {
    if color_enabled() {
        text.dimmed().to_string()
    } else {
        text.to_string()
    }
}
