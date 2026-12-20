//! @file storage.rs
//! @brief Exclusive per-device S3 flash snapshots and offline maintenance.
use super::Opts;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// CLI policy. A store always requires an explicit device name.
#[derive(Default)]
pub struct Options {
    pub(super) root: Option<PathBuf>,
    pub(super) instance: Option<String>,
    pub(super) reset: bool,
    pub(super) erase: bool,
}
impl Options {
    pub(super) fn enabled(&self) -> bool {
        self.root.is_some() || self.instance.is_some() || self.reset || self.erase
    }
}

fn invalid(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

/// The stable lock survives replacement of the snapshot inode. The OS releases
/// it on exit even if the process dies without running destructors.
struct Store {
    dir: PathBuf,
    _lock: File,
}

// CRC-32 detects accidental corruption, not malicious modification.
fn checksum(bytes: &[u8]) -> u32 {
    let table: [u32; 256] = std::array::from_fn(|i| {
        let mut v = i as u32;
        for _ in 0..8 {
            v = (v >> 1) ^ if v & 1 == 0 { 0 } else { 0xedb88320 };
        }
        v
    });
    !bytes
        .iter()
        .fold(!0u32, |v, b| table[((v as u8) ^ b) as usize] ^ (v >> 8))
}

fn private_file(path: &Path) -> io::Result<File> {
    let mut opts = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.write(true).create_new(true).open(path)
}

impl Store {
    fn open(root: &Path, name: &str) -> io::Result<Self> {
        if name.is_empty()
            || name.len() > 64
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        {
            return Err(invalid(
                "use 1-64 ASCII letters, digits, underscores or hyphens for --instance",
            ));
        }
        let dir = root.join(name);
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.recursive(true).create(&dir)?;
        if !dir.symlink_metadata()?.is_dir() {
            return Err(invalid("instance must be a real directory"));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if dir.symlink_metadata()?.mode() & 0o077 != 0 {
                return Err(invalid("instance directory must be private (chmod 700)"));
            }
        }
        let lock_path = dir.join("flash.lock");
        if let Ok(meta) = lock_path.symlink_metadata() {
            if !meta.is_file() {
                return Err(invalid("lock must be a regular file"));
            }
        }
        let lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path)?;
        lock.try_lock()
            .map_err(|e| io::Error::other(format!("cannot lock instance: {e}")))?;
        Ok(Self { dir, _lock: lock })
    }

    fn load(&self, flash: &mut [u8]) -> io::Result<bool> {
        let path = self.dir.join("flash.lgs");
        let meta = match path.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
            other => other?,
        };
        if !meta.is_file() || meta.len() != flash.len() as u64 + 12 {
            return Err(invalid("invalid snapshot or flash capacity mismatch"));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if meta.mode() & 0o077 != 0 || meta.nlink() != 1 {
                return Err(invalid("snapshot must be private (chmod 600) with one link"));
            }
        }
        let mut input = File::open(path)?;
        let mut header = [0; 12];
        input.read_exact(&mut header)?;
        input.read_exact(flash)?;
        if &header[..8] != b"LGS3F001" || header[8..] != checksum(flash).to_le_bytes() {
            return Err(invalid("snapshot version or checksum mismatch"));
        }
        Ok(true)
    }

    fn save(&self, flash: &[u8]) -> io::Result<()> {
        // Only the lock holder may discard an interrupted transaction.
        let tmp = self.dir.join("flash.lgs.tmp");
        if let Err(e) = fs::remove_file(&tmp) {
            if e.kind() != io::ErrorKind::NotFound {
                return Err(e);
            }
        }
        let mut out = private_file(&tmp)?;
        out.write_all(b"LGS3F001")?;
        out.write_all(&checksum(flash).to_le_bytes())?;
        out.write_all(flash)?;
        out.sync_all()?;
        drop(out);
        fs::rename(tmp, self.dir.join("flash.lgs"))?;
        #[cfg(unix)]
        File::open(&self.dir)?.sync_all()?;
        Ok(())
    }
}

/// Validate the complete standard ESP partition layout before changing any bytes.
/// Data subtype 2 is NVS. Key partitions, boot selection and filesystems survive.
fn factory_reset(flash: &mut [u8]) -> io::Result<()> {
    let table = flash
        .get(0x8000..0x8c00)
        .ok_or_else(|| invalid("missing partition table"))?;
    let mut partitions = Vec::new();
    let mut end_marker = false;
    for entry in table.chunks_exact(32) {
        if entry == [0xff; 32] || (entry[..2] == [0xeb, 0xeb] && entry[2..16] == [0xff; 14]) {
            end_marker = true;
            break;
        }
        let start = u32::from_le_bytes(entry[4..8].try_into().unwrap()) as usize;
        let size = u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize;
        let end = start
            .checked_add(size)
            .ok_or_else(|| invalid("partition overflow"))?;
        if entry[..2] != [0xaa, 0x50]
            || start < 0x9000
            || size == 0
            || (start | size) & 4095 != 0
            || end > flash.len()
        {
            return Err(invalid("invalid partition entry"));
        }
        partitions.push((start, end, entry[2..4] == [1, 2]));
    }
    partitions.sort_unstable();
    if !end_marker
        || partitions.windows(2).any(|p| p[0].1 > p[1].0)
        || !partitions.iter().any(|p| p.2)
    {
        return Err(invalid(
            "unterminated, overlapping or missing NVS partition layout",
        ));
    }
    for (start, end, nvs) in partitions {
        if nvs {
            flash[start..end].fill(0xff);
        }
    }
    Ok(())
}

#[cfg(unix)]
fn install_shutdown(m: &mut esp32s3::Machine) -> io::Result<()> {
    use std::sync::atomic::{AtomicBool, Ordering};
    static STOP: AtomicBool = AtomicBool::new(false);
    extern "C" fn request(_: i32) {
        STOP.store(true, Ordering::Relaxed);
    }
    unsafe extern "C" {
        fn signal(sig: i32, handler: extern "C" fn(i32)) -> usize;
    }
    // SAFETY: the CLI owns the process. The handler has static lifetime and
    // only sets an atomic flag. All filesystem work runs on the machine thread.
    for sig in [2, 15] {
        if unsafe { signal(sig, request) } == usize::MAX {
            return Err(io::Error::last_os_error());
        }
    }
    m.shutdown = Some(&STOP);
    Ok(())
}

pub(super) fn run(mut o: Opts) -> io::Result<()> {
    let (Some(root), Some(name)) = (&o.storage.root, &o.storage.instance) else {
        return Err(invalid("supply both --flash-store DIR and --instance NAME"));
    };
    if !matches!(o.chip.as_str(), "s3" | "esp32s3")
        || o.cooja
        || o.coproc.is_some()
        || !o.web_compatible.is_empty()
    {
        return Err(invalid("requires a single S3 profile"));
    }
    if !matches!(o.flash_mb, None | Some(1 | 2 | 4 | 8 | 16)) {
        return Err(invalid(
            "supported persistent S3 capacities: 1, 2, 4, 8, 16 MiB",
        ));
    }
    let maintenance = o.storage.reset || o.storage.erase;
    let seeds = o.flash_image.is_some()
        || o.bootloader.is_some()
        || o.ptable.is_some()
        || o.app.is_some()
        || !o.flash_at.is_empty();
    if maintenance && (seeds || o.storage.reset == o.storage.erase) {
        return Err(invalid(
            "choose one offline operation, without firmware inputs",
        ));
    }
    let store = Store::open(root, name)?;
    let mut m = super::setup_s3(&o);
    let exists = store.load(&mut m.bus.flash)?;
    if maintenance {
        if !exists {
            return Err(invalid("no saved device"));
        }
        if o.storage.reset {
            factory_reset(&mut m.bus.flash)?;
        } else {
            m.bus.flash.fill(0xff);
        }
        store.save(&m.bus.flash)?;
        eprintln!("[flash] maintenance complete");
        return Ok(());
    }
    if exists && !m.bus.flash.iter().all(|b| *b == 0xff) {
        if seeds {
            eprintln!("[flash] resuming device, ignoring seed images");
        }
        o.flash_image = None;
        o.app = None;
        o.ptable = None;
        o.bootloader = None;
        o.flash_at.clear();
    }
    #[cfg(unix)]
    install_shutdown(&mut m)?;
    super::run_session(m, &o, |m| {
        store
            .save(&m.bus.flash)
            .unwrap_or_else(|e| super::usage_error(&format!("flash save failed: {e}")));
        eprintln!("[flash] snapshot saved");
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_validates_before_erasing_only_nvs() {
        let mut data = vec![0xff; 0x10000];
        data[0x9000..].fill(42);
        for (i, kind) in [[1, 2], [1, 4], [1, 2], [1, 0x82]].iter().enumerate() {
            let off = 0x8000 + 32 * i;
            data[off..off + 2].copy_from_slice(&[0xaa, 0x50]);
            data[off + 2..off + 4].copy_from_slice(kind);
            data[off + 4..off + 8].copy_from_slice(&(0x9000 + 4096 * i as u32).to_le_bytes());
            data[off + 8..off + 12].copy_from_slice(&4096u32.to_le_bytes());
        }
        for bad in [0, 0x8000, 0xb000, 0xc001, 0x10000, u32::MAX] {
            let mut broken = data.clone();
            broken[0x8064..0x8068].copy_from_slice(&bad.to_le_bytes());
            let original = broken.clone();
            assert!(factory_reset(&mut broken).is_err());
            assert_eq!(broken, original);
        }
        let mut expected = data.clone();
        expected[0x9000..0xa000].fill(0xff);
        expected[0xb000..0xc000].fill(0xff);
        factory_reset(&mut data).unwrap();
        assert_eq!(data, expected);
    }

    #[test]
    fn interrupted_replacement_retains_last_complete_snapshot() {
        let root = std::env::temp_dir().join(format!(
            "lgs-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let store = Store::open(&root, "one").unwrap();
        store.save(b"saved").unwrap();
        let tmp = store.dir.join("flash.lgs.tmp");
        fs::create_dir(&tmp).unwrap();
        assert!(store.save(b"other").is_err());
        fs::remove_dir(&tmp).unwrap();
        fs::write(&tmp, b"par").unwrap();
        let mut buf = [0; 5];
        assert!(store.load(&mut buf).unwrap());
        assert_eq!(&buf, b"saved");
        store.save(b"other").unwrap();
        assert!(store.load(&mut buf).unwrap());
        assert_eq!(&buf, b"other");
        drop(store);
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(all(test, unix))]
#[test]
fn reject_exposed_store_and_snapshot_aliases() {
    use std::os::unix::fs::PermissionsExt;
    let root = std::env::temp_dir().join(format!("lgs-mode-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let store = Store::open(&root, "test").unwrap();
    store.save(b"test").unwrap();
    let file = store.dir.join("flash.lgs");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(store.load(&mut [0; 4]).is_err());
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    fs::hard_link(&file, root.join("alias")).unwrap();
    assert!(store.load(&mut [0; 4]).is_err());
    fs::set_permissions(&store.dir, fs::Permissions::from_mode(0o755)).unwrap();
    drop(store);
    assert!(Store::open(&root, "test").is_err());
    fs::remove_dir_all(root).unwrap();
}
