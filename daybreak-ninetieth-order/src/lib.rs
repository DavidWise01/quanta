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
