use imagegrid_storage::project::*;
use std::fs;
use std::io::{self, Read};

fn setup() -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let db = Project::create(&dir.path().join("project"), "p", "title").unwrap();
    (dir, db)
}
fn read(p: &Project, id: &str) -> Vec<u8> {
    let mut data = Vec::new();
    p.original(id).unwrap().read_to_end(&mut data).unwrap();
    data
}

#[test]
fn same_name_distinct_content_and_shared_bytes_survive_reopen() {
    let (dir, mut p) = setup();
    let a = p.store_original("a", "IMG_0001.jpg", &b"abc"[..]).unwrap();
    assert_eq!(
        a.digest,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let b = p
        .store_original("b", "IMG_0001.jpg", &b"other"[..])
        .unwrap();
    assert_ne!(a, b);
    let c = p.store_original("c", "copy.jpg", &b"abc"[..]).unwrap();
    assert_eq!(a, c);
    let root = dir.path().join("project");
    assert_eq!(fs::read_dir(root.join("objects")).unwrap().count(), 2);
    assert!(p.unreferenced().unwrap().is_empty());
    drop(p);
    let mut reader = Project::open(&root, Access::ReadOnly).unwrap();
    assert_eq!(read(&reader, "a"), b"abc");
    assert_eq!(read(&reader, "b"), b"other");
    assert_eq!(read(&reader, "c"), b"abc");
    assert!(matches!(
        reader.store_original("new", "test", &b"new"[..]),
        Err(Error::ReadOnly)
    ));
}

#[test]
fn damaged_content_is_detected_and_never_overwritten() {
    let (dir, mut p) = setup();
    let src = dir.path().join("source.jpg");
    fs::write(&src, b"data").unwrap();
    let blob = p
        .store_original("a", "a.jpg", fs::File::open(&src).unwrap())
        .unwrap();
    let file = dir.path().join("project/objects").join(blob.digest);
    fs::write(&file, b"oops").unwrap();
    assert!(matches!(p.original("a"), Err(Error::DamagedBlob)));
    assert!(matches!(
        p.store_original("b", "b.jpg", &b"data"[..]),
        Err(Error::DamagedBlob)
    ));
    assert!(matches!(p.original("b"), Err(Error::Missing)));
    assert_eq!(fs::read(file).unwrap(), b"oops");
    assert_eq!(fs::read(src).unwrap(), b"data");
    assert_eq!(p.metadata().unwrap().revision, 1);
}

#[test]
fn interrupted_copies_and_database_rollbacks_are_reported_without_cleanup() {
    struct Offline;
    impl Read for Offline {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::ErrorKind::UnexpectedEof.into())
        }
    }
    let (_dir, mut p) = setup();
    let stream = (&b"part"[..]).chain(Offline);
    assert!(p.store_original("id", "file", stream).is_err());
    assert_eq!(p.metadata().unwrap().revision, 0);
    assert!(matches!(p.original("id"), Err(Error::Missing)));
    let files = p.unreferenced().unwrap();
    assert_eq!(files.len(), 1);
    assert!(files[0].starts_with(".incoming-"));
    p.store_original("id", "file", &b"whole"[..]).unwrap();
    assert!(p.store_original("id", "file", &b"other"[..]).is_err());
    assert_eq!(read(&p, "id"), b"whole");
    assert_eq!(p.unreferenced().unwrap().len(), 2);
    assert_eq!(p.metadata().unwrap().revision, 1);
}

#[cfg(unix)]
#[test]
fn linked_store_and_linked_digest_cannot_touch_a_neighbor() {
    use std::os::unix::fs::symlink;
    let (dir, mut p) = setup();
    let objects = dir.path().join("project/objects");
    let neighbor = dir.path().join("archive");
    fs::create_dir(&neighbor).unwrap();
    fs::write(neighbor.join("backup"), b"keep").unwrap();
    symlink(&neighbor, &objects).unwrap();
    assert!(matches!(
        p.store_original("a", "file", &b"abc"[..]),
        Err(Error::UnsafePath)
    ));
    assert_eq!(fs::read_dir(&neighbor).unwrap().count(), 1);
    fs::remove_file(&objects).unwrap();
    fs::create_dir(&objects).unwrap();
    symlink(
        neighbor.join("backup"),
        objects.join("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
    )
    .unwrap();
    assert!(p.store_original("a", "file", &b"abc"[..]).is_err());
    assert_eq!(fs::read(neighbor.join("backup")).unwrap(), b"keep");
    assert_eq!(p.metadata().unwrap().revision, 0);
}

#[test]
fn storage_full_and_permission_denied_preserve_committed_originals() {
    struct Fault(io::ErrorKind);
    impl Read for Fault {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(self.0.into())
        }
    }
    for kind in [io::ErrorKind::StorageFull, io::ErrorKind::PermissionDenied] {
        let (tmp, mut p) = setup();
        p.store_original("a", "first", &b"first"[..]).unwrap();
        let stream = (&b"part"[..]).chain(Fault(kind));
        assert!(matches!(p.store_original("b","next",stream),Err(Error::Io(e)) if e.kind()==kind));
        drop(p);
        let reopened = Project::open(&tmp.path().join("project"), Access::ReadOnly).unwrap();
        assert_eq!(reopened.metadata().unwrap().revision, 1);
        assert_eq!(read(&reopened, "a"), b"first");
        assert!(matches!(reopened.original("b"), Err(Error::Missing)));
        assert_eq!(reopened.verify_originals().unwrap(), 1);
    }
}
