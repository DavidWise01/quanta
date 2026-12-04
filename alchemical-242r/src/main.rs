use sha2::{Digest,Sha256};
use serde_json::{Value,json};
use std::{fs,io::{Read,Write},path::Path};
type H=[u8;32];type R<T>=Result<T,Box<dyn std::error::Error>>;
const N:usize=32512;const CAP:usize=32768;


fn hash(b:&[u8])->H{Sha256::digest(b).into()}
fn d(tag:&[u8],parts:&[&[u8]])->H{let mut h=Sha256::new();h.update(tag);for p in parts{h.update(p)}h.finalize().into()}
fn leaf(i:usize,r:&Value)->H{d(b"ALCHEMICAL-241R:leaf:v1\0",&[&(i as u64).to_be_bytes(),r.to_string().as_bytes()])}
fn empty(i:usize)->H{d(b"ALCHEMICAL-241R:empty:v1\0",&[&(i as u64).to_be_bytes()])}
fn node(a:&H,b:&H)->H{d(b"ALCHEMICAL-241R:node:v1\0",&[a,b])}
fn root(n:usize,h:&H,ledger:&H)->H{d(b"ALCHEMICAL-241R:root:v1\0",&[ledger,&(n as u64).to_be_bytes(),h])}
fn path(t:&[H],i:usize)->Vec<H>{let mut p=CAP+i;let mut a=Vec::new();while p>1{a.push(t[p^1]);p/=2;}a}
fn fold(mut i:usize,mut h:H,p:&[H])->H{for s in p{h=if i&1==0{node(&h,s)}else{node(s,&h)};i>>=1;}h}
fn transition(ledger:&H,i:usize,old:H,new:H,r:&Value,p:&[H])->bool{ i>=N&&i<CAP&&p.len()==15&&root(i,&fold(i,empty(i),p),ledger)==old&&root(i+1,&fold(i,leaf(i,r),p),ledger)==new }
fn need(x:bool,s:&str)->R<()>{if x{Ok(())}else{Err(s.to_owned().into())}}
fn read(p:&str)->R<Vec<u8>>{let mut b=Vec::new();fs::File::open(p)?.take((64<<20)+1).read_to_end(&mut b)?;need(b.len()<=64<<20,"LIMIT")?;Ok(b)}
fn run()->R<()>{
 let a:Vec<_>=std::env::args().collect();need(a.len()==6,"USAGE ledger index output-directory ledger-sha256 root")?;
 let b=read(&a[1])?;let ledger=hash(&b);let root_expected=&a[5];need(hex::encode(ledger)==a[4],"LEDGER_PIN")?;let v:Value=serde_json::from_slice(&b)?;let rows=v["rows"].as_array().ok_or("ROWS")?;need(rows.len()==N,"COUNT")?;
 let ib=read(&a[2])?;let ix:Value=serde_json::from_slice(&ib)?;need(ix["root"]==*root_expected&&ix["ledger_sha256"]==a[4]&&ix["schema"]=="ALCHEMICAL-241R:v1"&&ix["depth"]==15,"INDEX_PIN")?;
 let mut t=vec![[0;32];2*CAP];for i in 0..CAP{t[CAP+i]=if i<N{leaf(i,&rows[i])}else{empty(i)}}for i in (1..CAP).rev(){t[i]=node(&t[2*i],&t[2*i+1]);}
 let mut prior=root(N,&t[1],&ledger);need(hex::encode(prior)==*root_expected,"ROOT_PIN")?;
 let proofs=ix["proofs"].as_array().ok_or("PROOFS")?;need(proofs.len()==N,"PROOF_COUNT")?;
 for i in 0..N{need(proofs[i]==json!({"ordinal":i,"leaf":hex::encode(t[CAP+i]),"siblings":path(&t,i).iter().map(hex::encode).collect::<Vec<_>>()}),"ORIGINAL_PROOF")?;}
 let original=t[CAP..CAP+N].to_vec();let out=Path::new(&a[3]);fs::create_dir(out)?;let mut prev_receipt=root_expected.to_owned();let mut rejects=0;
 for i in N..CAP{
 let r=json!({"schema":"ALCHEMICAL-242R:synthetic:v1","ordinal":i,"prior_root":hex::encode(prior),"authority":"HOLD","historical_observation":false});
 let p=path(&t,i);need(t[CAP+i]==empty(i),"OCCUPIED")?;
 let next=root(i+1,&fold(i,leaf(i,&r),&p),&ledger);need(transition(&ledger,i,prior,next,&r,&p),"TRANSITION")?;
 let mut wrong=p.clone();wrong[0][0]^=1;need(!transition(&ledger,i,prior,next,&r,&wrong),"SIBLING_ACCEPTED")?;rejects+=1;
 need(!transition(&ledger,i,prior,prior,&r,&p),"STALE_ACCEPTED")?;rejects+=1;
 need(!transition(&ledger,i+1,prior,next,&r,&p),"POSITION_ACCEPTED")?;rejects+=1;
 let receipt=json!({"ordinal":i,"previous_receipt":prev_receipt,"previous_root":hex::encode(prior),"successor_root":hex::encode(next),"record":r,"siblings":p.iter().map(hex::encode).collect::<Vec<_>>()});
 let mut bytes=serde_json::to_vec(&receipt)?;bytes.push(10);
 let mut f=fs::OpenOptions::new().create_new(true).write(true).open(out.join(format!("{i:04}.json")))?;f.write_all(&bytes)?;f.sync_all()?;fs::File::open(out)?.sync_all()?;
 prev_receipt=hex::encode(hash(&bytes));let mut pos=CAP+i;t[pos]=leaf(i,&r);while pos>1{pos/=2;t[pos]=node(&t[2*pos],&t[2*pos+1]);}
 need(root(i+1,&t[1],&ledger)==next&&t[CAP..CAP+N]==original[..],"CONSERVATION")?;prior=next;
 }
 need(rejects==768,"MUTATION_COUNT")?;
 need(!transition(&ledger,CAP,prior,prior,&json!(null),&[[0;32];15]),"CAPACITY")?;
 for i in 0..N{need(root(CAP,&fold(i,leaf(i,&rows[i]),&path(&t,i)),&ledger)==prior,"FINAL_HISTORICAL_PROOF")?;}
 need(read(&a[1])?==b&&read(&a[2])?==ib,"SOURCE_CHANGED")?;
 println!("PASS: 256 transitions, {rejects} mutation rejections, 32512 final historical proofs; root {}; receipt head {}; HOLD",hex::encode(prior),prev_receipt);Ok(())
}
fn main(){if let Err(e)=run(){eprintln!("HOLD: {e}");std::process::exit(1)}}
