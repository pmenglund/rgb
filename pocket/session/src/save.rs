//! Private battery files for the local owner. The emulation worker never opens files.
use crate::SAVE_RAM_BYTES;
use rustix::{
    fs::{
        AtFlags, FlockOperation, Mode, OFlags, RenameFlags, flock, fsync, mkdirat, open, openat,
        renameat, renameat_with, unlinkat,
    },
    io::Errno,
    process::geteuid,
};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, Read, Write},
    os::unix::fs::MetadataExt,
    path::{Component, Path},
};

const MAGIC: &[u8; 8] = b"RGBSAVE\x01";
const HEADER: usize = MAGIC.len() + 32;
const FILE_BYTES: usize = HEADER + SAVE_RAM_BYTES + 32;
const DATA: &str = "battery.sav";
const DIRECTORY: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);
const FILE: OFlags = OFlags::NOFOLLOW
    .union(OFlags::NONBLOCK)
    .union(OFlags::CLOEXEC);
const DIR_MODE: Mode = Mode::RWXU;
const FILE_MODE: Mode = Mode::RUSR.union(Mode::WUSR);

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn identity(hash: &str) -> io::Result<[u8; 32]> {
    if hash.len() != 64
        || !hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(invalid());
    }
    let mut id = [0; 32];
    for (i, byte) in id.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hash[i * 2..i * 2 + 2], 16).map_err(|_| invalid())?;
    }
    Ok(id)
}

pub fn encode(rom_sha256: &str, ram: &[u8; SAVE_RAM_BYTES]) -> io::Result<Vec<u8>> {
    let mut out = Vec::with_capacity(FILE_BYTES);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&identity(rom_sha256)?);
    out.extend_from_slice(ram);
    out.extend_from_slice(&Sha256::digest(&out));
    Ok(out)
}

fn decode(bytes: &[u8], rom: &[u8; 32]) -> io::Result<[u8; SAVE_RAM_BYTES]> {
    if bytes.len() != FILE_BYTES
        || &bytes[..MAGIC.len()] != MAGIC
        || &bytes[MAGIC.len()..HEADER] != rom
        || bytes[FILE_BYTES - 32..] != Sha256::digest(&bytes[..FILE_BYTES - 32])[..]
    {
        return Err(invalid());
    }
    Ok(bytes[HEADER..HEADER + SAVE_RAM_BYTES].try_into().unwrap())
}

fn private(file: &File, directory: bool) -> io::Result<()> {
    let meta = file.metadata()?;
    let kind_matches = if directory {
        meta.is_dir()
    } else {
        meta.is_file() && meta.nlink() == 1
    };
    if !kind_matches || meta.uid() != geteuid().as_raw() || meta.mode() & 0o077 != 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

fn read_file(file: File) -> io::Result<Vec<u8>> {
    private(&file, false)?;
    if file.metadata()?.len() != FILE_BYTES as u64 {
        return Err(invalid());
    }
    let mut bytes = Vec::with_capacity(FILE_BYTES);
    file.take(FILE_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn absolute_directory(path: &Path) -> io::Result<File> {
    let mut parts = path.components();
    if parts.next() != Some(Component::RootDir) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut dir = File::from(open("/", DIRECTORY, Mode::empty())?);
    for part in parts {
        let Component::Normal(name) = part else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        dir = File::from(openat(&dir, name, DIRECTORY, Mode::empty())?);
    }
    Ok(dir)
}

/// Read a private, read-only copy from an explicit path supplied to a trusted player.
pub fn read_copy(path: &Path, rom_sha256: &str) -> io::Result<[u8; SAVE_RAM_BYTES]> {
    decode(&read_file(open_copy(path)?)?, &identity(rom_sha256)?)
}

fn open_copy(path: &Path) -> io::Result<File> {
    let parent = path.parent().ok_or_else(invalid)?;
    let name = path.file_name().ok_or_else(invalid)?;
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    let dir = absolute_directory(&std::path::absolute(parent)?)?;
    Ok(File::from(openat(
        &dir,
        name,
        FILE | OFlags::RDONLY,
        Mode::empty(),
    )?))
}

fn subdirectory(parent: &File, name: &str) -> io::Result<File> {
    let created = match mkdirat(parent, name, DIR_MODE) {
        Ok(()) => true,
        Err(Errno::EXIST) => false,
        Err(e) => return Err(e.into()),
    };
    let dir = File::from(openat(parent, name, DIRECTORY, Mode::empty())?);
    private(&dir, true)?;
    if created {
        fsync(parent)?;
    }
    Ok(dir)
}

pub struct Store {
    directory: File,
    _lock: File,
    rom: String,
    persisted: Option<[u8; SAVE_RAM_BYTES]>,
    // Tracks a rename that succeeded even if the directory sync failed.
    needs_sync: bool,
}

impl Store {
    /// Open one private writer below a caller-selected Application Support directory.
    /// A lock file remains to keep all opens contending for the same inode.
    pub fn open(application_support: &Path, rom_sha256: &str) -> io::Result<Self> {
        let rom = identity(rom_sha256)?;
        let base = absolute_directory(application_support)?;
        let pocket = subdirectory(&base, "RGB Pocket Saves")?;
        let directory = subdirectory(&pocket, rom_sha256)?;
        let lock = File::from(openat(
            &directory,
            "writer.lock",
            FILE | OFlags::RDWR | OFlags::CREATE,
            FILE_MODE,
        )?);
        private(&lock, false)?;
        flock(&lock, FlockOperation::NonBlockingLockExclusive)?;
        let persisted = Self::read(&directory, &rom)?;
        Ok(Self {
            directory,
            _lock: lock,
            rom: rom_sha256.into(),
            persisted,
            needs_sync: false,
        })
    }

    pub fn initial(&self) -> Option<&[u8; SAVE_RAM_BYTES]> {
        self.persisted.as_ref()
    }

    pub fn verify_current(&self) -> io::Result<()> {
        self.unchanged()
    }

    pub fn read_replay_copy(&self, path: &Path) -> io::Result<[u8; SAVE_RAM_BYTES]> {
        let copy = open_copy(path)?;
        let selected = copy.metadata()?;
        match openat(&self.directory, DATA, FILE | OFlags::RDONLY, Mode::empty()) {
            Ok(fd) => {
                let live = File::from(fd).metadata()?;
                if (live.dev(), live.ino()) == (selected.dev(), selected.ino()) {
                    return Err(invalid());
                }
            }
            Err(Errno::NOENT) => {}
            Err(e) => return Err(e.into()),
        }
        decode(&read_file(copy)?, &identity(&self.rom)?)
    }

    fn read(dir: &File, rom: &[u8; 32]) -> io::Result<Option<[u8; SAVE_RAM_BYTES]>> {
        let file = match openat(dir, DATA, FILE | OFlags::RDONLY, Mode::empty()) {
            Ok(fd) => File::from(fd),
            Err(Errno::NOENT) => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        decode(&read_file(file)?, rom).map(Some)
    }

    fn unchanged(&self) -> io::Result<()> {
        if Self::read(&self.directory, &identity(&self.rom)?)? != self.persisted {
            return Err(invalid());
        }
        Ok(())
    }

    fn write(
        &mut self,
        image: &[u8; SAVE_RAM_BYTES],
        before_install: impl FnOnce() -> io::Result<()>,
    ) -> io::Result<()> {
        self.unchanged()?;
        if self.persisted.as_ref() == Some(image) {
            return self.sync_directory();
        }
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).map_err(|_| io::Error::other("random source unavailable"))?;
        let name = format!(".battery-{:032x}.tmp", u128::from_le_bytes(nonce));
        let fd = openat(
            &self.directory,
            name.as_str(),
            FILE | OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL,
            FILE_MODE,
        )?;
        let mut file = File::from(fd);
        let result = (|| {
            file.write_all(&encode(&self.rom, image)?)?;
            file.sync_all()?;
            #[cfg(target_vendor = "apple")]
            rustix::fs::fcntl_fullfsync(&file)?;
            before_install()?;
            self.unchanged()?;
            if self.persisted.is_some() {
                renameat(&self.directory, name.as_str(), &self.directory, DATA)?;
            } else {
                renameat_with(
                    &self.directory,
                    name.as_str(),
                    &self.directory,
                    DATA,
                    RenameFlags::NOREPLACE,
                )?;
            }
            self.persisted = Some(*image);
            self.needs_sync = true;
            self.sync_directory()
        })();
        if result.is_err() {
            let _ = unlinkat(&self.directory, name.as_str(), AtFlags::empty());
        }
        result
    }

    fn sync_directory(&mut self) -> io::Result<()> {
        if self.needs_sync {
            fsync(&self.directory)?;
            self.needs_sync = false;
        }
        Ok(())
    }

    /// Install a completed transaction. The caller serializes sends by session generation.
    pub fn flush(&mut self, image: &[u8; SAVE_RAM_BYTES]) -> io::Result<()> {
        self.write(image, || Ok(()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::DirBuilderExt, process::Command};

    #[test]
    fn process_exit_between_durable_write_and_rename_preserves_previous_image() {
        const TEST_PATH: &str = "RGB_MC12_INTERRUPTED_SAVE_TEST_PATH";
        let rom = "ab".repeat(32);
        if let Some(path) = std::env::var_os(TEST_PATH) {
            let mut store = Store::open(Path::new(&path), &rom).unwrap();
            store
                .write(&[7; SAVE_RAM_BYTES], || std::process::exit(87))
                .unwrap();
            panic!("the child must exit before rename");
        }
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).unwrap();
        let dir = std::env::temp_dir().canonicalize().unwrap().join(format!(
            "pocket-interruption-{:032x}",
            u128::from_le_bytes(nonce)
        ));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let old = [3; SAVE_RAM_BYTES];
        Store::open(&dir, &rom).unwrap().flush(&old).unwrap();
        let exit = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "save::tests::process_exit_between_durable_write_and_rename_preserves_previous_image"])
            .env(TEST_PATH, &dir)
            .output().unwrap();
        assert_eq!(exit.status.code(), Some(87));
        let mut reopened = Store::open(&dir, &rom).unwrap();
        assert_eq!(reopened.initial(), Some(&old));
        let new = [9; SAVE_RAM_BYTES];
        reopened.flush(&new).unwrap();
        drop(reopened);
        assert_eq!(Store::open(&dir, &rom).unwrap().initial(), Some(&new));
        fs::remove_dir_all(dir).unwrap();
    }
}
