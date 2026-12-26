//! Reads single files out of a ZIP archive, which is also what office documents are.

use std::io::Read;
use std::path::Path;

/// Most of one file that is unpacked: an archive can claim any size.
const MOST: u64 = 8 * 1024 * 1024;
const MOST_ENTRIES: usize = 5_000;
/// The list at the end of an archive begins with this, at most a comment before the end.
const END: [u8; 4] = [0x50, 0x4b, 5, 6];
const ENTRY: [u8; 4] = [0x50, 0x4b, 1, 2];
const FILE: [u8; 4] = [0x50, 0x4b, 3, 4];
const COMMENT: usize = 66_000;

struct Entry {
    name: String,
    packed: bool,
    size: usize,
    at: usize,
}

pub struct Zip {
    data: Vec<u8>,
    entries: Vec<Entry>,
}

fn two(data: &[u8], at: usize) -> Option<usize> {
    let b = data.get(at..at + 2)?;
    Some(usize::from(u16::from_le_bytes([b[0], b[1]])))
}

fn four(data: &[u8], at: usize) -> Option<usize> {
    let b = data.get(at..at + 4)?;
    usize::try_from(u32::from_le_bytes([b[0], b[1], b[2], b[3]])).ok()
}

impl Zip {
    pub fn open(file: &Path) -> Option<Self> {
        Self::read_all(std::fs::read(file).ok()?)
    }

    pub fn read_all(data: Vec<u8>) -> Option<Self> {
        let from = data.len().saturating_sub(COMMENT);
        let end = from + data[from..].windows(4).rposition(|w| w == END)?;
        let count = two(&data, end + 10)?.min(MOST_ENTRIES);
        let mut at = four(&data, end + 16)?;
        let mut entries = Vec::new();
        for _ in 0..count {
            if data.get(at..at + 4)? != ENTRY {
                break;
            }
            let name = two(&data, at + 28)?;
            let more = two(&data, at + 30)? + two(&data, at + 32)?;
            entries.push(Entry {
                name: String::from_utf8_lossy(data.get(at + 46..at + 46 + name)?).into_owned(),
                packed: two(&data, at + 10)? != 0,
                size: four(&data, at + 20)?,
                at: four(&data, at + 42)?,
            });
            at += 46 + name + more;
        }
        Some(Self { data, entries })
    }

    /// The files in it, without folders.
    pub fn names(&self) -> Vec<String> {
        let names = self.entries.iter().map(|e| e.name.clone());
        names.filter(|n| !n.ends_with('/')).collect()
    }

    pub fn read(&self, name: &str) -> Option<String> {
        Some(String::from_utf8_lossy(&self.bytes(name)?).into_owned())
    }

    pub fn bytes(&self, name: &str) -> Option<Vec<u8>> {
        self.whole(name, MOST)
    }

    /// One file, up to `most` bytes of it.
    pub fn whole(&self, name: &str, most: u64) -> Option<Vec<u8>> {
        let entry = self.entries.iter().find(|e| e.name == name)?;
        let head = entry.at;
        if self.data.get(head..head.checked_add(4)?)? != FILE {
            return None;
        }
        let from = head + 30 + two(&self.data, head + 26)? + two(&self.data, head + 28)?;
        let bytes = self.data.get(from..from.checked_add(entry.size)?)?;
        let mut out = Vec::new();
        if entry.packed {
            let unpack = flate2::read::DeflateDecoder::new(bytes);
            unpack.take(most).read_to_end(&mut out).ok()?;
        } else {
            bytes.take(most).read_to_end(&mut out).ok()?;
        }
        Some(out)
    }
}

/// An archive for tests.
#[cfg(test)]
pub fn pack(files: &[(&str, &str)]) -> Vec<u8> {
    use std::io::Write;
    let number = |n: usize| u32::try_from(n).expect("small").to_le_bytes();
    let short = |n: usize| u16::try_from(n).expect("small").to_le_bytes();
    let (mut data, mut list) = (Vec::new(), Vec::new());
    for (name, text) in files {
        let mut pack = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
        pack.write_all(text.as_bytes()).expect("pack");
        let packed = pack.finish().expect("pack");
        let at = data.len();
        let mut both = vec![0, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        both.extend(number(packed.len()));
        both.extend(number(text.len()));
        both.extend(short(name.len()));
        both.extend([0, 0]);
        data.extend(FILE);
        data.extend(&both);
        data.extend(name.as_bytes());
        data.extend(packed);
        list.extend(ENTRY);
        list.extend([0, 0]);
        list.extend(&both);
        list.extend([0; 10]);
        list.extend(number(at));
        list.extend(name.as_bytes());
    }
    let from = data.len();
    data.extend(&list);
    data.extend(END);
    data.extend([0; 4]);
    data.extend(short(files.len()));
    data.extend(short(files.len()));
    data.extend(number(list.len()));
    data.extend(number(from));
    data.extend([0, 0]);
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_come_out_as_they_went_in() {
        let data = pack(&[("a.txt", "hello"), ("d/", ""), ("d/b.txt", "world world")]);
        let zip = Zip::read_all(data.clone()).expect("zip");
        assert_eq!(zip.names(), ["a.txt", "d/b.txt"]);
        assert_eq!(zip.read("d/b.txt").as_deref(), Some("world world"));
        assert_eq!(zip.read("c"), None);
        // A file cut off anywhere never does harm.
        for end in 0..data.len() {
            if let Some(zip) = Zip::read_all(data[..end].to_vec()) {
                let _ = zip.read("a.txt");
            }
        }
    }
}
