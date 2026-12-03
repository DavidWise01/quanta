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
use ed25519_dalek::{SigningKey,Signer,VerifyingKey,Signature};
use std::{io::{Write,BufRead,BufReader},process::{Command,Stdio},os::unix::process::ExitStatusExt,time::Duration};
const STAGES:[&str;4]=["CREATED","RECEIPT_SYNCED","DIRECTORY_SYNCED","ACK_SYNCED"];
fn message(a:&Anchor)->Vec<u8>{json!(["ALCHEMICAL-236R:custody:v1",a.count,a.root,a.head,"HOLD",false]).to_string().into_bytes()}
fn signed(a:&Anchor,k:&SigningKey)->Vec<u8>{let mut b=json!({"count":a.count,"root":a.root,"head":a.head,"signature":hex::encode(k.sign(&message(a)).to_bytes()),"authority":"HOLD"}).to_string().into_bytes();b.push(10);b}
fn check_ack(b:&[u8],a:&Anchor,k:&VerifyingKey)->R<()>{
 let v:Value=serde_json::from_slice(b)?;let mut canonical=serde_json::to_vec(&v)?;canonical.push(10);
 need(canonical==b&&v.as_object().map(|x|x.len())==Some(5)&&v["count"]==a.count&&v["root"]==a.root&&v["head"]==a.head&&v["authority"]=="HOLD","ACK_BINDING")?;
 let sig=hex::decode(v["signature"].as_str().ok_or("SIGNATURE")?)?;let s=Signature::from_slice(&sig)?;k.verify_strict(&message(a),&s)?;Ok(())
}
fn pause(stage:&str,target:&str){if stage==target{println!("{stage}");std::io::stdout().flush().unwrap();loop{std::thread::sleep(Duration::from_secs(60));}}}
fn child(a:&[String])->R<()>{
 need(a.len()==7,"CHILD_ARGS")?;let receipt=fs::read(&a[2])?;let ack=fs::read(&a[3])?;let dir=Path::new(&a[4]);let external=Path::new(&a[5]);let target=&a[6];
 let mut f=fs::OpenOptions::new().write(true).create_new(true).open(dir.join("receipt.json"))?;
 pause("CREATED",target);
 f.write_all(&receipt)?;f.sync_all()?;pause("RECEIPT_SYNCED",target);
 fs::File::open(dir)?.sync_all()?;pause("DIRECTORY_SYNCED",target);
 let mut x=fs::OpenOptions::new().write(true).create_new(true).open(external.join("ack.json"))?;
 x.write_all(&ack)?;x.sync_all()?;fs::File::open(external)?.sync_all()?;pause("ACK_SYNCED",target);Ok(())
}
fn observe(dir:&Path,external:&Path,before:&Anchor,after:&Anchor,k:&VerifyingKey)->R<&'static str>{
 let p=dir.join("receipt.json");let b=fs::read(p)?;
 if b.is_empty(){need(!external.join("ack.json").exists(),"PREMATURE_ACK")?;return Ok("EMPTY_QUARANTINE")}
 let recovered=step(before,&b)?;need(recovered==*after,"RECOVERED_PIN")?;
 let ap=external.join("ack.json");
 if !ap.exists(){return Ok("RECEIPT_ONLY_HOLD")}
 check_ack(&fs::read(ap)?,after,k)?;Ok("SIGNED_CUSTODY_HOLD")
}
fn run()->R<()>{
 let a:Vec<_>=std::env::args().collect();if a.get(1).map(String::as_str)==Some("child"){return child(&a)}
 need(a.len()==4,"USAGE original-receipts workspace report")?;
 let src=Path::new(&a[1]);let receipts=load(src)?;let terminal=Anchor{count:CAP,root:TERMINAL.into(),head:HEAD.into()};recover(&receipts,&terminal)?;
 let work=Path::new(&a[2]);fs::create_dir(work)?;
 let signer=SigningKey::from_bytes(&[91;32]);let public=signer.verifying_key();let mut prior=genesis();let mut report=Vec::new();let exe=std::env::current_exe()?;
 for (i,b) in receipts.iter().enumerate(){
 let next=step(&prior,b)?;let original=src.join(format!("{:04}.json",N+i));let signed_bytes=signed(&next,&signer);check_ack(&signed_bytes,&next,&public)?;
 let wrong=SigningKey::from_bytes(&[92;32]).verifying_key();need(check_ack(&signed_bytes,&next,&wrong).is_err(),"WRONG_KEY")?;need(check_ack(&signed_bytes,&prior,&public).is_err(),"STALE_ACK")?;
 for stage in STAGES{
 let case=work.join(format!("{:04}-{stage}",N+i));fs::create_dir(&case)?;let local=case.join("local");let external=case.join("external");fs::create_dir(&local)?;fs::create_dir(&external)?;
 let prepared=case.join("prepared-ack.json");fs::write(&prepared,&signed_bytes)?;
 let mut p=Command::new(&exe).arg("child").arg(&original).arg(&prepared).arg(&local).arg(&external).arg(stage).stdout(Stdio::piped()).spawn()?;
 let mut line=String::new();BufReader::new(p.stdout.take().ok_or("PIPE")?).read_line(&mut line)?;
 if line.trim()!=stage{let _=p.kill();let _=p.wait();return Err("BOUNDARY".into())}
 p.kill()?;need(p.wait()?.signal()==Some(9),"TERMINATION")?;
 let class=observe(&local,&external,&prior,&next,&public)?;
 let expected=match stage{"CREATED"=>"EMPTY_QUARANTINE","ACK_SYNCED"=>"SIGNED_CUSTODY_HOLD",_=>"RECEIPT_ONLY_HOLD"};need(class==expected,"CLASSIFICATION")?;
 let observed=fs::read(local.join("receipt.json"))?;need(if stage=="CREATED"{observed.is_empty()}else{observed==*b},"RECEIPT_BYTES")?;
 let duplicate=Command::new(&exe).arg("child").arg(&original).arg(&prepared).arg(&local).arg(&external).arg(stage).stdout(Stdio::null()).stderr(Stdio::null()).status()?;
 need(!duplicate.success()&&fs::read(local.join("receipt.json"))?==observed,"DUPLICATE")?;
 report.push(json!({"ordinal":N+i,"stage":stage,"classification":class,"signal":9,"receipt_sha256":hex::encode(h(&observed)),"expected_root":next.root,"expected_head":next.head,"duplicate_denied":true,"authority":"HOLD"}));
 }
 prior=next;
 }
 need(prior==terminal&&report.len()==8128&&load(src)?==receipts,"CONSERVATION")?;
 let out=json!({"schema":"ALCHEMICAL-236R:v1","authority":"HOLD","fixture_public_key":hex::encode(public.to_bytes()),"terminal_root":prior.root,"terminal_head":prior.head,"interruption_cases":report.len(),"signature_controls":4064,"rows":report});
 let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&a[3])?;f.write_all(out.to_string().as_bytes())?;f.write_all(b"\n")?;f.sync_all()?;
 println!("PASS: 8128 forced terminations, 8128 duplicate denials, 4064 adverse custody checks; HOLD");Ok(())
}
fn main(){if let Err(e)=run(){eprintln!("HOLD: {e}");std::process::exit(1)}}
