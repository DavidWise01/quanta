use sha2::{Digest,Sha256};
use serde_json::{Value,json};
use std::{fs,io::Read,path::Path,collections::BTreeSet};
type H=[u8;32];type R<T>=Result<T,Box<dyn std::error::Error>>;
const N:usize=32512;const CAP:usize=32768;
fn h(b:&[u8])->H{Sha256::digest(b).into()}
fn d(tag:&[u8],p:&[&[u8]])->H{let mut x=Sha256::new();x.update(tag);for b in p{x.update(b)}x.finalize().into()}
fn fold(mut i:usize,mut x:H,p:&[H])->H{for s in p{x=if i&1==0{d(b"ALCHEMICAL-241R:node:v1\0",&[&x,s])}else{d(b"ALCHEMICAL-241R:node:v1\0",&[s,&x])};i>>=1;}x}
fn root(n:usize,x:H,ledger:&H)->String{hex::encode(d(b"ALCHEMICAL-241R:root:v1\0",&[ledger,&(n as u64).to_be_bytes(),&x]))}
fn need(x:bool,s:&str)->R<()>{if x{Ok(())}else{Err(s.to_owned().into())}}
#[derive(Clone,Debug,PartialEq,Eq)]struct Anchor{count:usize,root:String,head:String}
fn genesis(pin:&str)->Anchor{Anchor{count:N,root:pin.into(),head:pin.into()}}
fn step(ledger:&H,a:&Anchor,b:&[u8])->R<Anchor>{
 let i=a.count;need(i<CAP&&b.len()<=4096,"CAPACITY_OR_SIZE")?;
 let v:Value=serde_json::from_slice(b)?;let mut wire=serde_json::to_vec(&v)?;wire.push(10);need(wire==b,"CANONICAL")?;
 need(v.as_object().map(|x|x.len())==Some(6)&&v["ordinal"]==i&&v["previous_root"]==a.root&&v["previous_receipt"]==a.head,"PREDECESSOR")?;
 let r=json!({"schema":"ALCHEMICAL-242R:synthetic:v1","ordinal":i,"prior_root":a.root,"authority":"HOLD","historical_observation":false});
 need(v["record"]==r,"RECORD")?;
 let p=v["siblings"].as_array().ok_or("SIBLINGS")?;need(p.len()==15,"DEPTH")?;
 let p:Vec<H>=p.iter().map(|x|->R<H>{let s=x.as_str().ok_or("HASH")?;let b:H=hex::decode(s)?.try_into().map_err(|_|"HASH_LENGTH")?;need(hex::encode(b)==s,"HASH_CANONICAL")?;Ok(b)}).collect::<R<_>>()?;
 let u=(i as u64).to_be_bytes();
 need(root(i,fold(i,d(b"ALCHEMICAL-241R:empty:v1\0",&[&u]),&p),ledger)==a.root,"EMPTY_PROOF")?;
 let next=root(i+1,fold(i,d(b"ALCHEMICAL-241R:leaf:v1\0",&[&u,r.to_string().as_bytes()]),&p),ledger);
 need(v["successor_root"]==next,"SUCCESSOR")?;
 Ok(Anchor{count:i+1,root:next,head:hex::encode(h(b))})
}
fn recover(ledger:&H,initial:&str,receipts:&[Vec<u8>],pin:&Anchor)->R<Anchor>{
 need(pin.count>=N&&pin.count<=CAP&&receipts.len()==pin.count-N,"INVENTORY")?;
 let mut a=genesis(initial);for b in receipts{a=step(ledger,&a,b)?;}need(a==*pin,"EXTERNAL_ANCHOR")?;Ok(a)
}
fn load(dir:&Path)->R<Vec<Vec<u8>>>{
 let mut names=BTreeSet::new();for e in fs::read_dir(dir)?{let e=e?;need(e.file_type()?.is_file(),"FILE_TYPE")?;names.insert(e.file_name().into_string().map_err(|_|"NAME")?);need(names.len()<=CAP-N,"COUNT")?;}
 let expected:BTreeSet<_>=(N..N+names.len()).map(|i|format!("{i:04}.json")).collect();need(names==expected,"PATH_SET")?;
 let mut v=Vec::new();for n in names{let p=dir.join(n);need(fs::symlink_metadata(&p)?.is_file(),"FILE_TYPE")?;let mut b=Vec::new();fs::File::open(p)?.take(4097).read_to_end(&mut b)?;need(b.len()<=4096,"SIZE")?;v.push(b);}Ok(v)
}
fn run()->R<()>{
 let a:Vec<_>=std::env::args().collect();need(a.len()==7,"USAGE directory verify|qualify ledger-pin initial-root terminal-root terminal-head")?;
 let dir=Path::new(&a[1]);let receipts=load(dir)?;
 let ledger:H=hex::decode(&a[3])?.try_into().map_err(|_|"LEDGER_PIN")?;
 let initial=&a[4];for pin in &a[3..7]{need(pin.len()==64&&hex::decode(pin).map(|b|hex::encode(b)==*pin).unwrap_or(false),"PIN_FORMAT")?;}
 let terminal=Anchor{count:CAP,root:a[5].clone(),head:a[6].clone()};recover(&ledger,initial,&receipts,&terminal)?;
 if a[2]=="verify"{println!("PASS: recovered {} {} {}",terminal.count,terminal.root,terminal.head);return Ok(())}
 need(a[2]=="qualify","MODE")?;
 let mut pin=genesis(initial);let mut reject=0;
 for i in 0..receipts.len(){
 let before=pin.clone();pin=step(&ledger,&pin,&receipts[i])?;
 let prefix=&receipts[..=i];recover(&ledger,initial,prefix,&pin)?;
 need(recover(&ledger,initial,&prefix[..i],&pin).is_err(),"MISSING_ACCEPTED")?;reject+=1;
 let mut bad=prefix.to_vec();bad.push(receipts[i].clone());need(recover(&ledger,initial,&bad,&pin).is_err(),"DUPLICATE_ACCEPTED")?;reject+=1;
 bad.pop();let mut r:Value=serde_json::from_slice(&bad[i])?;r["previous_receipt"]=json!("0".repeat(64));bad[i]=serde_json::to_vec(&r)?;bad[i].push(10);need(recover(&ledger,initial,&bad,&pin).is_err(),"PREDECESSOR_ACCEPTED")?;reject+=1;
 let mut stale=pin.clone();stale.root=before.root;stale.head=before.head;need(recover(&ledger,initial,prefix,&stale).is_err(),"STALE_ACCEPTED")?;reject+=1;
 }
 need(reject==1024&&pin==terminal&&load(dir)?==receipts,"CONSERVATION")?;
 need(step(&ledger,&terminal,&receipts[0]).is_err(),"CAPACITY")?;
 println!("PASS: 256 prefix recoveries, 1024 mutation rejections, 1 capacity rejection; original receipts unchanged; HOLD");Ok(())
}
fn main(){if let Err(e)=run(){eprintln!("HOLD: {e}");std::process::exit(1)}}
