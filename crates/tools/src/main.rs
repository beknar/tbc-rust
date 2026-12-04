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
    let usage = "usage: tbc-tools <dungeon-chain.json> | tbc-tools --monsters <monster-tiers.json>";
    let first = args.next().ok_or(usage)?;
    let monsters = first == "--monsters";
    let path = if monsters {
        args.next().ok_or(usage)?
    } else {
        first
    };
    if args.next().is_some() {
        return Err(usage.into());
    }
    let json = fs::read_to_string(&path)
        .map_err(|error| format!("cannot read {}: {error}", path.to_string_lossy()))?;
    if monsters {
        let data = tbc_data::parse_monster_tiers(&json)?;
        println!("Valid monster table: {} entries", data.monsters.len());
    } else {
        let data = tbc_data::parse_dungeon_chain(&json)?;
        println!("Valid dungeon chain: {} entries", data.chain.len());
    }
    Ok(())
}
