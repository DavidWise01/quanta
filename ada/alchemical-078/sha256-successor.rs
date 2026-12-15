// Versioned successor overlay; frozen receipt preimage and digest format unchanged.
use sha2::{Digest as ShaDigest, Sha256};
pub fn sha256(bytes: &[u8]) -> Option<[u8;32]> {
    Some(Sha256::digest(bytes).into())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn hex(d:[u8;32])->String { d.iter().map(|x|format!("{x:02x}")).collect() }
    #[test]
    fn standard_vectors() {
        assert_eq!(hex(sha256(b"").unwrap()),"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hex(sha256(b"abc").unwrap()),"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(hex(sha256(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq").unwrap()),"248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1");
        assert_eq!(hex(sha256(&vec![b'a';1_000_000]).unwrap()),"cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
    }
}
