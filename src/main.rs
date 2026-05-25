mod app;
mod emoji;
mod ui;

use app::App;
use std::{
    io::{self, Error, ErrorKind, Write},
    process::{Command, Output},
};

fn main() -> io::Result<()> {
    let mut app = App::default();

    ratatui::run(|terminal| app.run(terminal))?;

    if let Some(message) = app.submitted_message() {
        commit(message)?;
    }

    Ok(())
}

// Run `git commit -m <message>` and print the output or error.
fn commit(message: &str) -> io::Result<()> {
    let message = message.trim();

    if message.is_empty() {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "commit message cannot be empty",
        ));
    }

    ensure_staged_changes()?;

    let output = Command::new("git")
        .args(["commit", "-m", message])
        .output()?;

    if output.status.success() {
        print_output(&output)?;
        Ok(())
    } else {
        eprintln!("git commit failed for message: {message}");
        print_output(&output)?;
        Err(Error::other(format!(
            "git commit exited with {}",
            output.status
        )))
    }
}

// Check if there are staged changes by running `git diff --cached --quiet --exit-code`.
fn ensure_staged_changes() -> io::Result<()> {
    let output = Command::new("git")
        .args(["diff", "--cached", "--quiet", "--exit-code"])
        .output()?;

    match output.status.code() {
        Some(0) => Err(Error::new(
            ErrorKind::InvalidInput,
            "nothing staged for commit",
        )),
        Some(1) => Ok(()),
        _ => {
            eprintln!("failed to check staged changes");
            print_output(&output)?;
            Err(Error::other(format!(
                "git diff --cached exited with {}",
                output.status
            )))
        }
    }
}

fn print_output(output: &Output) -> io::Result<()> {
    io::stdout().write_all(&output.stdout)?;
    io::stderr().write_all(&output.stderr)?;
    Ok(())
}
