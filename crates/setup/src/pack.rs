//! The files of the program, behind the end of the setup program itself.
//!
//! The end of the file is: the packed files, their length (8 bytes, little end first), and a mark. The packed files are one
//! xz stream with, for each file: the length of the name (4 bytes), the name with / between folders, the length of the file
//! (8 bytes), and the file. A name with no letters ends the list.

use lzma_rust2::{XzOptions, XzReader, XzWriter};
use std::io::{self, Error, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};

const MARK: &[u8; 16] = b"VOFFICE-FILES-01";

fn bad(m: &str) -> Error {
    Error::new(ErrorKind::InvalidData, m.to_string())
}

/// All files in a folder, with their names from there, in order.
fn all(root: &Path, at: &Path, out: &mut Vec<String>) -> io::Result<()> {
    let mut l: Vec<_> = std::fs::read_dir(at)?.collect::<io::Result<_>>()?;
    l.sort_by_key(|e| e.file_name());
    for e in l {
        let p = e.path();
        if e.file_type()?.is_dir() {
            all(root, &p, out)?;
        } else {
            let name: Vec<_> = p.strip_prefix(root).map_err(|_| bad("a file is outside"))?.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
            out.push(name.join("/"));
        }
    }
    Ok(())
}

/// Writes a setup program: the empty one, and the files of a folder behind it.
pub fn pack(empty: &Path, folder: &Path, to: &Path) -> io::Result<u64> {
    let mut out = io::BufWriter::new(std::fs::File::create(to)?);
    let start = io::copy(&mut std::fs::File::open(empty)?, &mut out)?;
    let mut names = Vec::new();
    all(folder, folder, &mut names)?;
    let mut x = XzWriter::new(&mut out, XzOptions::with_preset(9))?;
    for n in &names {
        let b = std::fs::read(folder.join(n))?;
        x.write_all(&(n.len() as u32).to_le_bytes())?;
        x.write_all(n.as_bytes())?;
        x.write_all(&(b.len() as u64).to_le_bytes())?;
        x.write_all(&b)?;
    }
    x.write_all(&0u32.to_le_bytes())?;
    x.finish()?;
    let len = out.stream_position()? - start;
    out.write_all(&len.to_le_bytes())?;
    out.write_all(MARK)?;
    out.flush()?;
    Ok(len)
}

/// Where the signature of a program starts, when it has one: it comes behind everything else.
fn signature(f: &mut (impl Read + Seek)) -> io::Result<Option<u64>> {
    let mut at = |o: u64, n: usize| -> io::Result<Vec<u8>> {
        let mut b = vec![0; n];
        f.seek(SeekFrom::Start(o))?;
        f.read_exact(&mut b)?;
        Ok(b)
    };
    let n32 = |b: &[u8]| u64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    if at(0, 2)? != b"MZ" {
        return Ok(None);
    }
    let pe = n32(&at(0x3c, 4)?);
    // The table with the places starts at another point in a program of 64 bits.
    let wide = at(pe + 24, 2)? == [0x0b, 0x02];
    let to = n32(&at(pe + 24 + if wide { 112 } else { 96 } + 4 * 8, 4)?);
    Ok((to != 0).then_some(to))
}

/// The place and the length of the packed files in a setup program.
pub fn find(f: &mut (impl Read + Seek)) -> io::Result<Option<(u64, u64)>> {
    let all = f.seek(SeekFrom::End(0))?;
    let end = signature(f).ok().flatten().filter(|e| *e < all).unwrap_or(all);
    // A signature starts at a multiple of 8, so a few zeros can be before it.
    for gap in 0..8 {
        let Some(at) = (end - gap).checked_sub(24) else { break };
        let mut b = [0; 24];
        f.seek(SeekFrom::Start(at))?;
        f.read_exact(&mut b)?;
        if &b[8..] == MARK {
            let len = u64::from_le_bytes(b[..8].try_into().unwrap_or_default());
            return Ok(at.checked_sub(len).map(|s| (s, len)));
        }
    }
    Ok(None)
}

/// A name from the list as a path in the folder of the program. Nothing goes to another folder.
pub fn inside(name: &str) -> io::Result<PathBuf> {
    let p = PathBuf::from(name);
    let fine = !name.is_empty() && !name.contains([':', '\\']) && p.components().all(|c| matches!(c, Component::Normal(_)));
    if fine { Ok(p) } else { Err(bad("a file name is not good")) }
}

/// Takes the files out. `file` gets each name and its content, and `far` how much of the whole is read.
pub fn unpack(from: impl Read, len: u64, mut file: impl FnMut(&Path, &[u8]) -> io::Result<()>, mut far: impl FnMut(f64)) -> io::Result<()> {
    struct Count<'a, R>(R, u64, u64, &'a mut dyn FnMut(f64));
    impl<R: Read> Read for Count<'_, R> {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            let n = self.0.read(b)?;
            self.1 += n as u64;
            (self.3)(self.1 as f64 / self.2.max(1) as f64);
            Ok(n)
        }
    }
    let mut x = XzReader::new(io::BufReader::with_capacity(1 << 16, Count(from.take(len), 0, len, &mut far)), false);
    loop {
        let (mut a, mut b) = ([0; 4], [0; 8]);
        x.read_exact(&mut a)?;
        let n = u32::from_le_bytes(a) as usize;
        if n == 0 {
            // The rest of the stream has its checksum.
            io::copy(&mut x, &mut io::sink())?;
            return Ok(());
        }
        if n > 1000 {
            return Err(bad("a file name is too long"));
        }
        let mut name = vec![0; n];
        x.read_exact(&mut name)?;
        let name = String::from_utf8(name).map_err(|_| bad("a file name is not text"))?;
        x.read_exact(&mut b)?;
        let size = u64::from_le_bytes(b);
        let mut data = Vec::new();
        if (&mut x).take(size).read_to_end(&mut data)? as u64 != size {
            return Err(bad("the setup file is cut off"));
        }
        file(&inside(&name)?, &data)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_come_back_as_they_were() {
        let t = std::env::temp_dir().join(format!("voffice-pack-{}", std::process::id()));
        let (from, exe, out) = (t.join("from"), t.join("empty"), t.join("setup"));
        std::fs::create_dir_all(from.join("fonts/more")).unwrap();
        std::fs::write(&exe, b"not a real program").unwrap();
        let files: [(&str, Vec<u8>); 4] = [("Voffice.exe", vec![7; 300_000]), ("empty.txt", vec![]), ("fonts/a b.ttf", (0..=255).collect()), ("fonts/more/é.txt", b"x".to_vec())];
        for (n, b) in &files {
            std::fs::write(from.join(n), b).unwrap();
        }
        pack(&exe, &from, &out).unwrap();
        // With a few zeros behind it, as before a signature.
        for zeros in [0usize, 5] {
            let mut b = std::fs::read(&out).unwrap();
            b.extend(vec![0; zeros]);
            let mut c = io::Cursor::new(b);
            let (at, len) = find(&mut c).unwrap().unwrap();
            assert_eq!(at, 18);
            c.set_position(at);
            let (mut got, mut far) = (Vec::new(), 0.0);
            unpack(&mut c, len, |n, b| { got.push((n.to_string_lossy().replace('\\', "/"), b.to_vec())); Ok(()) }, |f| far = f).unwrap();
            got.sort();
            let mut want: Vec<_> = files.iter().map(|(n, b)| (n.to_string(), b.clone())).collect();
            want.sort();
            assert_eq!(got, want);
            assert_eq!(far, 1.0);
        }
        assert_eq!(find(&mut io::Cursor::new(b"nothing in this file, only a few words")).unwrap(), None);
        std::fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn a_damaged_setup_says_so() {
        let mut out = Vec::new();
        let mut x = XzWriter::new(&mut out, XzOptions::with_preset(1)).unwrap();
        x.write_all(&3u32.to_le_bytes()).unwrap();
        x.write_all(b"abc").unwrap();
        x.write_all(&9u64.to_le_bytes()).unwrap();
        x.write_all(b"short").unwrap();
        x.finish().unwrap();
        assert!(unpack(&out[..], out.len() as u64, |_, _| Ok(()), |_| ()).is_err());
        assert!(unpack(&out[..20], 20, |_, _| Ok(()), |_| ()).is_err());
    }

    #[test]
    fn no_file_leaves_the_folder() {
        for n in ["../x", "/x", "a/../../x", "C:\\x", "a\\b", "", "a/./../b", "x:stream"] {
            assert!(inside(n).is_err(), "{n}");
        }
        assert!(inside("fonts/a.ttf").is_ok());
    }
}
