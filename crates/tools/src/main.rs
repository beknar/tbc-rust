use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

mod import;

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
    let usage = "usage: tbc-tools <dungeon-chain.json> | <--monsters|--items|--weapons|--parity> <table.json> | --item-tiers <items.json> <loot-table.json> | <--section|--route> <start-seed> <session-seed> <x> <y> | --encounter <start-seed> <session-seed> | --bench-encounter <start-seed> <session-seed> <iterations> | --import-warrior <Warrior3.glb> <asset-root> | <--import-owned-models|--import-fonts> <source-directory> <asset-root>";
    let first = args.next().ok_or(usage)?;
    if first == "--item-tiers" {
        let items = args.next().ok_or(usage)?;
        let tiers = args.next().ok_or(usage)?;
        if args.next().is_some() {
            return Err(usage.into());
        }
        let items = tbc_data::parse_consumables(&fs::read_to_string(items)?)?;
        let tiers = tbc_data::parse_consumable_tiers(&fs::read_to_string(tiers)?)?;
        tiers.validate_table(&items)?;
        println!("Validated tiers for {} consumables", items.items.len());
        return Ok(());
    }
    if first == "--import-warrior" || first == "--import-owned-models" || first == "--import-fonts"
    {
        let source = args.next().ok_or(usage)?;
        let root = args.next().ok_or(usage)?;
        if args.next().is_some() {
            return Err(usage.into());
        }
        if first == "--import-warrior" {
            import::warrior(Path::new(&source), Path::new(&root))?;
            println!(
                "Verified Warrior3 at {}",
                Path::new(&root).join("tbc").join("warrior3.glb").display()
            );
        } else if first == "--import-owned-models" {
            let count = import::owned_models(Path::new(&source), Path::new(&root))?;
            println!(
                "Verified {count} source-used models in {}",
                Path::new(&root).join("tbc").display()
            );
        } else {
            let count = import::fonts(Path::new(&source), Path::new(&root))?;
            println!(
                "Verified {count} source font and license files in {}",
                Path::new(&root).join("tbc").join("fonts").display()
            );
        }
        return Ok(());
    }
    if first == "--encounter" || first == "--bench-encounter" {
        let start = args
            .next()
            .ok_or(usage)?
            .into_string()
            .map_err(|_| usage)?
            .parse()?;
        let session = args
            .next()
            .ok_or(usage)?
            .into_string()
            .map_err(|_| usage)?
            .parse()?;
        let iterations: u32 = if first == "--bench-encounter" {
            let count = args
                .next()
                .ok_or(usage)?
                .into_string()
                .map_err(|_| usage)?
                .parse()?;
            if count == 0 {
                return Err("benchmark iterations must be greater than zero".into());
            }
            count
        } else {
            1
        };
        if args.next().is_some() {
            return Err(usage.into());
        }
        let seeds = tbc_generation::Seeds { start, session };
        let timer = Instant::now();
        let mut last = None;
        for _ in 0..iterations {
            let game = tbc_simulation::scripted_encounter(std::hint::black_box(seeds))?;
            if game.status() != tbc_simulation::Status::Won {
                return Err(format!("scripted encounter ended in {:?}", game.status()).into());
            }
            last = Some(std::hint::black_box(game));
        }
        let elapsed = timer.elapsed();
        let game = last.expect("at least one encounter is required");
        if first == "--bench-encounter" {
            println!(
                "Encounter benchmark: start={start} session={session} iterations={iterations} elapsed_ns={} mean_ns={} turns={} health={}",
                elapsed.as_nanos(),
                elapsed.as_nanos() / u128::from(iterations),
                game.turns(),
                game.health()
            );
            return Ok(());
        }
        println!(
            "Encounter won: {} turns, {} health",
            game.turns(),
            game.health()
        );
        return Ok(());
    }
    if first == "--section" || first == "--route" {
        let arguments = args
            .map(|arg| {
                arg.into_string()
                    .map_err(|_| "section arguments must be UTF-8")
            })
            .collect::<Result<Vec<_>, _>>()?;
        if arguments.len() != 4 {
            return Err(usage.into());
        }
        let seeds = tbc_generation::Seeds {
            start: arguments[0].parse()?,
            session: arguments[1].parse()?,
        };
        let coord = (arguments[2].parse()?, arguments[3].parse()?);
        let section = tbc_generation::generate(seeds, coord);
        if first == "--route" {
            let start = section.rooms[24].lane;
            let destination = section.portals[0];
            let path = section
                .shortest_path(start, destination)?
                .ok_or("prototype section has no route to its portal")?;
            println!("Prototype route: {} steps", path.len() - 1);
            for point in path {
                println!("{},{}", point.x, point.y);
            }
            return Ok(());
        }
        println!(
            "Prototype section ({}, {}): {} rooms, {} links",
            coord.0,
            coord.1,
            section.rooms.len(),
            section.links.len()
        );
        for y in (0..tbc_generation::SECTION_TILES).rev() {
            for x in 0..tbc_generation::SECTION_TILES {
                print!(
                    "{}",
                    if section.is_walkable(tbc_generation::Point { x, y }) {
                        '.'
                    } else {
                        '#'
                    }
                );
            }
            println!();
        }
        return Ok(());
    }
    let monsters = first == "--monsters";
    let items = first == "--items";
    let weapons = first == "--weapons";
    let parity = first == "--parity";
    let path = if monsters || items || weapons || parity {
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
    } else if items {
        let data = tbc_data::parse_consumables(&json)?;
        println!("Valid consumable table: {} entries", data.items.len());
    } else if weapons {
        let data = tbc_data::parse_weapons(&json)?;
        println!("Valid weapon table: {} entries", data.weapons.len());
    } else if parity {
        let data = tbc_data::parse_ue5_parity_baseline(&json)?;
        println!(
            "Valid UE5 parity baseline: {} ({}, {} rooms, {} portals)",
            data.level,
            data.player.hero_name,
            data.start_section.num_rooms,
            data.start_section.portals.len()
        );
    } else {
        let data = tbc_data::parse_dungeon_chain(&json)?;
        println!("Valid dungeon chain: {} entries", data.chain.len());
    }
    Ok(())
}
