mod app;
mod emoji;
mod git;
mod ui;

use std::{env, process::ExitCode};

use app::App;
use emoji::PrefixFormat;

#[derive(Debug, PartialEq, Eq)]
enum CliAction {
    Run { prefix_format: PrefixFormat },
    Help,
    Version,
}

fn main() -> ExitCode {
    let action = match parse_args(env::args().skip(1)) {
        Ok(action) => action,
        Err(err) => {
            eprintln!("error: {err}");
            eprintln!("Run `ge --help` for usage.");
            return ExitCode::from(2);
        }
    };

    match action {
        CliAction::Help => {
            print_help();
            ExitCode::SUCCESS
        }
        CliAction::Version => {
            println!("ge {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        CliAction::Run { prefix_format } => run_app(prefix_format),
    }
}

fn run_app(prefix_format: PrefixFormat) -> ExitCode {
    let git_status = git::inspect_status();
    let mut app = App::with_options(prefix_format, git_status);

    if let Err(err) = ratatui::run(|terminal| app.run(terminal)) {
        eprintln!("error: failed to run TUI: {err}");
        return ExitCode::FAILURE;
    }

    if let Some(message) = app.submitted_message()
        && let Err(err) = git::commit(message)
    {
        eprintln!("error: {err}");
        eprintln!("composed message: {message}");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

fn parse_args<I, S>(args: I) -> Result<CliAction, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut prefix_format = PrefixFormat::default();
    let mut iter = args.into_iter();

    while let Some(arg) = iter.next() {
        let arg = arg.as_ref();
        match arg {
            "-h" | "--help" => return Ok(CliAction::Help),
            "-V" | "--version" => return Ok(CliAction::Version),
            "-i" | "--icon" => prefix_format = PrefixFormat::Icon,
            "-c" | "--code" => prefix_format = PrefixFormat::Code,
            "--format" => {
                let value = iter.next().ok_or_else(|| {
                    "missing value for `--format` (expected `code` or `icon`)".to_string()
                })?;
                prefix_format = parse_prefix_format(value.as_ref())?;
            }
            _ if arg.starts_with("--format=") => {
                let value = &arg["--format=".len()..];
                prefix_format = parse_prefix_format(value)?;
            }
            unknown => return Err(format!("unknown argument `{unknown}`")),
        }
    }

    Ok(CliAction::Run { prefix_format })
}

fn parse_prefix_format(value: &str) -> Result<PrefixFormat, String> {
    match value {
        "code" => Ok(PrefixFormat::Code),
        "icon" | "emoji" => Ok(PrefixFormat::Icon),
        other => Err(format!(
            "invalid format `{other}` (expected `code` or `icon`)"
        )),
    }
}

fn print_help() {
    println!(
        "\
ge {} — Git Emoji TUI for composing and running `git commit -m`

USAGE:
    ge [OPTIONS]

OPTIONS:
    -c, --code              Use gitmoji code prefix like `:sparkles:` (default)
    -i, --icon              Use emoji icon prefix like `✨`
        --format <FORMAT>   Set prefix format (`code` or `icon`)
    -h, --help              Print help information
    -V, --version           Print version information

SHORTCUTS:
    ↑/↓, k/j    Move selection
    /           Search emojis
    Tab         Toggle prefix format (`:code:` / `✨`)
    Enter       Select emoji / confirm message / commit
    Esc         Go back / clear search
    q           Quit from browse mode",
        env!("CARGO_PKG_VERSION")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cli_flags() {
        assert_eq!(
            parse_args::<_, &str>([]),
            Ok(CliAction::Run {
                prefix_format: PrefixFormat::Code,
            })
        );
        assert_eq!(
            parse_args(["--icon"]),
            Ok(CliAction::Run {
                prefix_format: PrefixFormat::Icon,
            })
        );
        assert_eq!(
            parse_args(["--format=icon"]),
            Ok(CliAction::Run {
                prefix_format: PrefixFormat::Icon,
            })
        );
        assert_eq!(
            parse_args(["--format", "code"]),
            Ok(CliAction::Run {
                prefix_format: PrefixFormat::Code,
            })
        );
        assert_eq!(parse_args(["-h"]), Ok(CliAction::Help));
        assert_eq!(parse_args(["--version"]), Ok(CliAction::Version));
        assert!(parse_args(["--format", "unknown"]).is_err());
        assert!(parse_args(["--bad-flag"]).is_err());
    }
}
