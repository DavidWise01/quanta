// Included inside receipt.rs in disposable ancestral and successor copies.
#[cfg(test)]
mod receipt_equivalence {
    use super::*;
    use crate::clock::Clock;
    use std::io::Write;
    #[test]
    fn export_chain() {
        let mut l=Ledger::default();
        let mut c=Clock::new();
        let mut out=std::fs::File::create(std::env::var_os("RECEIPT_EXPORT").unwrap()).unwrap();
        for i in 0..1082u64 {
            let banks:[[u8;3];4]=std::array::from_fn(|j|std::array::from_fn(|k|((i*17+j as u64*53+k as u64*97)%256) as u8));
            let a=Address::new((i%9+1) as u8).unwrap();
            let ancestry=[(i%256) as u8;32];
            let checkpoint=l.append(&c.sample(&banks),a,ancestry).unwrap();
            let r=l.receipts().last().unwrap();
            let pre=r.preimage();
            out.write_all(&(pre.len() as u32).to_be_bytes()).unwrap();
            out.write_all(&pre).unwrap();
            out.write_all(&r.digest).unwrap();
            assert_eq!(checkpoint.sequence,i+1);
            assert_eq!(checkpoint.digest,r.digest);
            assert!(c.advance(1));
        }
        let last=l.receipts().last().unwrap();
        assert!(verify(l.receipts(),Checkpoint{sequence:last.sequence,digest:last.digest}));
        out.write_all(&last.sequence.to_be_bytes()).unwrap();
        out.write_all(&last.digest).unwrap();
        println!("RECEIPT_EXPORT_ROWS=1082");
    }
}
