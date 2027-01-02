use std::{
    io::{self, Cursor},
    path::{Path, PathBuf},
    sync::Barrier,
    thread,
};

use knightfall_catalog::{ArchiveProfile, Catalog, Error, Limits, Put};
use knightfall_filesystem::{Filesystem, Limits as FsLimits};
use knightfall_format::{
    ArchiveErrorKind, MIN_CHUNK_LEN,
    profile::{ArchiveKey, Compression, ProfileOptions},
};
use knightfall_storage::{Checkpoint, Durability, Faults, Id, NoFaults};

use redb::ReadableTable;

type Store = Catalog<Filesystem>;

fn mode() -> Durability {
    if cfg!(target_os = "linux") {
        Durability::DirectorySynced
    } else {
        Durability::ProcessCrash
    }
}

fn init() -> (tempfile::TempDir, PathBuf, Store) {
    let temp = tempfile::tempdir().unwrap();
    let root = test_path(&temp).join("store");
    let fs = Filesystem::init(&root, mode(), FsLimits::default()).unwrap();
    let path = fs.catalog_path(true).unwrap();
    let store = Store::init(&path, fs, Limits::default()).unwrap();
    store.provider().sync_catalog_directory().unwrap();
    (temp, root, store)
}

fn reopen(root: &Path) -> Store {
    let fs = Filesystem::open(root, mode(), FsLimits::default()).unwrap();
    Store::open(&fs.catalog_path(false).unwrap(), fs, Limits::default()).unwrap()
}

fn request(name: &str, expected: u64, id: u8) -> Put<'_> {
    Put {
        name,
        expected,
        id: Id::from_bytes([id; 16]),
        profile: ArchiveProfile::RawV1 {
            chunk_size: MIN_CHUNK_LEN,
        },
    }
}

fn put(
    store: &Store,
    req: Put<'_>,
    payload: &[u8],
    key: Option<&ArchiveKey>,
    faults: &dyn Faults,
) -> knightfall_catalog::Result<knightfall_catalog::Published> {
    store.put(
        req,
        Cursor::new(payload),
        |fs| Ok(fs.scratch()?),
        key,
        faults,
    )
}

fn recover(store: &Store, name: &str, version: Option<u64>, key: Option<&ArchiveKey>) -> Vec<u8> {
    let mut output = Vec::new();
    store
        .snapshot(name, version, key)
        .unwrap()
        .recover(&mut output, key)
        .unwrap();
    output
}

struct Fail(Checkpoint);
impl Faults for Fail {
    fn check(&self, point: Checkpoint) -> knightfall_storage::Result<()> {
        if self.0 == point {
            return Err(knightfall_storage::Error::Injected(point));
        }
        Ok(())
    }
}

#[test]
fn every_failure_keeps_the_prior_head_and_retryability() {
    let (_temp, root, mut store) = init();
    let name = "team/item";
    put(&store, request(name, 0, 1), b"original", None, &NoFaults).unwrap();
    let points = [
        Checkpoint::Pending,
        Checkpoint::Stage,
        Checkpoint::PartialWrite,
        Checkpoint::FileSync,
        Checkpoint::Link,
        Checkpoint::Verify,
        Checkpoint::Transaction,
        Checkpoint::Manifest,
        Checkpoint::Head,
        Checkpoint::Commit,
        Checkpoint::Response,
    ];
    for (index, point) in points.into_iter().enumerate() {
        let head = index as u64 + 1;
        let req = request(name, head, index as u8 + 2);
        let data = [req.id.bytes()[0]; 23];
        assert!(matches!(put(&store, req, &data, None, &Fail(point)),
            Err(Error::Storage(knightfall_storage::Error::Injected(actual))) if actual == point));
        drop(store);
        store = reopen(&root);
        let visible = if point == Checkpoint::Response {
            head + 1
        } else {
            head
        };
        assert_eq!(
            store.snapshot(name, None, None).unwrap().info().version,
            visible
        );
        assert_eq!(recover(&store, name, Some(1), None), b"original");
        let result = put(&store, req, &data, None, &NoFaults).unwrap();
        assert_eq!(result.version, head + 1);
        assert_eq!(result.repeated, point == Checkpoint::Response);
        assert!(put(&store, req, &data, None, &NoFaults).unwrap().repeated);
        assert!(matches!(
            put(&store, req, b"changed", None, &NoFaults),
            Err(Error::Idempotency)
        ));
        assert_eq!(recover(&store, name, None, None), data);
    }
    assert_eq!(store.versions(name, 0, 100).unwrap().len(), 12);
    assert_eq!(store.candidates(100).unwrap().len(), 5);
}

#[test]
fn round_trips_every_profile_and_exports_exact_archive_bytes() {
    let (temp, root, store) = init();
    let key = ArchiveKey::from_bytes([7; 32]);
    let wrong = ArchiveKey::from_bytes([8; 32]);
    let mut data = vec![b'q'; MIN_CHUNK_LEN as usize + 29];
    data[..15].copy_from_slice(b"multi-chunk kf!");
    let cases = [
        ("empty", Compression::Off, false, &[][..]),
        ("clear", Compression::Off, false, &b"plain v2"[..]),
        (
            "compressed",
            Compression::Zstd { level: 3 },
            false,
            &data[..],
        ),
        ("encrypted", Compression::Off, true, &b"sealed"[..]),
        ("both", Compression::Auto { level: 3 }, true, &data[..]),
        ("empty-sealed", Compression::Off, true, &[][..]),
    ];
    for (index, (name, compression, encrypted, payload)) in cases.into_iter().enumerate() {
        let mut req = request(name, 0, index as u8);
        req.profile = ArchiveProfile::V2(ProfileOptions {
            chunk_size: MIN_CHUNK_LEN,
            compression,
        });
        let key = encrypted.then_some(&key);
        let report = put(&store, req, payload, key, &NoFaults).unwrap().report;
        let snapshot = store.snapshot(name, None, key).unwrap();
        assert_eq!(report.payload_len, payload.len() as u64);
        let mut archive = Vec::new();
        assert_eq!(snapshot.export(&mut archive).unwrap(), report.archive_len);
        let path = test_path(&temp).join(format!("{name}.kfdb"));
        let recovered = test_path(&temp).join(format!("{name}.bin"));
        std::fs::write(&path, archive).unwrap();
        knightfall_format::profile::decode_file(&path, &recovered, key, &Limits::default().format)
            .unwrap();
        assert_eq!(std::fs::read(recovered).unwrap(), payload);
        if encrypted {
            assert!(
                matches!(store.snapshot(name, None, Some(&wrong)), Err(Error::Archive(e)) if e.kind() == ArchiveErrorKind::Authentication)
            );
            assert!(
                matches!(snapshot.recover(&mut io::sink(), None), Err(Error::Archive(e)) if e.kind() == ArchiveErrorKind::KeyRequired)
            );
        }
    }
    drop(store);
    let store = reopen(&root);
    assert_eq!(recover(&store, "both", None, Some(&key)), data);
    assert_eq!(recover(&store, "empty-sealed", None, Some(&key)), b"");
}

struct Gate {
    waiting: Barrier,
    release: Barrier,
}
impl Gate {
    fn new() -> Self {
        Self {
            waiting: Barrier::new(2),
            release: Barrier::new(2),
        }
    }
}
impl Faults for Gate {
    fn check(&self, point: Checkpoint) -> knightfall_storage::Result<()> {
        if point == Checkpoint::Transaction {
            self.waiting.wait();
            self.release.wait();
        }
        Ok(())
    }
}

#[test]
fn conflicting_writers_do_not_advance_pinned_readers() {
    let (_temp, _root, store) = init();
    put(&store, request("item", 0, 1), b"first", None, &NoFaults).unwrap();
    let read = store.snapshot("item", None, None).unwrap();
    let gate = Gate::new();
    thread::scope(|scope| {
        let slow = scope.spawn(|| put(&store, request("item", 1, 2), b"slow", None, &gate));
        gate.waiting.wait();
        let fast = put(&store, request("item", 1, 3), b"fast", None, &NoFaults);
        let mut pinned = Vec::new();
        let read = read.recover(&mut pinned, None);
        gate.release.wait();
        assert!(matches!(
            slow.join().unwrap(),
            Err(Error::Conflict {
                expected: 1,
                actual: 2
            })
        ));
        assert_eq!(fast.unwrap().version, 2);
        read.unwrap();
        assert_eq!(pinned, b"first");
    });
    assert_eq!(recover(&store, "item", None, None), b"fast");
}

#[test]
fn retries_supersede_old_generations_and_cancellation_is_persistent() {
    let (_temp, root, store) = init();
    let retry = request("item", 0, 1);
    let gate = Gate::new();
    thread::scope(|scope| {
        let old = scope.spawn(|| put(&store, retry, b"same", None, &gate));
        gate.waiting.wait();
        let current = put(&store, retry, b"same", None, &NoFaults);
        gate.release.wait();
        assert!(matches!(old.join().unwrap(), Err(Error::Stale)));
        assert_eq!(current.unwrap().version, 1);
    });
    let cancel = request("other", 0, 2);
    let gate = Gate::new();
    thread::scope(|scope| {
        let task = scope.spawn(|| put(&store, cancel, b"other", None, &gate));
        gate.waiting.wait();
        let result = store.cancel(cancel.id);
        gate.release.wait();
        assert!(matches!(task.join().unwrap(), Err(Error::Stale)));
        result.unwrap();
    });
    drop(store);
    let store = reopen(&root);
    assert!(
        put(&store, retry, b"same", None, &NoFaults)
            .unwrap()
            .repeated
    );
    assert!(matches!(
        put(&store, cancel, b"other", None, &NoFaults),
        Err(Error::Cancelled)
    ));
    assert_eq!(store.list(None, 100).unwrap().len(), 1);
}

#[test]
fn independent_writers_and_pagination() {
    let (_temp, _root, store) = init();
    let installed = thread::scope(|scope| {
        (0..4)
            .map(|id| {
                let store = &store;
                scope.spawn(move || {
                    let name = format!("team/{id}");
                    put(store, request(&name, 0, id), &[], None, &NoFaults)
                        .unwrap()
                        .version
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect::<Vec<_>>()
    });
    assert_eq!(installed, [1; 4]);
    assert_eq!(store.list(Some("team/1"), 1).unwrap()[0].name, "team/2");
    assert!(matches!(
        store.snapshot("../item", None, None),
        Err(Error::InvalidName)
    ));
}

#[test]
fn committed_corruption_is_typed_and_catalog_revision_is_checked() {
    let (_temp, root, store) = init();
    put(&store, request("item", 0, 1), b"original", None, &NoFaults).unwrap();
    let path = std::fs::read_dir(root.join("objects"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[0] ^= 1;
    std::fs::write(&path, bytes).unwrap();
    let snapshot = store.snapshot("item", None, None).unwrap();
    assert!(matches!(
        snapshot.recover(&mut io::sink(), None),
        Err(Error::Storage(knightfall_storage::Error::Integrity(_)))
    ));
    std::fs::remove_file(path).unwrap();
    assert!(matches!(
        snapshot.export(&mut io::sink()),
        Err(Error::Storage(knightfall_storage::Error::Missing(_)))
    ));
    drop(store);
    let fs = Filesystem::open(&root, mode(), FsLimits::default()).unwrap();
    let path = fs.catalog_path(false).unwrap();
    let db = redb::Database::open(&path).unwrap();
    let tx = db.begin_write().unwrap();
    {
        let mut versions = tx
            .open_table(redb::TableDefinition::<&[u8], &[u8]>::new("versions"))
            .unwrap();
        let mut key = b"item\0".to_vec();
        key.extend(1u64.to_be_bytes());
        let mut record = versions
            .get(key.as_slice())
            .unwrap()
            .unwrap()
            .value()
            .to_vec();
        record[18] ^= 1; // First byte of the detached header.
        versions.insert(key.as_slice(), record.as_slice()).unwrap();
    }
    tx.commit().unwrap();
    drop(db);
    let store = Store::open(&path, fs, Limits::default()).unwrap();
    assert!(matches!(
        store.snapshot("item", None, None),
        Err(Error::Corrupt)
    ));
    drop(store);
    let fs = Filesystem::open(&root, mode(), FsLimits::default()).unwrap();
    let db = redb::Database::open(&path).unwrap();
    let tx = db.begin_write().unwrap();
    tx.open_table(redb::TableDefinition::<u8, &[u8]>::new("meta"))
        .unwrap()
        .insert(1, [255].as_slice())
        .unwrap();
    tx.commit().unwrap();
    drop(db);
    assert!(matches!(
        Store::open(&path, fs, Limits::default()),
        Err(Error::UnsupportedVersion(255))
    ));
}

fn test_path(temp: &tempfile::TempDir) -> PathBuf {
    if cfg!(windows) {
        temp.path().to_path_buf()
    } else {
        temp.path().canonicalize().unwrap()
    }
}
