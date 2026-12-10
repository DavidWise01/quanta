use sha2::{Digest, Sha256};
use std::collections::HashSet;
pub type Hash = [u8; 32];
pub fn hash(bytes: &[u8]) -> Hash { Sha256::digest(bytes).into() }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row { pub predecessor: Hash, pub consumption: Hash, pub completion: Hash, pub commitment: Hash }
impl Row {
    pub fn new(predecessor: Hash, consumption: &[u8], completion: &[u8]) -> Self {
        let c = hash(consumption);
        let f = hash(completion);
        let mut h = Sha256::new();
        h.update(predecessor); h.update(c); h.update(f);
        Self { predecessor, consumption: c, completion: f, commitment: h.finalize().into() }
    }
    pub fn encode(&self) -> [u8;128] {
        let mut out = [0;128];
        for (i,v) in [self.predecessor,self.consumption,self.completion,self.commitment].iter().enumerate() {
            out[i*32..(i+1)*32].copy_from_slice(v);
        }
        out
    }
}
/// Caller must authenticate original archive bytes and retain an independent tip.
pub fn verify(genesis: Hash, rows: &[Row], originals: &[(&[u8], &[u8])], expected_tip: Hash) -> bool {
    if rows.len() != originals.len() { return false; }
    let mut tip = genesis;
    let mut seen = HashSet::new();
    for (row,(c,f)) in rows.iter().zip(originals) {
        if c.is_empty() || f.is_empty() || !seen.insert(hash(c)) || *row != Row::new(tip,c,f) { return false; }
        tip = row.commitment;
    }
    tip == expected_tip
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn ancestry_and_replay() {
        let g = hash(b"genesis");
        let a = Row::new(g,b"c1",b"f1");
        let b = Row::new(a.commitment,b"c2",b"f2");
        let tip = b.commitment;
        let originals: &[(&[u8], &[u8])] = &[(b"c1",b"f1"),(b"c2",b"f2")];
        assert!(verify(g,&[a.clone(),b.clone()],originals,tip));
        assert!(!verify(g,&[b.clone(),a.clone()],originals,tip));
        assert!(!verify(g,&[a.clone()],&originals[..1],tip));
        assert!(!verify(g,&[a.clone(),b.clone()],&[(b"c1",b"f1"),(b"c2",b"foreign")],tip));
        let replay = Row::new(a.commitment,b"c1",b"f2");
        assert!(!verify(g,&[a,replay.clone()],&[(b"c1",b"f1"),(b"c1",b"f2")],replay.commitment));
    }
}

pub mod persistent {
    use super::*;
    use std::{fs::{self,File,OpenOptions},io::{self,Write},path::Path};
    use fs2::FileExt;
    fn invalid() -> io::Error { io::Error::new(io::ErrorKind::InvalidData,"registry evidence mismatch") }
    // Dedicated, trusted directory; all writers must use the same lock.
    // The caller supplies authenticated originals and an externally retained tip.
    pub fn append(root: &Path, genesis: Hash, originals: &[(&[u8], &[u8])], expected_tip: Hash, c: &[u8], f: &[u8]) -> io::Result<Hash> {
        let lock = OpenOptions::new().create(true).read(true).write(true).open(root.join("registry.lock"))?;
        lock.lock_exclusive()?;
        let path = root.join("registry.bin");
        let pending = root.join("registry.pending");
        if fs::symlink_metadata(&pending).is_ok() || !fs::symlink_metadata(&path)?.file_type().is_file() { return Err(invalid()); }
        let raw = fs::read(&path)?;
        let mut expected = Vec::new();
        let mut tip = genesis;
        let mut seen = HashSet::new();
        for (a,b) in originals {
            if a.is_empty() || b.is_empty() || !seen.insert(hash(a)) { return Err(invalid()); }
            let row = Row::new(tip,a,b);
            expected.extend_from_slice(&row.encode());
            tip = row.commitment;
        }
        if raw != expected || tip != expected_tip || c.is_empty() || f.is_empty() || !seen.insert(hash(c)) { return Err(invalid()); }
        let row = Row::new(tip,c,f);
        expected.extend_from_slice(&row.encode());
        let mut file = OpenOptions::new().write(true).create_new(true).open(&pending)?;
        file.write_all(&expected)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&pending,&path)?;
        File::open(root)?.sync_all()?;
        if fs::read(&path)? != expected { return Err(invalid()); }
        Ok(row.commitment)
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn retained_history() {
            let root = std::env::temp_dir().join(format!("db98r-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
            fs::create_dir(&root).unwrap();
            let p = root.join("registry.bin");
            let g = hash(b"genesis");
            assert!(append(&root,g,&[],g,b"c1",b"f1").is_err());
            fs::write(&p,[]).unwrap();
            let t = append(&root,g,&[],g,b"c1",b"f1").unwrap();
            let old = fs::read(&p).unwrap();
            let pairs: &[(&[u8], &[u8])] = &[(b"c1",b"f1")];
            assert!(append(&root,g,pairs,t,b"c1",b"f2").is_err());
            assert!(append(&root,g,&[],g,b"c2",b"f2").is_err());
            fs::write(root.join("registry.pending"),b"partial").unwrap();
            assert!(append(&root,g,pairs,t,b"c2",b"f2").is_err());
            assert_eq!(fs::read(&p).unwrap(),old);
            fs::remove_file(root.join("registry.pending")).unwrap();
            fs::write(&p,&old[..127]).unwrap();
            assert!(append(&root,g,pairs,t,b"c2",b"f2").is_err());
            fs::write(&p,&old).unwrap();
            let t2 = append(&root,g,pairs,t,b"c2",b"f2").unwrap();
            let bytes=fs::read(&p).unwrap();
            assert_eq!(bytes.len(),256);
            assert!(bytes.starts_with(&old));
            assert_eq!(t2,Row::new(t,b"c2",b"f2").commitment);
            fs::remove_dir_all(root).unwrap();
        }
    }
}
