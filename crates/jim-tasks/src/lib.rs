use indexmap::IndexMap;
use jim_config::{TaskConfig, TaskStep};
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TaskError {
    #[error("task `{0}` not found")]
    NotFound(String),
    #[error("failed to spawn `{command}`: {source}")]
    Spawn {
        command: String,
        #[source]
        source: std::io::Error,
    },
    #[error("step failed: `{command}` exited with {status}")]
    StepFailed { command: String, status: ExitStatus },
}

pub struct TaskRunner<'a> {
    pub root: &'a Path,
    pub dry_run: bool,
    pub verbose: bool,
}

impl<'a> TaskRunner<'a> {
    pub fn run(&self, name: &str, task: &TaskConfig) -> Result<(), TaskError> {
        let steps = task.steps();
        if steps.is_empty() {
            jim_ui::warn(format!("task `{name}` has no steps"));
            return Ok(());
        }

        jim_ui::page("INFO", format!("Running task `{name}`"));

        if task.parallel() {
            jim_ui::warn("parallel tasks currently run sequentially");
        }

        for (idx, step) in steps.iter().enumerate() {
            self.run_step(name, idx + 1, steps.len(), step)?;
        }

        jim_ui::blank();
        jim_ui::banner("DONE", format!("Task `{name}` finished"));
        jim_ui::blank();
        Ok(())
    }

    pub fn run_commands(&self, label: &str, commands: &[String]) -> Result<(), TaskError> {
        jim_ui::page("INFO", format!("Running `{label}`"));
        for (idx, cmd) in commands.iter().enumerate() {
            let step = TaskStep::Command(cmd.clone());
            self.run_step(label, idx + 1, commands.len(), &step)?;
        }
        jim_ui::blank();
        jim_ui::banner("DONE", format!("`{label}` finished"));
        jim_ui::blank();
        Ok(())
    }

    fn run_step(
        &self,
        task: &str,
        index: usize,
        total: usize,
        step: &TaskStep,
    ) -> Result<(), TaskError> {
        let command = step.command();
        let cwd = step
            .dir()
            .map(|d| self.root.join(d))
            .unwrap_or_else(|| self.root.to_path_buf());
        let env = step.env();

        jim_ui::run_step(format!("[{index}/{total}] {command}"));
        if self.dry_run {
            jim_ui::dry_run(format!("cwd {}", cwd.display()));
            return Ok(());
        }

        let status =
            run_shell(command, &cwd, &env, self.verbose).map_err(|source| TaskError::Spawn {
                command: command.to_string(),
                source,
            })?;

        if status.success() {
            jim_ui::status("ok", format!("{task} step {index}/{total}"));
            Ok(())
        } else {
            Err(TaskError::StepFailed {
                command: command.to_string(),
                status,
            })
        }
    }
}

fn run_shell(
    command: &str,
    cwd: &Path,
    env: &IndexMap<String, String>,
    verbose: bool,
) -> std::io::Result<ExitStatus> {
    let mut cmd = if cfg!(target_os = "windows") {
        let mut c = Command::new("cmd");
        c.arg("/C").arg(command);
        c
    } else {
        let mut c = Command::new("sh");
        c.arg("-c").arg(command);
        c
    };
    cmd.current_dir(cwd);
    for (k, v) in env {
        cmd.env(k, v);
    }
    if !verbose {
        cmd.stdout(Stdio::inherit()).stderr(Stdio::inherit());
    }
    cmd.status()
}
