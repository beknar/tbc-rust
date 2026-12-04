use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::process::ExitCode;

fn main() -> ExitCode {
    match run(std::env::args_os().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(mut args: impl Iterator<Item = OsString>) -> Result<(), Box<dyn Error>> {
    let path = args
        .next()
        .ok_or("usage: tbc-tools <dungeon-chain.json>")?;
    if args.next().is_some() {
        return Err("usage: tbc-tools <dungeon-chain.json>".into());
    }
    let json = fs::read_to_string(&path)
        .map_err(|error| format!("cannot read {}: {error}", path.to_string_lossy()))?;
    let data = tbc_data::parse_dungeon_chain(&json)?;
    println!("Valid dungeon chain: {} entries", data.chain.len());
    Ok(())
}
