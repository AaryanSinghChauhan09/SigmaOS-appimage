//! Real AppImage type-2 inspection and squashfs extraction.
//!
//! An AppImage is an ELF runtime with an `AI` + type magic at offset 8
//! and an embedded SquashFS filesystem. Type 2 embeds squashfs
//! directly; we locate it by its `hsqs` magic and read `bytes_used`
//! from the superblock.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

/// SquashFS superblock magic (little-endian `hsqs`).
const SQFS_MAGIC: &[u8; 4] = b"hsqs";

/// `bytes_used` field offset inside the squashfs superblock.
const SQFS_BYTES_USED_OFF: u64 = 40;

/// Information about an AppImage file.
#[derive(Debug, Clone)]
pub struct AppImageInfo {
    /// File starts with the ELF magic.
    pub is_elf: bool,
    /// `AI` magic present at offset 8.
    pub is_appimage: bool,
    /// AppImage type byte (1 or 2) when recognized.
    pub appimage_type: Option<u8>,
    /// Offset of the embedded squashfs, if found.
    pub squashfs_offset: Option<u64>,
    /// Size in bytes of the embedded squashfs, if found.
    pub squashfs_size: Option<u64>,
}

/// Inspect an AppImage file.
pub fn inspect(path: &Path) -> io::Result<AppImageInfo> {
    let mut f = File::open(path)?;
    let mut head = [0u8; 16];
    let n = f.read(&mut head)?;
    let is_elf = n >= 4 && head[..4] == [0x7f, b'E', b'L', b'F'];
    let is_appimage = n >= 11 && &head[8..10] == b"AI";
    let appimage_type = if is_appimage { Some(head[10]) } else { None };
    let (squashfs_offset, squashfs_size) = match find_squashfs(&mut f)? {
        Some(off) => {
            let size = read_sqfs_size(&mut f, off)?;
            (Some(off), size)
        }
        None => (None, None),
    };
    Ok(AppImageInfo {
        is_elf,
        is_appimage,
        appimage_type,
        squashfs_offset,
        squashfs_size,
    })
}

/// Locate the embedded squashfs by scanning for the `hsqs` magic.
fn find_squashfs(f: &mut File) -> io::Result<Option<u64>> {
    const CHUNK: usize = 1 << 20;
    let mut buf = vec![0u8; CHUNK + 4];
    // Invariant: buf[..filled] holds file bytes [base, base+filled).
    let mut base = 0u64;
    let mut filled = 0usize;
    loop {
        let want = CHUNK + 4 - filled;
        f.seek(SeekFrom::Start(base + filled as u64))?;
        let n = f.read(&mut buf[filled..filled + want])?;
        if n == 0 {
            return Ok(None);
        }
        filled += n;
        if let Some(pos) = find_subslice(&buf[..filled], SQFS_MAGIC) {
            return Ok(Some(base + pos as u64));
        }
        // Slide window: keep the last 3 bytes for a split magic.
        let keep = 3.min(filled);
        buf.copy_within(filled - keep..filled, 0);
        base += (filled - keep) as u64;
        filled = keep;
    }
}

fn find_subslice(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Read `bytes_used` from the squashfs superblock at `offset`.
fn read_sqfs_size(f: &mut File, offset: u64) -> io::Result<Option<u64>> {
    let mut buf = [0u8; 8];
    f.seek(SeekFrom::Start(offset + SQFS_BYTES_USED_OFF))?;
    match f.read_exact(&mut buf) {
        Ok(()) => Ok(Some(u64::from_le_bytes(buf))),
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(None),
        Err(e) => Err(e),
    }
}

/// Extract the embedded squashfs to `out_path`. Returns bytes written.
pub fn extract_squashfs(path: &Path, out_path: &Path) -> io::Result<u64> {
    let info = inspect(path)?;
    let (off, size) = match (info.squashfs_offset, info.squashfs_size) {
        (Some(o), Some(s)) => (o, s),
        (Some(o), None) => (o, std::fs::metadata(path)?.len() - o),
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "no embedded squashfs found",
            ));
        }
    };
    let mut input = File::open(path)?;
    input.seek(SeekFrom::Start(off))?;
    let mut output = File::create(out_path)?;
    let mut remaining = size;
    let mut buf = vec![0u8; 1 << 20];
    let mut written = 0u64;
    while remaining > 0 {
        let want = remaining.min(buf.len() as u64) as usize;
        let n = input.read(&mut buf[..want])?;
        if n == 0 {
            break;
        }
        output.write_all(&buf[..n])?;
        written += n as u64;
        remaining -= n as u64;
    }
    output.flush()?;
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn fixture(dir: &Path, name: &str, appimage: bool, sqfs_at: Option<u64>) -> std::path::PathBuf {
        let p = dir.join(name);
        let mut f = File::create(&p).unwrap();
        let mut data = Vec::new();
        if appimage {
            data.extend_from_slice(&[0x7f, b'E', b'L', b'F']); // ELF
            data.extend_from_slice(&[0u8; 4]); // pad to offset 8
            data.extend_from_slice(b"AI\x02"); // AppImage type 2
            data.extend_from_slice(&[0u8; 53]); // pad to offset 64
        } else {
            data.extend_from_slice(b"not an elf file at all............");
        }
        if let Some(off) = sqfs_at {
            while (data.len() as u64) < off {
                data.push(0);
            }
            data.extend_from_slice(SQFS_MAGIC);
            data.extend_from_slice(&[0u8; SQFS_BYTES_USED_OFF as usize - 4]);
            data.extend_from_slice(&1234u64.to_le_bytes()); // bytes_used
            data.extend_from_slice(&vec![0xABu8; 1186]); // payload -> total 1234 bytes_used
        }
        f.write_all(&data).unwrap();
        p
    }

    #[test]
    fn inspect_recognizes_type2_appimage() {
        let dir = std::env::temp_dir().join(format!("appimg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = fixture(&dir, "ok.AppImage", true, Some(4096));
        let info = inspect(&p).unwrap();
        assert!(info.is_elf);
        assert!(info.is_appimage);
        assert_eq!(info.appimage_type, Some(2));
        assert_eq!(info.squashfs_offset, Some(4096));
        assert_eq!(info.squashfs_size, Some(1234));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn inspect_rejects_non_appimage() {
        let dir = std::env::temp_dir().join(format!("appimg2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = fixture(&dir, "plain.bin", false, None);
        let info = inspect(&p).unwrap();
        assert!(!info.is_appimage);
        assert_eq!(info.appimage_type, None);
        assert_eq!(info.squashfs_offset, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extract_writes_embedded_squashfs() {
        let dir = std::env::temp_dir().join(format!("appimg3-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = fixture(&dir, "x.AppImage", true, Some(8192));
        let out = dir.join("out.sqfs");
        let written = extract_squashfs(&p, &out).unwrap();
        assert_eq!(written, 1234);
        let got = std::fs::read(&out).unwrap();
        assert_eq!(&got[..4], SQFS_MAGIC);
        assert_eq!(got.len(), 1234);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extract_fails_without_squashfs() {
        let dir = std::env::temp_dir().join(format!("appimg4-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = fixture(&dir, "nosq.AppImage", true, None);
        let out = dir.join("out.sqfs");
        assert!(extract_squashfs(&p, &out).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
