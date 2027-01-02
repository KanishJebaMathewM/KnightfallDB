use super::*;
use knightfall_storage::{NoFaults, publish_verified};

#[test]
fn provider_exclusion_and_collision_never_overwrite() {
    let temp = tempfile::tempdir().unwrap();
    let root = test_path(&temp).join("data");
    let mode = if cfg!(target_os = "linux") {
        Durability::DirectorySynced
    } else {
        Durability::ProcessCrash
    };
    let provider = Filesystem::init(&root, mode, Limits::default()).unwrap();
    assert!(matches!(
        Filesystem::open(&root, mode, Limits::default()),
        Err(Error::Busy)
    ));
    let id = Id::from_bytes([3; 16]);
    let staged = provider.stage_with_id(id, b"first", &NoFaults).unwrap();
    assert!(
        matches!(provider.stage_with_id(id, b"second", &NoFaults), Err(Error::Collision(existing)) if existing == id)
    );
    let object = provider.publish(staged, &NoFaults).unwrap();
    let staged = provider.stage_with_id(id, b"second", &NoFaults).unwrap();
    assert!(
        matches!(provider.publish(staged, &NoFaults), Err(Error::Collision(existing)) if existing == id)
    );
    assert_eq!(provider.read_range(&object, 1..4).unwrap(), b"irs");
    assert!("../../outside".parse::<Id>().is_err());
    drop(provider);
    let provider = Filesystem::open(&root, mode, Limits::default()).unwrap();
    assert_eq!(provider.read(&object).unwrap(), b"first");
}

#[test]
fn published_receipt_is_scoped_and_verified() {
    let temp = tempfile::tempdir().unwrap();
    let root = test_path(&temp).join("data");
    let limits = Limits {
        max_object_bytes: 4,
        max_staged_bytes: 4,
        ..Limits::default()
    };
    let provider = Filesystem::init(&root, Durability::ProcessCrash, limits).unwrap();
    let pending = provider.stage(b"abcd", &NoFaults).unwrap();
    assert!(matches!(provider.stage(b"x", &NoFaults), Err(Error::Limit)));
    drop(pending);
    let receipt = publish_verified(&provider, b"x", &NoFaults).unwrap();
    assert_eq!(provider.read(&receipt.object()).unwrap(), b"x");
    let second = Filesystem::init(
        &test_path(&temp).join("other"),
        Durability::ProcessCrash,
        limits,
    )
    .unwrap();
    assert!(matches!(
        second.read(&receipt.object()),
        Err(Error::WrongProvider)
    ));
}

#[cfg(unix)]
#[test]
fn symlink_instead_of_path_component_or_object_is_rejected() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let root = test_path(&temp).join("data");
    symlink(temp.path(), test_path(&temp).join("jump")).unwrap();
    assert!(matches!(
        Filesystem::init(
            &test_path(&temp).join("jump/target"),
            Durability::ProcessCrash,
            Limits::default()
        ),
        Err(Error::UnsafePath)
    ));
    let provider = Filesystem::init(&root, Durability::ProcessCrash, Limits::default()).unwrap();
    let receipt = publish_verified(&provider, b"x", &NoFaults).unwrap();
    let path = provider.object_path(receipt.object().id, false);
    fs::remove_file(&path).unwrap();
    symlink(test_path(&temp).join("missing"), &path).unwrap();
    assert!(matches!(
        provider.read(&receipt.object()),
        Err(Error::UnsafePath)
    ));
}

fn test_path(temp: &tempfile::TempDir) -> PathBuf {
    if cfg!(windows) {
        temp.path().to_path_buf()
    } else {
        temp.path().canonicalize().unwrap()
    }
}
