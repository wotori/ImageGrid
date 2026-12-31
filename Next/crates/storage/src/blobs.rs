//! Local originals are addressed exclusively by a digest, independently of source IDs.
//! Only files successfully published and rechecked can be registered in SQLite.
use crate::project::{Error, Project, advance};
use cap_std::fs::{Dir, OpenOptions};
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::io::{self, Read, Seek, Write};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blob {
    pub digest: String,
    pub bytes: u64,
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut s = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut s, "{byte:02x}").unwrap();
    }
    s
}

pub(crate) fn copy(mut reader: impl Read, mut sink: impl Write) -> Result<Blob, Error> {
    let mut sha = Sha256::new();
    let mut buf = [0; 65536];
    let mut bytes = 0;
    loop {
        let n = match reader.read(&mut buf) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            result => result?,
        };
        if n == 0 {
            break;
        }
        sink.write_all(&buf[..n])?;
        sha.update(&buf[..n]);
        bytes += n as u64;
    }
    sink.flush()?;
    Ok(Blob {
        digest: hex(&sha.finalize()),
        bytes,
    })
}

fn objects(root: &Dir, create: bool) -> Result<Dir, Error> {
    if create {
        match root.create_dir("objects") {
            Ok(()) => sync_dir(root)?,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e.into()),
        }
    }
    if !root.symlink_metadata("objects")?.is_dir() {
        return Err(Error::UnsafePath);
    }
    Ok(root.open_dir("objects")?)
}

fn sync_dir(_dir: &Dir) -> Result<(), Error> {
    #[cfg(unix)]
    _dir.try_clone()?.into_std_file().sync_all()?;
    Ok(())
}

fn checked_file(dir: &Dir, name: &str, expected: &Blob) -> Result<std::fs::File, Error> {
    if !dir.symlink_metadata(name)?.is_file() {
        return Err(Error::UnsafePath);
    }
    let mut file = dir.open(name)?.into_std();
    if copy(&mut file, io::sink())? != *expected {
        return Err(Error::DamagedBlob);
    }
    file.rewind()?;
    Ok(file)
}

fn valid_digest(name: &str) -> bool {
    name.len() == 64
        && name
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub(crate) fn verified(root: &Dir, blob: &Blob) -> Result<std::fs::File, Error> {
    if !valid_digest(&blob.digest) {
        return Err(Error::DamagedBlob);
    }
    checked_file(&objects(root, false)?, &blob.digest, blob)
}

pub(crate) fn register(db: &Connection, id: &str, name: &str, blob: &Blob) -> Result<(), Error> {
    let size = i64::try_from(blob.bytes).map_err(|_| Error::DamagedBlob)?;
    db.execute(
        "INSERT INTO blobs(digest,bytes) VALUES(?1,?2) ON CONFLICT(digest) DO NOTHING",
        params![blob.digest, size],
    )?;
    if db.query_row(
        "SELECT bytes FROM blobs WHERE digest=?1",
        [&blob.digest],
        |r| r.get::<_, i64>(0),
    )? != size
    {
        return Err(Error::DamagedBlob);
    }
    db.execute(
        "INSERT INTO originals(source_id,digest,name) VALUES(?1,?2,?3)",
        params![id, blob.digest, name],
    )?;
    Ok(())
}

impl Project {
    pub(crate) fn publish(&self, source: impl Read) -> Result<Blob, Error> {
        self.writable()?;
        let dir = objects(&self.root, true)?;
        static SERIAL: AtomicU64 = AtomicU64::new(0);
        let (temp, mut file) = loop {
            let name = format!(
                ".incoming-{}-{}",
                std::process::id(),
                SERIAL.fetch_add(1, Ordering::Relaxed)
            );
            match dir.open_with(&name, OpenOptions::new().create_new(true).write(true)) {
                Ok(f) => break (name, f),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.into()),
            }
        };
        // Failure leaves a discoverable candidate, never a live database reference.
        let blob = copy(source, &mut file)?;
        file.sync_all()?;
        drop(file);
        checked_file(&dir, &temp, &blob)?;
        match dir.hard_link(&temp, &dir, &blob.digest) {
            Ok(()) => (),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e.into()),
        }
        checked_file(&dir, &blob.digest, &blob)?;
        dir.remove_file(temp)?;
        sync_dir(&dir)?;
        Ok(blob)
    }

    /// Register a distinct source even when the file content already exists.
    pub fn store_original(
        &mut self,
        id: &str,
        name: &str,
        source: impl Read,
    ) -> Result<Blob, Error> {
        if id.is_empty() {
            return Err(Error::InvalidInput("Empty source ID".into()));
        }
        let blob = self.publish(source)?;
        let tx = self.write_tx()?;
        tx.execute("INSERT INTO sources(id) VALUES(?1)", [id])?;
        register(&tx, id, name, &blob)?;
        advance(&tx)?;
        tx.commit()?;
        Ok(blob)
    }

    pub fn original(&self, id: &str) -> Result<std::fs::File, Error> {
        let (digest, bytes): (String, i64) = self
            .db
            .query_row(
                "SELECT digest,bytes FROM originals JOIN blobs USING(digest) WHERE source_id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or(Error::Missing)?;
        verified(
            &self.root,
            &Blob {
                digest,
                bytes: bytes.try_into().map_err(|_| Error::DamagedBlob)?,
            },
        )
    }

    /// Report interrupted staging and orphaned content. This never performs garbage collection.
    pub fn unreferenced(&self) -> Result<Vec<String>, Error> {
        let dir = match objects(&self.root, false) {
            Err(Error::Io(e)) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            other => other?,
        };
        let mut files = Vec::new();
        let mut live = self.db.prepare("SELECT 1 FROM originals WHERE digest=?1")?;
        for entry in dir.entries()? {
            let entry = entry?;
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if entry.file_type()?.is_file()
                && (name.starts_with(".incoming-")
                    || (valid_digest(&name) && !live.exists([&name])?))
            {
                files.push(name);
            }
        }
        files.sort();
        Ok(files)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_write_then_full_disk_never_returns_a_blob() {
        struct Full(bool);
        impl Write for Full {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                if self.0 {
                    return Err(io::ErrorKind::StorageFull.into());
                }
                self.0 = true;
                Ok(1)
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        assert!(
            matches!(copy(&b"abc"[..],Full(false)),Err(Error::Io(e)) if e.kind()==io::ErrorKind::StorageFull)
        );
    }
}

#[cfg(test)]
mod crash {
    use crate::project::{Access, Error, Project};

    #[test]
    fn exit_between_object_and_database() {
        const KEY: &str = "IG_TEST_BLOB_CRASH_DIR";
        if let Some(dir) = std::env::var_os(KEY) {
            let p = Project::open(std::path::Path::new(&dir), Access::ReadWrite).unwrap();
            p.publish(&b"uncommitted"[..]).unwrap();
            std::process::exit(73)
        }
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("p");
        let mut p = Project::create(&path, "p", "Test").unwrap();
        let blob = p
            .store_original("first", "first", &b"original"[..])
            .unwrap();
        drop(p);
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "blobs::crash::exit_between_object_and_database"])
            .env(KEY, &path)
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(73));
        let p = Project::open(&path, Access::ReadWrite).unwrap();
        assert_eq!(p.metadata().unwrap().revision, 1);
        assert_eq!(p.verify_originals().unwrap(), 1);
        assert_eq!(
            std::fs::read(path.join("objects").join(blob.digest)).unwrap(),
            b"original"
        );
        assert!(matches!(p.original("second"), Err(Error::Missing)));
        assert_eq!(p.unreferenced().unwrap().len(), 1);
    }
}
