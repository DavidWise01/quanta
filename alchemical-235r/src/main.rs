use sha2::{Digest,Sha256};
use serde_json::{Value,json};
use std::{fs,io::Read,path::Path,collections::BTreeSet};
type H=[u8;32];type R<T>=Result<T,Box<dyn std::error::Error>>;
const N:usize=6160;const CAP:usize=8192;
const GENESIS:&str="4e6ad4483d109ce12aae5749fc979e40de195d8da2ac7f3579d0afa872467ca6";
const TERMINAL:&str="c58a75c40da88c94afa3becd56541ef254f4b0ad6f6ac9c6a758840a5259204a";
const HEAD:&str="998c82bd680b2267ad860043a8c873bc4216e3c8b9bf05802773be0cacc7985d";
fn h(b:&[u8])->H{Sha256::digest(b).into()}
fn d(tag:&[u8],p:&[&[u8]])->H{let mut x=Sha256::new();x.update(tag);for b in p{x.update(b)}x.finalize().into()}
fn fold(mut i:usize,mut x:H,p:&[H])->H{for s in p{x=if i&1==0{d(b"ALCHEMICAL-233R:node:v1\0",&[&x,s])}else{d(b"ALCHEMICAL-233R:node:v1\0",&[s,&x])};i>>=1;}x}
fn root(n:usize,x:H)->String{let ledger=hex::decode("3ac61a55e345b0fb03c9d8cbaeb9c97f37520b5ad8855e80da467ed6117eeab8").expect("fixed digest");hex::encode(d(b"ALCHEMICAL-233R:root:v1\0",&[&ledger,&(n as u64).to_be_bytes(),&x]))}
fn need(x:bool,s:&str)->R<()>{if x{Ok(())}else{Err(s.to_owned().into())}}
#[derive(Clone,Debug,PartialEq,Eq)]struct Anchor{count:usize,root:String,head:String}
fn genesis()->Anchor{Anchor{count:N,root:GENESIS.into(),head:GENESIS.into()}}
fn step(a:&Anchor,b:&[u8])->R<Anchor>{
 let i=a.count;need(i<CAP&&b.len()<=4096,"CAPACITY_OR_SIZE")?;
 let v:Value=serde_json::from_slice(b)?;let mut wire=serde_json::to_vec(&v)?;wire.push(10);need(wire==b,"CANONICAL")?;
 need(v.as_object().map(|x|x.len())==Some(6)&&v["ordinal"]==i&&v["previous_root"]==a.root&&v["previous_receipt"]==a.head,"PREDECESSOR")?;
 let r=json!({"schema":"ALCHEMICAL-234R:synthetic:v1","ordinal":i,"prior_root":a.root,"authority":"HOLD","historical_observation":false});
 need(v["record"]==r,"RECORD")?;
 let p=v["siblings"].as_array().ok_or("SIBLINGS")?;need(p.len()==13,"DEPTH")?;
 let p:Vec<H>=p.iter().map(|x|->R<H>{let s=x.as_str().ok_or("HASH")?;let b:H=hex::decode(s)?.try_into().map_err(|_|"HASH_LENGTH")?;need(hex::encode(b)==s,"HASH_CANONICAL")?;Ok(b)}).collect::<R<_>>()?;
 let u=(i as u64).to_be_bytes();
 need(root(i,fold(i,d(b"ALCHEMICAL-233R:empty:v1\0",&[&u]),&p))==a.root,"EMPTY_PROOF")?;
 let next=root(i+1,fold(i,d(b"ALCHEMICAL-233R:leaf:v1\0",&[&u,r.to_string().as_bytes()]),&p));
 need(v["successor_root"]==next,"SUCCESSOR")?;
 Ok(Anchor{count:i+1,root:next,head:hex::encode(h(b))})
}
fn recover(receipts:&[Vec<u8>],pin:&Anchor)->R<Anchor>{
 need(pin.count>=N&&pin.count<=CAP&&receipts.len()==pin.count-N,"INVENTORY")?;
 let mut a=genesis();for b in receipts{a=step(&a,b)?;}need(a==*pin,"EXTERNAL_ANCHOR")?;Ok(a)
}
fn load(dir:&Path)->R<Vec<Vec<u8>>>{
 let mut names=BTreeSet::new();for e in fs::read_dir(dir)?{let e=e?;need(e.file_type()?.is_file(),"FILE_TYPE")?;names.insert(e.file_name().into_string().map_err(|_|"NAME")?);need(names.len()<=CAP-N,"COUNT")?;}
 let expected:BTreeSet<_>=(N..N+names.len()).map(|i|format!("{i:04}.json")).collect();need(names==expected,"PATH_SET")?;
 let mut v=Vec::new();for n in names{let p=dir.join(n);need(fs::symlink_metadata(&p)?.is_file(),"FILE_TYPE")?;let mut b=Vec::new();fs::File::open(p)?.take(4097).read_to_end(&mut b)?;need(b.len()<=4096,"SIZE")?;v.push(b);}Ok(v)
}
fn run()->R<()>{
 let a:Vec<_>=std::env::args().collect();need(a.len()==3,"USAGE directory verify|qualify")?;
 let dir=Path::new(&a[1]);let receipts=load(dir)?;
 let terminal=Anchor{count:CAP,root:TERMINAL.into(),head:HEAD.into()};recover(&receipts,&terminal)?;
 if a[2]=="verify"{println!("PASS: recovered {} {} {}",terminal.count,terminal.root,terminal.head);return Ok(())}
 need(a[2]=="qualify","MODE")?;
 let mut pin=genesis();let mut reject=0;
 for i in 0..receipts.len(){
 let before=pin.clone();pin=step(&pin,&receipts[i])?;
 let prefix=&receipts[..=i];recover(prefix,&pin)?;
 need(recover(&prefix[..i],&pin).is_err(),"MISSING_ACCEPTED")?;reject+=1;
 let mut bad=prefix.to_vec();bad.push(receipts[i].clone());need(recover(&bad,&pin).is_err(),"DUPLICATE_ACCEPTED")?;reject+=1;
 bad.pop();let mut r:Value=serde_json::from_slice(&bad[i])?;r["previous_receipt"]=json!("0".repeat(64));bad[i]=serde_json::to_vec(&r)?;bad[i].push(10);need(recover(&bad,&pin).is_err(),"PREDECESSOR_ACCEPTED")?;reject+=1;
 let mut stale=pin.clone();stale.root=before.root;stale.head=before.head;need(recover(prefix,&stale).is_err(),"STALE_ACCEPTED")?;reject+=1;
 }
 need(reject==8128&&pin==terminal&&load(dir)?==receipts,"CONSERVATION")?;
 need(step(&terminal,&receipts[0]).is_err(),"CAPACITY")?;
 println!("PASS: 2032 prefix recoveries, 8128 mutation rejections, 1 capacity rejection; original receipts unchanged; HOLD");Ok(())
}
fn main(){if let Err(e)=run(){eprintln!("HOLD: {e}");std::process::exit(1)}}
