use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

const WARRIOR_SHA256: &str = "821ffa66753c301ce8c6ce86f94f03b66341a7f9bc01e10dff4ce88cff7a8687";

struct AssetFile<'a> {
    name: &'a str,
    sha256: &'a str,
}

const SOURCE_MODELS: &[AssetFile<'static>] = &[
    AssetFile {
        name: "Warrior.glb",
        sha256: "fdac52281cdc4c4aa86ee2f4919f9b580b4e0ecec9c49473243bed6242c2350c",
    },
    AssetFile {
        name: "Warrior3.glb",
        sha256: WARRIOR_SHA256,
    },
    AssetFile {
        name: "Mage.glb",
        sha256: "b98c043a8ed7fd4c599abea19a24644f1864c482d5b9f775af1f7252884239a1",
    },
    AssetFile {
        name: "Warlock.glb",
        sha256: "20533320e386d0f73d23273c6a39f62bdc32b8026ab875f11b1523645834f01e",
    },
    AssetFile {
        name: "Rogue.glb",
        sha256: "976b8bfe78dcae32ed77ed408189d3665257df4459cf20bde3d3b2e9c8b82b32",
    },
    AssetFile {
        name: "Rogue2.glb",
        sha256: "0d1c7fb85597d16942fa879a94dc89862d9278d4ad1ca2bd5585bfaaef3b92e0",
    },
    AssetFile {
        name: "Summoner.glb",
        sha256: "1e3b207d886a6c97dadb33f3642d5b788a19505b9933ef9ef79745dfaaec8f32",
    },
    AssetFile {
        name: "Summoner2.glb",
        sha256: "146059dff4ff344f95db05a7987d33ca3632a9fd755cd27a6837132d5c210f6c",
    },
    AssetFile {
        name: "Summoner3.glb",
        sha256: "513af4b8eaf689ba7da74bdffec000f1a29e4ee2bdd6a00acf916e7576fc6ad2",
    },
    AssetFile {
        name: "Summoner4.glb",
        sha256: "d45d4dc7ffd4583a5095437b7f8a7a2b2b551c1da92ed3d0c9d183c6a3f0cbaf",
    },
    AssetFile {
        name: "Summoner5.glb",
        sha256: "5817887942490be83c24f1f185f001b55fdd8bad3ee68b281ddaca42f20b7c1c",
    },
    AssetFile {
        name: "MartialArtist2.glb",
        sha256: "81292bf7e63554cbab59221eaeea883229cb2e2c1231514dd3e446357bd2f412",
    },
    AssetFile {
        name: "MartialArtist3.glb",
        sha256: "b10e95ccb21c36f8851bffafac6b6c4e7f2b4efcc3bc7a3fa540d1d75279a286",
    },
    AssetFile {
        name: "Aurorim Low.glb",
        sha256: "142ed79d1262e29f0a81b99678620e6d29d7022dd28e5ba2cf9e29c41ab8fc9b",
    },
    AssetFile {
        name: "chicken.glb",
        sha256: "206dae6ec8ab47bbf68788cfee531a8cd8cf748ed9c9b78553fd5476bcc4bb8b",
    },
    AssetFile {
        name: "goat.glb",
        sha256: "c2c5b384353c1bc18e3dec70b9fec7d3e35b9c3640d9b0cc98d1902400c58045",
    },
    AssetFile {
        name: "pig.glb",
        sha256: "de25e2836e430c206acd0aaa55713612b0cbdea36a7c6bae395679ec06acad19",
    },
    AssetFile {
        name: "rabbit.glb",
        sha256: "5979f1f25fd460e58287bb7ca48fe2fb69b7855d747666c8c5154666804f285e",
    },
    AssetFile {
        name: "ridinghorse.glb",
        sha256: "5054f34f9059f0d592f34fc4589c6d9b33b25d6be6879c7b42b8399f928ec4a7",
    },
];

const SOURCE_FONTS: &[AssetFile<'static>] = &[
    AssetFile {
        name: "Alegreya-400.ttf",
        sha256: "2f355df26680f857b950e338995b2945df5d5345dd4334fd61c60600d666fbb6",
    },
    AssetFile {
        name: "Alegreya-500.ttf",
        sha256: "3ae790f5b3f70bf2a9d990c07bbbfc22af476fb5835f309128f5978baf7a9bd6",
    },
    AssetFile {
        name: "Alegreya-700.ttf",
        sha256: "613bb372fa6f66a19ed652ea8eea88768ff4321d5eb03cf8b28a217ba8942fbf",
    },
    AssetFile {
        name: "AlegreyaSC-500.ttf",
        sha256: "61c7d16c4b3952c7129c77ef56eb540f3ea459867adbb4df0a95da07a44bf7cb",
    },
    AssetFile {
        name: "AlegreyaSC-700.ttf",
        sha256: "7ad21084a1bf53139200231d1b4e900e712cf3eccce9cca12de1657153e64911",
    },
    AssetFile {
        name: "Cinzel-400.ttf",
        sha256: "a0242f6698ae0d3220a29986a09274f9d1eddb4a24da4e50faf387fd1804eb7b",
    },
    AssetFile {
        name: "Cinzel-600.ttf",
        sha256: "5150b3609eeaaa9c6d7e093cb9b16ab8ec2f7110ddf0cbe751887e6f158398af",
    },
    AssetFile {
        name: "Cinzel-700.ttf",
        sha256: "2c6b1ff0d368efb73636700b69dbef707fa5602a06d085a4e91e5125082651f0",
    },
    AssetFile {
        name: "OFL_Alegreya.txt",
        sha256: "f6f60d5d4cf4f4b1fc4e41353c897a2f5a16e6396c0cd8fa8bdfd2f4586a9a68",
    },
    AssetFile {
        name: "OFL_AlegreyaSC.txt",
        sha256: "f6f60d5d4cf4f4b1fc4e41353c897a2f5a16e6396c0cd8fa8bdfd2f4586a9a68",
    },
    AssetFile {
        name: "OFL_Cinzel.txt",
        sha256: "f2b3029aba64c378bf0963b62945eee15e564fe4330b934c8f2eb058282b5e83",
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
    import_files(source_dir, &asset_root.join("tbc"), SOURCE_MODELS)?;
    Ok(SOURCE_MODELS.len())
}

pub fn fonts(source_dir: &Path, asset_root: &Path) -> io::Result<usize> {
    import_files(
        source_dir,
        &asset_root.join("tbc").join("fonts"),
        SOURCE_FONTS,
    )?;
    Ok(SOURCE_FONTS.len())
}

fn import_files(source_dir: &Path, dest_dir: &Path, files: &[AssetFile<'_>]) -> io::Result<()> {
    for model in files {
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
    for model in files {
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
            AssetFile {
                name: "A.glb",
                sha256: &hash_a,
            },
            AssetFile {
                name: "B.glb",
                sha256: &hash_b,
            },
        ];
        fs::write(source.join("A.glb"), b"first").unwrap();
        assert!(import_files(&source, &root.join("tbc"), &models).is_err());
        assert!(!root.exists());
        fs::write(source.join("B.glb"), b"second").unwrap();
        fs::create_dir_all(root.join("tbc")).unwrap();
        fs::write(root.join("tbc").join("b.glb"), b"other").unwrap();
        assert!(import_files(&source, &root.join("tbc"), &models).is_err());
        assert!(!root.join("tbc").join("a.glb").exists());
        assert_eq!(fs::read(root.join("tbc").join("b.glb")).unwrap(), b"other");
        fs::remove_file(root.join("tbc").join("b.glb")).unwrap();
        import_files(&source, &root.join("tbc"), &models).unwrap();
        import_files(&source, &root.join("tbc"), &models).unwrap();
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
