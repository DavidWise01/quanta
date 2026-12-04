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
use ed25519_dalek::{VerifyingKey,Signature};
const TERMINAL:&str="4aef94a888032d21eb04660dede280379f17d6c1e1aef9305ebc34da00824940";const HEAD:&str="a9f67b088d12f7eb452ad9d5d501d587bbbb58aa928dec4499f8ec92c88d3369";
const STAGES:[&str;4]=["CREATED","RECEIPT_SYNCED","DIRECTORY_SYNCED","ACK_SYNCED"];
fn check_ack(b:&[u8],a:&Anchor,k:&VerifyingKey)->R<()>{
 let v:Value=serde_json::from_slice(b)?;let mut w=serde_json::to_vec(&v)?;w.push(10);
 need(w==b&&v.as_object().map(|x|x.len())==Some(5)&&v["count"]==a.count&&v["root"]==a.root&&v["head"]==a.head&&v["authority"]=="HOLD","ACK_BINDING")?;
 let s=Signature::from_slice(&hex::decode(v["signature"].as_str().ok_or("SIGNATURE")?)?)?;
 k.verify_strict(json!(["ALCHEMICAL-244R:custody:v1",a.count,a.root,a.head,"HOLD",false]).to_string().as_bytes(),&s)?;Ok(())
}
fn scan(root:&Path,dir:&Path,set:&mut BTreeSet<String>)->R<()>{
 for e in fs::read_dir(dir)?{let e=e?;let t=e.file_type()?;if t.is_dir(){scan(root,&e.path(),set)?}else{need(t.is_file(),"TYPE")?;set.insert(e.path().strip_prefix(root)?.to_str().ok_or("PATH")?.into());}}Ok(())
}
fn run()->R<()>{
 let a:Vec<_>=std::env::args().collect();need(a.len()==3,"USAGE frontier evidence")?;
 let key=ed25519_dalek::SigningKey::from_bytes(&[99;32]).verifying_key();let key_hex=hex::encode(key.to_bytes());
 let ledger:H=hex::decode("9bb4c52636ec28be9e5d7fbd56d0bb7506ff9a4c28356f5f0bdd37d9674c8ff1")?.try_into().map_err(|_|"LEDGER")?;let initial="f8523046de0f7e4f7250b07ffe83a7f637188e3754efcc2844e5abacdab3efe0";
 let receipts=load(Path::new(&a[1]))?;let terminal=Anchor{count:CAP,root:TERMINAL.into(),head:HEAD.into()};recover(&ledger,initial,&receipts,&terminal)?;
 let evidence=Path::new(&a[2]);let raw=fs::read(evidence.join("report244.json"))?;let report:Value=serde_json::from_slice(&raw)?;
 need(report["schema"]=="ALCHEMICAL-244R:v1"&&report["authority"]=="HOLD"&&report["fixture_public_key"]==key_hex&&report["terminal_root"]==TERMINAL&&report["terminal_head"]==HEAD&&report["interruption_cases"]==1024&&report["signature_controls"]==512,"REPORT")?;
 let rows=report["rows"].as_array().ok_or("ROWS")?;need(rows.len()==1024,"COUNT")?;
 
 let mut prior=genesis(initial);let mut paths=BTreeSet::from(["report244.json".to_owned()]);
 for (i,b) in receipts.iter().enumerate(){let next=step(&ledger,&prior,b)?;
 for (j,stage) in STAGES.iter().enumerate(){
 let rel=format!("interrupted244/{:04}-{stage}",N+i);
 let local=format!("{rel}/local/receipt.json");let prep=format!("{rel}/prepared-ack.json");let ack=format!("{rel}/external/ack.json");
 paths.insert(local.clone());paths.insert(prep.clone());
 let observed=fs::read(evidence.join(&local))?;let prepared=fs::read(evidence.join(&prep))?;check_ack(&prepared,&next,&key)?;
 let class=if observed.is_empty(){need(!evidence.join(&ack).exists(),"PREMATURE_ACK")?;"EMPTY_QUARANTINE"}else{
 need(observed==*b&&step(&ledger,&prior,&observed)?==next,"RECEIPT_BYTES")?;
 if evidence.join(&ack).exists(){paths.insert(ack.clone());let published=fs::read(evidence.join(&ack))?;need(published==prepared,"ACK_BYTES")?;check_ack(&published,&next,&key)?;"SIGNED_CUSTODY_HOLD"}else{"RECEIPT_ONLY_HOLD"}};
 need(class==["EMPTY_QUARANTINE","RECEIPT_ONLY_HOLD","RECEIPT_ONLY_HOLD","SIGNED_CUSTODY_HOLD"][j],"STAGE")?;
 let expected=json!({"ordinal":N+i,"stage":stage,"classification":class,"signal":9,"receipt_sha256":hex::encode(h(&observed)),"expected_root":next.root,"expected_head":next.head,"duplicate_denied":true,"authority":"HOLD"});
 need(rows[4*i+j]==expected,"REPORT_ROW")?;
 println!("{} {} {}",N+i,stage,class);
 }prior=next;}
 let mut actual=BTreeSet::new();scan(evidence,evidence,&mut actual)?;need(actual==paths&&paths.len()==2305&&prior==terminal,"INVENTORY")?;
 Ok(())
}
fn main(){if let Err(e)=run(){eprintln!("HOLD: {e}");std::process::exit(1)}}
