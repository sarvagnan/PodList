mod commands;
mod display;
mod launch;
mod transport;

use clap::Parser;
use commands::{Action, Cli};
use std::io::{self, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = if let Action::Completions { shell } = cli.command {
        Ok(shell.script())
    } else {
        run(cli)
    };
    let output = match result {
        Ok(output) => output,
        Err(message) => {
            eprintln!("podlist: {}", display::clean(&message));
            return ExitCode::FAILURE;
        }
    };
    match write!(io::stdout().lock(), "{output}") {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("podlist: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Send the command and format its result, ending with a newline.
fn run(cli: Cli) -> Result<String, String> {
    let launch = cli.launch;
    let Some((tool, args)) = cli.command.call() else {
        return Ok(String::new());
    };
    let value = match transport::call(tool, args.clone()) {
        // Nothing was sent, so this is the request's first and only delivery.
        Err(failure) if launch && launch::may_launch(&failure) => launch::launch_and_wait()
            .and_then(|()| transport::call(tool, args).map_err(|f| f.message().to_owned())),
        other => other.map_err(|f| f.message().to_owned()),
    }?;
    Ok(if cli.json {
        format!("{value}\n")
    } else {
        format!("{}\n", display::summary(&value))
    })
}
