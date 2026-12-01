mod metrics;
mod arena;
mod stream;
// ALCHEMICAL-162R: four-path parity native replay benchmark. Synthetic keys only. .dlw
use alchemical_140r::{Envelope,Policy,Highwater,trust_id,digest,message,prepare_append};
use alchemical_155r::{Registry,Challenge,Evidence,Proof,issuer_id,issue_message,witness_message};
use alchemical_154r::{Witnesses,ROLES,trust_id as wt,message as wm};
use alchemical_156r::{Trust,Historical,Entry,evidence_id};
use alchemical_157r::{Repository,Bundle,object_hash};
use alchemical_159r::Row;
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
use sha2::{Sha256,Digest};
use std::{fs,path::Path,time::Instant,io::Write};
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn main(){
 let args:Vec<_>=std::env::args().collect();
 let mode=&args[1];let root=Path::new(&args[2]);let n:usize=args[3].parse().unwrap();
 assert!([1,8,16,32,64,128,256,512].contains(&n));
 let keys=[7,11,12,13,17,21,22,23,31].map(|x|SigningKey::from_bytes(&[x;32]));
 let d=keys.iter().map(|k|k.verifying_key().to_public_key_der().unwrap()).collect::<Vec<_>>();
 let public=[d[5].as_bytes(),d[6].as_bytes(),d[7].as_bytes()];let trust=wt(public);
 let identity="34".repeat(32);let zero="0".repeat(64);
 let t=Trust{identity:&identity,issuer:d[8].as_bytes(),witness_keys:public,witness_trust:&trust};
 if mode=="generate"{
 fs::create_dir(root).unwrap();let repo=Repository::open(root).unwrap();
 let mut reg=Registry::new(&identity,d[8].as_bytes()).unwrap();let mut outer=zero.clone();
 let mut out=fs::OpenOptions::new().create_new(true).write(true).open(root.join("registry.jsonl")).unwrap();
 for j in 1..=n{
 let journal=format!("{j:064x}");let p=Policy{journal:&journal,issuer:d[0].as_bytes(),witnesses:[d[1].as_bytes(),d[2].as_bytes(),d[3].as_bytes()]};let pin=Highwater{records:0,head:&zero};
 let mut e=Envelope{sequence:1,previous:zero.clone(),kind:"ISSUE".into(),challenge:"cd".repeat(32),seal:"ef".repeat(32),trust:trust_id(&p),signatures:vec![],digest:String::new()};
 e.signatures=vec![hex::encode(keys[0].sign(&message(&p,&e,"ISSUER")).to_bytes())];e.digest=digest(&p,&e);
 let signer=d[4].as_bytes();let i=alchemical_144r::prepare(b"",&p,&pin,&zero,&e,signer).unwrap();let c=alchemical_144r::commitment(&i);
 let sig=keys[4].sign(&alchemical_144r::message(&i)).to_bytes();
 let mut retained=serde_json::to_vec(&serde_json::json!(["ALCHEMICAL-145R:retained:v1",i,hex::encode(sig),hex::encode(signer),c])).unwrap();retained.push(10);
 let row=prepare_append(b"",&p,&pin,&zero,&e).unwrap();
 // 4 KiB lock observation stresses distinct evidence bundles without claiming real lock ownership.
 let lock=vec![42u8;4096];
 let r=alchemical_153r::issue(&retained,&row,&row[..1],Some(&lock),signer,&c,&p,&pin).unwrap();
 let wire=alchemical_153r::encode(&r).unwrap();let seal=alchemical_153r::commitment(&r).unwrap();
 let old=std::array::from_fn::<_,3,_>(|k|keys[k+5].sign(&wm(&seal,&trust,ROLES[k])).to_bytes());
 let ch=Challenge{registry:identity.clone(),nonce:format!("{j:064x}"),sequence:j as u64,previous:reg.head().into(),receipt:seal.clone(),witness_trust:trust.clone(),issuer:issuer_id(d[8].as_bytes()),highwater_records:0,highwater_head:zero.clone()};
 let signed=keys[8].sign(&issue_message(&ch)).to_bytes();let fresh=std::array::from_fn::<_,3,_>(|k|keys[k+5].sign(&witness_message(&ch,ROLES[k])).to_bytes());
 let proof=Proof{issuer_signature:&signed,witnesses:Witnesses{keys:public,signatures:[&old[0],&old[1],&old[2]],external_trust:&trust},fresh_signatures:[&fresh[0],&fresh[1],&fresh[2]]};
 let h=Historical{evidence:Evidence{wire:&wire,receipt_pin:&seal,retained:&retained,append:&row,journal:&row[..1],lock:Some(&lock),intent_signer:signer,intent_pin:&c},policy:p,highwater:pin};
 let b=Bundle::from_history(&h);let object=object_hash(&b).unwrap();let id=repo.retain(&b).unwrap();assert_eq!(id,evidence_id(&h.evidence));
 let a=reg.admit(&ch,&h.evidence,&h.policy,&h.highwater,&proof).unwrap();
 let entry=Entry{challenge:ch,issuer_signature:hex::encode(signed),historical_signatures:old.map(hex::encode),fresh_signatures:fresh.map(hex::encode),evidence_id:id,head:a.head};
 let mut r=Row{entry,object_hash:object,previous:outer,head:String::new()};
 r.head=hash(serde_json::json!(["ALCHEMICAL-158R:row:v1",identity,r.previous,r.object_hash,r.entry,"HOLD"]).to_string().as_bytes());outer=r.head.clone();
 serde_json::to_writer(&mut out,&r).unwrap();out.write_all(b"\n").unwrap();
 }
 out.sync_all().unwrap();fs::write(root.join("anchor"),format!("{}\n{}\n",outer,reg.head())).unwrap();return
 }
 let repo=Repository::open(root).unwrap();let bytes=fs::read(root.join("registry.jsonl")).unwrap();let anchor=fs::read_to_string(root.join("anchor")).unwrap();let mut lines=anchor.lines();let head=lines.next().unwrap();let inner=lines.next().unwrap();
 let baseline=metrics::reset();let start=Instant::now();
 let (count,actual,admission)=match mode.as_str(){
 "original-arena"=>{let s=alchemical_158r::replay(&bytes,&repo,&t,&alchemical_158r::Pin{count:n as u64,head}).unwrap();(s.count,s.head,s.admission_head)},
 "original-stream"=>{let s=alchemical_159r::replay(&bytes,&repo,&t,&alchemical_159r::Pin{count:n as u64,head}).unwrap();(s.count,s.head,s.admission_head)},
 "arena"=>{let s=arena::replay(&bytes,&repo,&t,&arena::Pin{count:n as u64,head}).unwrap();(s.count,s.head,s.admission_head)},
 "stream"=>{let s=stream::replay(&bytes,&repo,&t,&stream::Pin{count:n as u64,head}).unwrap();(s.count,s.head,s.admission_head)},
 _=>panic!("invalid mode")};
 let elapsed=start.elapsed().as_nanos();let (loads,resident,peak,remaining)=metrics::snapshot();let tracked=mode=="arena"||mode=="stream";if tracked{assert_eq!(loads,n);assert_eq!(resident,if mode=="arena"{n}else{1});}else{assert_eq!(loads,0);assert_eq!(resident,0); }assert_eq!(remaining,0);assert_eq!(count,n as u64);assert_eq!(actual,head);assert_eq!(admission,inner);
 println!("{}",serde_json::json!({"mode":mode,"population":n,"elapsed_ns":elapsed.to_string(),"outer":actual,"inner":admission,"actual_loads":if tracked{Some(loads)}else{None},"peak_resident_objects":if tracked{Some(resident)}else{None},"allocation_baseline_bytes":baseline,"peak_requested_bytes":peak,"peak_above_baseline_bytes":peak.saturating_sub(baseline),"authority":"HOLD"}));
}
