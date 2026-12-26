use std::ffi::OsString;
use std::process::ExitCode;

use ohmyrust::cli::{OhMyRustCli, dispatch};

fn main() -> ExitCode {
    let os_args: Vec<OsString> = std::env::args_os().collect();
    if let Some(response) = OhMyRustCli::handle_runtime_endpoint(&os_args) {
        if response.ends_with('\n') {
            print!("{response}");
        } else {
            println!("{response}");
        }
        return ExitCode::SUCCESS;
    }

    let args: Vec<String> = os_args
        .into_iter()
        .skip(1)
        .map(|s| s.to_string_lossy().into_owned())
        .collect();
    let code = dispatch(&args);

    #[expect(clippy::cast_sign_loss, reason = "CLI exit codes are 0..=255")]
    let byte = (code & 0xFF) as u8;
    ExitCode::from(byte)
}
