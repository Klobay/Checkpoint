//! The object store: each distinct file body kept once, named by its SHA-256 and
//! zlib-compressed, at `<dir>/<first two hex digits>/<hash>`. Versions in the vault
//! list the hashes of their files, so a file that didn't change between backups
//! takes no extra space.

use std::collections::HashSet;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use sha2::{Digest, Sha256};

use crate::{Error, Result};

pub const DIR: &str = "objects";
const TEMP_PREFIX: &str = "tmp-";

pub struct ObjectStore {
    dir: PathBuf,
}

impl ObjectStore {
    pub fn new(dir: PathBuf) -> ObjectStore {
        ObjectStore { dir }
    }

    pub fn path(&self, hash: &str) -> PathBuf {
        let hash = hash.to_ascii_lowercase();
        self.dir.join(hash.get(..2).unwrap_or("00")).join(hash)
    }

    /// Store a file's contents. Returns its hash and size in bytes. Writes go to a
    /// temp file first, so a crash never leaves a half-written object under a hash.
    pub fn put_file(&self, src: &Path) -> Result<(String, u64)> {
        let mut input = File::open(src).map_err(|e| Error::msg(format!("Couldn't read {}. {}", src.display(), crate::explain::io(&e))))?;
        self.put_reader(&mut input)
    }

    /// Store everything `input` yields (see [`ObjectStore::put_file`]).
    pub fn put_reader(&self, input: &mut dyn Read) -> Result<(String, u64)> {
        std::fs::create_dir_all(&self.dir)?;
        let tmp = self.dir.join(format!("{TEMP_PREFIX}{}", uuid::Uuid::new_v4().simple()));
        let written = (|| -> Result<(String, u64)> {
            let mut enc = ZlibEncoder::new(File::create(&tmp)?, Compression::default());
            let mut hasher = Sha256::new();
            let mut buf = vec![0u8; 256 * 1024];
            let mut size = 0u64;
            loop {
                let n = input.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                hasher.update(&buf[..n]);
                enc.write_all(&buf[..n])?;
                size += n as u64;
            }
            enc.finish()?.sync_all()?;
            Ok((hex::encode(hasher.finalize()), size))
        })();
        let (hash, size) = match written {
            Ok(v) => v,
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                return Err(e);
            }
        };
        let dest = self.path(&hash);
        if dest.is_file() {
            let _ = std::fs::remove_file(&tmp);
            // Mark it as in use now, so a cleanup running alongside leaves it alone.
            touch(&dest);
        } else {
            std::fs::create_dir_all(dest.parent().unwrap_or(&self.dir))?;
            if let Err(e) = std::fs::rename(&tmp, &dest) {
                let _ = std::fs::remove_file(&tmp);
                // Another backup stored the same contents a moment ago: that copy will do.
                if !dest.is_file() {
                    return Err(e.into());
                }
            }
        }
        Ok((hash, size))
    }

    /// Whether the object is here. It then counts as just used, so a cleanup leaves it.
    pub fn keep(&self, hash: &str) -> bool {
        let path = self.path(hash);
        let here = path.is_file();
        if here {
            touch(&path);
        }
        here
    }

    /// Whether the object can be read and holds what its name says.
    pub fn is_intact(&self, hash: &str) -> bool {
        let Ok(mut input) = self.open(hash) else { return false };
        let mut hasher = Sha256::new();
        io::copy(&mut input, &mut hasher).is_ok() && hex::encode(hasher.finalize()).eq_ignore_ascii_case(hash)
    }

    /// The contents of an object, decompressed. Callers check the hash themselves.
    pub fn open(&self, hash: &str) -> Result<Box<dyn Read>> {
        let path = self.path(hash);
        let file = File::open(&path).map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                Error::msg(format!("A file of this backup is missing from the backups folder ({}). Pick another backup.", path.display()))
            } else {
                Error::from(e)
            }
        })?;
        Ok(Box::new(ZlibDecoder::new(io::BufReader::new(file))))
    }

    /// Bytes on disk used by all objects.
    pub fn size(&self) -> u64 {
        self.each(|_, _| {})
    }

    /// Bytes on disk used by the given objects.
    pub fn sizes(&self, hashes: &HashSet<String>) -> u64 {
        hashes.iter().filter_map(|h| std::fs::metadata(self.path(h)).ok()).map(|m| m.len()).sum()
    }

    /// Delete objects no version uses. Objects (and temp files) changed within
    /// `grace` are kept: a backup in progress may be about to use them.
    /// Returns the bytes freed.
    pub fn gc(&self, referenced: &HashSet<String>, grace: Duration) -> Result<u64> {
        let cutoff = SystemTime::now() - grace;
        let mut doomed = Vec::new();
        self.each(|path, meta| {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            let recent = meta.modified().map(|t| t > cutoff).unwrap_or(true);
            if !recent && !referenced.contains(name) {
                doomed.push((path.to_path_buf(), meta.len()));
            }
        });
        let mut freed = 0;
        for (path, len) in doomed {
            if std::fs::remove_file(&path).is_ok() {
                freed += len;
                if let Some(parent) = path.parent().filter(|p| *p != self.dir) {
                    let _ = std::fs::remove_dir(parent); // only when empty
                }
            }
        }
        Ok(freed)
    }

    /// Visit every file in the store (objects and leftover temp files). Returns their total size.
    fn each(&self, mut f: impl FnMut(&Path, &std::fs::Metadata)) -> u64 {
        let mut total = 0;
        let Ok(top) = std::fs::read_dir(&self.dir) else { return 0 };
        for e in top.flatten() {
            let p = e.path();
            let Ok(meta) = e.metadata() else { continue };
            if meta.is_dir() {
                for inner in std::fs::read_dir(&p).into_iter().flatten().flatten() {
                    if let Ok(m) = inner.metadata() {
                        if m.is_file() {
                            total += m.len();
                            f(&inner.path(), &m);
                        }
                    }
                }
            } else {
                total += meta.len();
                f(&p, &meta);
            }
        }
        total
    }
}

fn touch(path: &Path) {
    if let Ok(f) = File::options().write(true).open(path) {
        let _ = f.set_modified(SystemTime::now());
    }
}

#[cfg(test)]
#[path = "objects_tests.rs"]
mod tests;
