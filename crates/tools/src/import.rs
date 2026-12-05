use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

const WARRIOR_SHA256: &str = "821ffa66753c301ce8c6ce86f94f03b66341a7f9bc01e10dff4ce88cff7a8687";

struct Model<'a> {
    name: &'a str,
    sha256: &'a str,
}

const SOURCE_MODELS: &[Model<'static>] = &[
    Model {
        name: "Warrior.glb",
        sha256: "fdac52281cdc4c4aa86ee2f4919f9b580b4e0ecec9c49473243bed6242c2350c",
    },
    Model {
        name: "Warrior3.glb",
        sha256: WARRIOR_SHA256,
    },
    Model {
        name: "Mage.glb",
        sha256: "b98c043a8ed7fd4c599abea19a24644f1864c482d5b9f775af1f7252884239a1",
    },
    Model {
        name: "Warlock.glb",
        sha256: "20533320e386d0f73d23273c6a39f62bdc32b8026ab875f11b1523645834f01e",
    },
    Model {
        name: "Rogue.glb",
        sha256: "976b8bfe78dcae32ed77ed408189d3665257df4459cf20bde3d3b2e9c8b82b32",
    },
    Model {
        name: "Rogue2.glb",
        sha256: "0d1c7fb85597d16942fa879a94dc89862d9278d4ad1ca2bd5585bfaaef3b92e0",
    },
    Model {
        name: "Summoner.glb",
        sha256: "1e3b207d886a6c97dadb33f3642d5b788a19505b9933ef9ef79745dfaaec8f32",
    },
    Model {
        name: "Summoner2.glb",
        sha256: "146059dff4ff344f95db05a7987d33ca3632a9fd755cd27a6837132d5c210f6c",
    },
    Model {
        name: "Summoner3.glb",
        sha256: "513af4b8eaf689ba7da74bdffec000f1a29e4ee2bdd6a00acf916e7576fc6ad2",
    },
    Model {
        name: "Summoner4.glb",
        sha256: "d45d4dc7ffd4583a5095437b7f8a7a2b2b551c1da92ed3d0c9d183c6a3f0cbaf",
    },
    Model {
        name: "Summoner5.glb",
        sha256: "5817887942490be83c24f1f185f001b55fdd8bad3ee68b281ddaca42f20b7c1c",
    },
    Model {
        name: "MartialArtist2.glb",
        sha256: "81292bf7e63554cbab59221eaeea883229cb2e2c1231514dd3e446357bd2f412",
    },
    Model {
        name: "MartialArtist3.glb",
        sha256: "b10e95ccb21c36f8851bffafac6b6c4e7f2b4efcc3bc7a3fa540d1d75279a286",
    },
    Model {
        name: "Aurorim Low.glb",
        sha256: "142ed79d1262e29f0a81b99678620e6d29d7022dd28e5ba2cf9e29c41ab8fc9b",
    },
    Model {
        name: "chicken.glb",
        sha256: "206dae6ec8ab47bbf68788cfee531a8cd8cf748ed9c9b78553fd5476bcc4bb8b",
    },
    Model {
        name: "goat.glb",
        sha256: "c2c5b384353c1bc18e3dec70b9fec7d3e35b9c3640d9b0cc98d1902400c58045",
    },
    Model {
        name: "pig.glb",
        sha256: "de25e2836e430c206acd0aaa55713612b0cbdea36a7c6bae395679ec06acad19",
    },
    Model {
        name: "rabbit.glb",
        sha256: "5979f1f25fd460e58287bb7ca48fe2fb69b7855d747666c8c5154666804f285e",
    },
    Model {
        name: "ridinghorse.glb",
        sha256: "5054f34f9059f0d592f34fc4589c6d9b33b25d6be6879c7b42b8399f928ec4a7",
    },
];

pub fn warrior(source: &Path, asset_root: &Path) -> io::Result<()> {
    copy_verified(
        source,
        &asset_root.join("tbc").join("warrior3.glb"),
        WARRIOR_SHA256,
    )
}

pub fn owned_models(source_dir: &Path, asset_root: &Path) -> io::Result<usize> {
    import_models(source_dir, asset_root, SOURCE_MODELS)?;
    Ok(SOURCE_MODELS.len())
}

fn import_models(source_dir: &Path, asset_root: &Path, models: &[Model<'_>]) -> io::Result<()> {
    let dest_dir = asset_root.join("tbc");
    for model in models {
        let source = source_dir.join(model.name);
        let dest = dest_dir.join(model.name.to_ascii_lowercase());
        verified_bytes(&source, model.sha256)?;
        match fs::read(&dest) {
            Ok(bytes) if digest(&bytes) != model.sha256 => {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    format!("refusing to overwrite {}", dest.display()),
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    for model in models {
        copy_verified(
            &source_dir.join(model.name),
            &dest_dir.join(model.name.to_ascii_lowercase()),
            model.sha256,
        )?;
    }
    Ok(())
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn verified_bytes(source: &Path, expected: &str) -> io::Result<Vec<u8>> {
    let bytes = fs::read(source).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("cannot read {}: {error}", source.display()),
        )
    })?;
    if digest(&bytes) != expected {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "source {} does not match the inventoried SHA-256",
                source.display()
            ),
        ));
    }
    Ok(bytes)
}

fn copy_verified(source: &Path, destination: &Path, expected: &str) -> io::Result<()> {
    let bytes = verified_bytes(source, expected)?;
    let parent = destination
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "destination has no parent"))?;
    fs::create_dir_all(parent)?;
    let mut file = match OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
    {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            let existing = fs::read(destination)?;
            if digest(&existing) == expected {
                return Ok(());
            }
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("refusing to overwrite {}", destination.display()),
            ));
        }
        Err(error) => return Err(error),
    };
    if let Err(error) = file.write_all(&bytes) {
        drop(file);
        fs::remove_file(destination)?;
        return Err(error);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verified_copy_is_idempotent_and_does_not_replace_other_files() {
        let dir = std::env::temp_dir().join(format!(
            "tbc-import-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let source = dir.join("source");
        let destination = dir.join("assets").join("model.glb");
        fs::write(&source, b"example model").unwrap();
        let hash = format!("{:x}", Sha256::digest(b"example model"));
        assert!(copy_verified(&source, &destination, "incorrect").is_err());
        assert!(!destination.exists());
        copy_verified(&source, &destination, &hash).unwrap();
        copy_verified(&source, &destination, &hash).unwrap();
        fs::write(&destination, b"other asset").unwrap();
        assert_eq!(
            copy_verified(&source, &destination, &hash)
                .unwrap_err()
                .kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(&destination).unwrap(), b"other asset");
        fs::remove_file(destination).unwrap();
        fs::remove_dir(dir.join("assets")).unwrap();
        fs::remove_file(source).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn batch_preflights_sources_and_destinations() {
        let dir = std::env::temp_dir().join(format!(
            "tbc-import-batch-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let source = dir.join("source");
        let root = dir.join("assets");
        fs::create_dir_all(&source).unwrap();
        let hash_a = digest(b"first");
        let hash_b = digest(b"second");
        let models = [
            Model {
                name: "A.glb",
                sha256: &hash_a,
            },
            Model {
                name: "B.glb",
                sha256: &hash_b,
            },
        ];
        fs::write(source.join("A.glb"), b"first").unwrap();
        assert!(import_models(&source, &root, &models).is_err());
        assert!(!root.exists());
        fs::write(source.join("B.glb"), b"second").unwrap();
        fs::create_dir_all(root.join("tbc")).unwrap();
        fs::write(root.join("tbc").join("b.glb"), b"other").unwrap();
        assert!(import_models(&source, &root, &models).is_err());
        assert!(!root.join("tbc").join("a.glb").exists());
        assert_eq!(fs::read(root.join("tbc").join("b.glb")).unwrap(), b"other");
        fs::remove_file(root.join("tbc").join("b.glb")).unwrap();
        import_models(&source, &root, &models).unwrap();
        import_models(&source, &root, &models).unwrap();
        assert_eq!(fs::read(root.join("tbc").join("a.glb")).unwrap(), b"first");
        assert_eq!(fs::read(root.join("tbc").join("b.glb")).unwrap(), b"second");
        fs::remove_file(root.join("tbc").join("a.glb")).unwrap();
        fs::remove_file(root.join("tbc").join("b.glb")).unwrap();
        fs::remove_dir(root.join("tbc")).unwrap();
        fs::remove_dir(root).unwrap();
        fs::remove_file(source.join("A.glb")).unwrap();
        fs::remove_file(source.join("B.glb")).unwrap();
        fs::remove_dir(source).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
