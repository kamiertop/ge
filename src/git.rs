use std::{
    fmt,
    io::{self, ErrorKind, Write},
    process::{Command, Output},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitStatus {
    Ready {
        staged_files: usize,
    },
    NotARepo,
    NoStagedChanges,
    MissingUserConfig {
        missing_name: bool,
        missing_email: bool,
    },
    GitUnavailable,
    CheckFailed(String),
}

impl GitStatus {
    pub fn short_label(&self) -> String {
        match self {
            Self::Ready { staged_files: 1 } => "1 staged file".into(),
            Self::Ready { staged_files } => format!("{staged_files} staged files"),
            Self::NotARepo => "⚠ not a git repo".into(),
            Self::NoStagedChanges => "⚠ no staged changes".into(),
            Self::MissingUserConfig {
                missing_name,
                missing_email,
            } => format!(
                "⚠ missing git {}",
                format_missing_user(*missing_name, *missing_email)
            ),
            Self::GitUnavailable => "⚠ git not found".into(),
            Self::CheckFailed(_) => "⚠ git status unavailable".into(),
        }
    }

    pub fn is_ready(&self) -> bool {
        matches!(self, Self::Ready { .. })
    }
}

#[derive(Debug)]
pub enum CommitError {
    EmptyMessage,
    GitUnavailable,
    NotARepo,
    NoStagedChanges,
    MissingUserConfig {
        missing_name: bool,
        missing_email: bool,
    },
    CommandFailed {
        command: &'static str,
        status: Option<i32>,
    },
    Io(io::Error),
}

impl fmt::Display for CommitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyMessage => write!(f, "commit message cannot be empty"),
            Self::GitUnavailable => {
                write!(
                    f,
                    "`git` command not found; please install Git and ensure it is in PATH"
                )
            }
            Self::NotARepo => write!(f, "current directory is not inside a Git repository"),
            Self::NoStagedChanges => write!(
                f,
                "nothing staged for commit; run `git add <files>` before committing"
            ),
            Self::MissingUserConfig {
                missing_name,
                missing_email,
            } => {
                let missing = format_missing_user(*missing_name, *missing_email);
                write!(
                    f,
                    "Git {missing} is not configured; set it with `git config --global user.name \"Your Name\"` and `git config --global user.email \"you@example.com\"`"
                )
            }
            Self::CommandFailed { command, status } => match status {
                Some(code) => write!(f, "`{command}` failed with exit code {code}"),
                None => write!(f, "`{command}` terminated unexpectedly"),
            },
            Self::Io(err) => write!(f, "{err}"),
        }
    }
}

impl From<io::Error> for CommitError {
    fn from(err: io::Error) -> Self {
        if err.kind() == ErrorKind::NotFound {
            Self::GitUnavailable
        } else {
            Self::Io(err)
        }
    }
}

/// Inspect the current working directory's Git status so the UI can surface
/// actionable warnings before the user composes a commit message.
pub fn inspect_status() -> GitStatus {
    match check_inside_work_tree() {
        Ok(true) => {}
        Ok(false) => return GitStatus::NotARepo,
        Err(CommitError::GitUnavailable) => return GitStatus::GitUnavailable,
        Err(err) => return GitStatus::CheckFailed(err.to_string()),
    }

    match check_user_config() {
        Ok((true, true)) => {}
        Ok((has_name, has_email)) => {
            return GitStatus::MissingUserConfig {
                missing_name: !has_name,
                missing_email: !has_email,
            };
        }
        Err(CommitError::GitUnavailable) => return GitStatus::GitUnavailable,
        Err(err) => return GitStatus::CheckFailed(err.to_string()),
    }

    match staged_file_count() {
        Ok(0) => GitStatus::NoStagedChanges,
        Ok(staged_files) => GitStatus::Ready { staged_files },
        Err(CommitError::GitUnavailable) => GitStatus::GitUnavailable,
        Err(err) => GitStatus::CheckFailed(err.to_string()),
    }
}

/// Validate Git state and run `git commit -m <message>`.
pub fn commit(message: &str) -> Result<(), CommitError> {
    let message = message.trim();

    if message.is_empty() {
        return Err(CommitError::EmptyMessage);
    }

    if !check_inside_work_tree()? {
        return Err(CommitError::NotARepo);
    }

    let (has_name, has_email) = check_user_config()?;
    if !has_name || !has_email {
        return Err(CommitError::MissingUserConfig {
            missing_name: !has_name,
            missing_email: !has_email,
        });
    }

    ensure_staged_changes()?;

    let output = run_git(&["commit", "-m", message])?;
    if output.status.success() {
        print_output(&output)?;
        Ok(())
    } else {
        print_output(&output)?;
        Err(CommitError::CommandFailed {
            command: "git commit",
            status: output.status.code(),
        })
    }
}

fn run_git(args: &[&str]) -> Result<Output, CommitError> {
    Command::new("git").args(args).output().map_err(Into::into)
}

fn check_inside_work_tree() -> Result<bool, CommitError> {
    let output = run_git(&["rev-parse", "--is-inside-work-tree"])?;
    if output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        Ok(stdout.trim() == "true")
    } else {
        Ok(false)
    }
}

fn check_user_config() -> Result<(bool, bool), CommitError> {
    let name_output = run_git(&["config", "--get", "user.name"])?;
    let email_output = run_git(&["config", "--get", "user.email"])?;

    let has_name = name_output.status.success()
        && !String::from_utf8_lossy(&name_output.stdout)
            .trim()
            .is_empty();
    let has_email = email_output.status.success()
        && !String::from_utf8_lossy(&email_output.stdout)
            .trim()
            .is_empty();

    Ok((has_name, has_email))
}

fn staged_file_count() -> Result<usize, CommitError> {
    let output = run_git(&["diff", "--cached", "--name-only"])?;
    if !output.status.success() {
        return Err(CommitError::CommandFailed {
            command: "git diff --cached --name-only",
            status: output.status.code(),
        });
    }

    let count = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count();
    Ok(count)
}

fn ensure_staged_changes() -> Result<(), CommitError> {
    let output = run_git(&["diff", "--cached", "--quiet", "--exit-code"])?;

    match output.status.code() {
        Some(0) => Err(CommitError::NoStagedChanges),
        Some(1) => Ok(()),
        code => {
            print_output(&output)?;
            Err(CommitError::CommandFailed {
                command: "git diff --cached",
                status: code,
            })
        }
    }
}

fn print_output(output: &Output) -> io::Result<()> {
    io::stdout().write_all(&output.stdout)?;
    io::stderr().write_all(&output.stderr)?;
    Ok(())
}

fn format_missing_user(missing_name: bool, missing_email: bool) -> &'static str {
    match (missing_name, missing_email) {
        (true, true) => "user.name and user.email",
        (true, false) => "user.name",
        (false, true) => "user.email",
        (false, false) => "user config",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_missing_user_config_messages() {
        let both = CommitError::MissingUserConfig {
            missing_name: true,
            missing_email: true,
        };
        assert!(both.to_string().contains("user.name and user.email"));

        let name_only = CommitError::MissingUserConfig {
            missing_name: true,
            missing_email: false,
        };
        assert!(
            name_only
                .to_string()
                .contains("Git user.name is not configured")
        );

        let email_only = CommitError::MissingUserConfig {
            missing_name: false,
            missing_email: true,
        };
        assert!(
            email_only
                .to_string()
                .contains("Git user.email is not configured")
        );
    }

    #[test]
    fn formats_status_labels() {
        assert_eq!(
            GitStatus::Ready { staged_files: 1 }.short_label(),
            "1 staged file"
        );
        assert_eq!(
            GitStatus::Ready { staged_files: 3 }.short_label(),
            "3 staged files"
        );
        assert_eq!(
            GitStatus::NoStagedChanges.short_label(),
            "⚠ no staged changes"
        );
        assert_eq!(GitStatus::NotARepo.short_label(), "⚠ not a git repo");
        assert_eq!(
            GitStatus::MissingUserConfig {
                missing_name: true,
                missing_email: false,
            }
            .short_label(),
            "⚠ missing git user.name"
        );
    }

    #[test]
    fn rejects_empty_commit_message_before_calling_git() {
        let err = commit("   \t  ").unwrap_err();
        assert!(matches!(err, CommitError::EmptyMessage));
    }
}
