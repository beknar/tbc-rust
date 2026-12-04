use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

const WARRIOR_SHA256: &str = "821ffa66753c301ce8c6ce86f94f03b66341a7f9bc01e10dff4ce88cff7a8687";

pub fn warrior(source: &Path, asset_root: &Path) -> io::Result<()> {
    copy_verified(
        source,
        &asset_root.join("tbc").join("warrior3.glb"),
        WARRIOR_SHA256,
    )
}

fn copy_verified(source: &Path, destination: &Path, expected: &str) -> io::Result<()> {
    let bytes = fs::read(source)?;
    if format!("{:x}", Sha256::digest(&bytes)) != expected {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "source does not match the inventoried Warrior3 GLB SHA-256",
        ));
    }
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
            if format!("{:x}", Sha256::digest(&existing)) == expected {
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
}
