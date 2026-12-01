use std::process::Command;

pub(crate) fn run_detached(program: &str, args: &[&str]) {
    if let Err(error) = Command::new(program).args(args).spawn() {
        tracing::warn!("Could not run {program}: {error}");
    }
}
