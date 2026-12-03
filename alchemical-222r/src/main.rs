use std::{fs,path::{Path,PathBuf},collections::{BTreeMap,BTreeSet},io::Read};
use serde_json::{Value,json};
use sha2::{Sha256,Digest};
use ed25519_dalek::{VerifyingKey,Signature};
type R<T>=Result<T,Box<dyn std::error::Error>>;
fn need(b:bool,s:&str)->R<()>{if b{Ok(())}else{Err(s.to_owned().into())}}
fn h(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn j(v:Value)->String{h(v.to_string().as_bytes())}
fn read(p:&Path,limit:usize)->R<Vec<u8>>{need(fs::symlink_metadata(p)?.file_type().is_file(),"FILE_IDENTITY")?;let mut b=Vec::new();fs::File::open(p)?.take((limit+1)as u64).read_to_end(&mut b)?;need(b.len()<=limit,"FILE_LIMIT")?;Ok(b)}
fn strv(v:&Value)->R<&str>{v.as_str().ok_or_else(||"STRING".into())}
fn walk(root:&Path,p:&Path,set:&mut BTreeSet<String>)->R<()>{for x in fs::read_dir(p)?{let x=x?;let t=x.file_type()?;if t.is_dir(){walk(root,&x.path(),set)?}else{need(t.is_file(),"IDENTITY")?;set.insert(x.path().strip_prefix(root)?.to_str().ok_or("PATH")?.into());need(set.len()<=4097,"COUNT")?}}Ok(())}
fn canonical_checkpoint(c:&Value)->R<Vec<u8>>{
 let a=&c["inventory"];let s=format!("{{\"sequence\":{},\"previous\":{},\"inventory\":{{\"trust\":{},\"count\":{},\"head\":{}}},\"custodian\":{},\"signature\":{}}}\n",c["sequence"],c["previous"],a["trust"],a["count"],a["head"],c["custodian"],c["signature"]);Ok(s.into_bytes())
}
fn verify(root:&Path,pin:&str)->R<()>{
 let raw=read(&root.join("manifest.json"),1<<20)?;need(h(&raw)==pin,"MANIFEST_PIN")?;let m:Value=serde_json::from_slice(&raw)?;
 need(m["schema"]=="ALCHEMICAL-219R:v1"&&m["authority"]=="HOLD","SCHEMA")?;
 let files=m["files"].as_object().ok_or("FILES")?;let mut actual=BTreeSet::new();walk(root,root,&mut actual)?;let mut expected:BTreeSet<String>=files.keys().cloned().collect();expected.insert("manifest.json".into());need(actual==expected,"FILE_SET")?;
 for (rel,d) in files{need(!rel.starts_with('/')&&rel.split('/').all(|x|!["",".",".."].contains(&x)),"PATH")?;need(h(&read(&root.join(rel),1<<20)?)==strv(d)?,"FILE_DIGEST")?}
 let key:[u8;32]=hex::decode(strv(&m["custodian_key"])?)?.try_into().map_err(|_|"KEY")?;let public=VerifyingKey::from_bytes(&key)?;need(!public.is_weak(),"KEY")?;
 let trust=j(json!(["ALCHEMICAL-218R:trust:v1",hex::encode(key)]));let mut prev=j(json!(["ALCHEMICAL-218R:genesis:v1",trust]));
 let ordered=m["ordered_seals"].as_array().ok_or("ORDER")?;let anchors=m["anchors"].as_array().ok_or("ANCHORS")?;need(ordered.len()==48&&anchors.len()==49,"COUNTS")?;
 let mut entries=BTreeMap::<String,String>::new();
 for n in 0..49{
 if n>0{let seal=strv(&ordered[n-1])?;need(seal.len()==64&&seal.bytes().all(|x|x.is_ascii_digit()||(b'a'..=b'f').contains(&x)),"SEAL")?;
 let b=read(&root.join(format!("receipts/{seal}.evidence.json")),8192)?;let e:Value=serde_json::from_slice(&b)?;
 need(e["seal"]==seal&&e["schema"]=="ALCHEMICAL-216R:v1","RECEIPT")?;
 need(j(json!(["ALCHEMICAL-216R:evidence:v1",e["schema"],e["reservation"],e["historical_snapshot"],e["checkpoint"],e["lock"],e["observation"]]))==seal,"RECEIPT_SEAL")?;
 let o=&e["observation"];need(o["authority"]=="HOLD"&&o["retry_authorized"]==false&&o["mutation_authorized"]==false&&o["pin"]==e["reservation"],"AUTHORITY")?;
 let pos=(n-1)/4+1;let stage=["RESERVATION_SYNCED","CONSUMPTION_SYNCED","CHECKPOINT_SYNCED","CUSTODY_VERIFIED"][(n-1)%4];need(e["checkpoint"]==stage&&o["class"]==["Reserved","ConsumedOnly","Complete","Complete"][(n-1)%4],"CLASS")?;
 let rel=format!("cases/{pos}-{stage}");let case=root.join(&rel);need(read(&case.join("receipt.json"),8192)?==b,"CASE_RECEIPT")?;
 let baseline: BTreeMap<String,Vec<u8>>=serde_json::from_slice(&read(&case.join("baseline.json"),1<<20)?)?;need(baseline.len()==3*(pos-1)+1,"BASELINE_COUNT")?;
 let mut digests=BTreeMap::new();for (p,v) in baseline{need(files.contains_key(&format!("{rel}/{p}")),"BASELINE_PATH")?;need(read(&case.join(&p),16384)?==v,"ANCESTRY")?;digests.insert(p,h(&v));}
 need(j(json!(["ALCHEMICAL-216R:snapshot:v1",digests]))==strv(&e["historical_snapshot"])?,"SNAPSHOT")?;
 let lock=read(&case.join("reservations/reservation.lock"),64)?;need(lock==strv(&e["reservation"])?.as_bytes()&&h(&lock)==strv(&e["lock"])?,"LOCK")?;
 let r:Value=serde_json::from_slice(&read(&case.join(format!("reservations/{pos:08}.reservation.json")),16384)?)?;need(j(json!(["ALCHEMICAL-214R:reservation:v1",r]))==strv(&e["reservation"])?,"RESERVATION")?;

 // Reconstruct the exact case path set and preparation tuple from the retained ancestry.
 let prepared:Value=serde_json::from_slice(&read(&case.join("prepared.json"),1<<20)?)?;
 let tuple=prepared.as_array().ok_or("PREPARATION")?;need(tuple.len()==5&&tuple[0]==r,"PREPARATION_RESERVATION")?;
 let ps=tuple[1].as_array().ok_or("PREPARATION_PERMITS")?;let aa=tuple[2].as_array().ok_or("PREPARATION_ANCHORS")?;
 need(ps.len()==pos-1&&aa.len()==pos&&aa.last()==Some(&r["before"]),"PREPARATION_HISTORY")?;
 let wk: [u8;32]=serde_json::from_value(tuple[3].clone())?;let ck:[u8;32]=serde_json::from_value(tuple[4].clone())?;
 need(wk!=ck&&wk!=key&&ck!=key,"KEY_SEPARATION")?;
 let wt=j(json!(["ALCHEMICAL-209R:witness:v1",hex::encode(wk)]));
 let ct=j(json!(["ALCHEMICAL-213R:trust:v1",hex::encode(ck)]));
 need(r["before"]["trust"]==wt&&r["checkpoint_before"]["custodian"]==ct,"PREPARATION_KEYS")?;
 let mut expected_paths:BTreeSet<String>=digests.keys().cloned().collect();
 let slot=j(json!(["ALCHEMICAL-210R:consumption:v1",wt,r["permit"]["challenge"]]));
 let marker=format!("consumed/{slot}.consumed.json");let checkpoint_path=format!("checkpoints/{pos:08}.checkpoint.json");
 expected_paths.extend(["prepared.json".into(),"baseline.json".into(),"receipt.json".into(),"reservations/reservation.lock".into(),format!("reservations/{pos:08}.reservation.json")]);
 if stage!="RESERVATION_SYNCED"{expected_paths.insert(marker.clone());let v:Value=serde_json::from_slice(&read(&case.join(&marker),4096)?)?;need(v==r["permit"],"CURRENT_PERMIT")?;let mut b=serde_json::to_vec(&v)?; // canonical struct wire verified against reconstructed inventory below
 let _=&mut b;
 }
 if stage=="CHECKPOINT_SYNCED"||stage=="CUSTODY_VERIFIED"{expected_paths.insert(checkpoint_path.clone());let v:Value=serde_json::from_slice(&read(&case.join(&checkpoint_path),4096)?)?;need(v==r["checkpoint"],"CURRENT_CHECKPOINT")?;}
 let prefix=format!("{rel}/");let observed_paths:BTreeSet<String>=files.keys().filter_map(|p|p.strip_prefix(&prefix).map(str::to_owned)).collect();
 need(observed_paths==expected_paths,"CASE_PATH_SET")?;
 // Verify preparation permits and anchors against the exact historical marker bytes.
 let mut historic=BTreeMap::<String,String>::new();
 let wp=VerifyingKey::from_bytes(&wk)?;let cp=VerifyingKey::from_bytes(&ck)?;need(!wp.is_weak()&&!cp.is_weak(),"PREPARATION_KEYS")?;
 let mut previous=j(json!(["ALCHEMICAL-213R:genesis:v1",wt,ct]));
 for i in 0..pos{
 if i>0{let p=&ps[i-1];let s=j(json!(["ALCHEMICAL-210R:consumption:v1",wt,p["challenge"]]));let bytes=read(&case.join(format!("consumed/{s}.consumed.json")),4096)?;let v:Value=serde_json::from_slice(&bytes)?;need(v==*p,"PREPARATION_PERMIT")?;historic.insert(s,h(&bytes));}
 let a=json!({"trust":wt,"count":i,"head":j(json!(["ALCHEMICAL-211R:inventory:v1",wt,historic]))});need(a==aa[i],"PREPARATION_ANCHOR")?;
 let b=read(&case.join(format!("checkpoints/{i:08}.checkpoint.json")),4096)?;let c:Value=serde_json::from_slice(&b)?;
 need(c["sequence"]==i&&c["previous"]==previous&&c["inventory"]==a&&c["custodian"]==ct,"HISTORICAL_CHECKPOINT")?;
 cp.verify_strict(json!(["ALCHEMICAL-213R:checkpoint:v1",i,previous,a,ct,"HOLD",false]).to_string().as_bytes(),&Signature::from_slice(&hex::decode(strv(&c["signature"])?)?)?)?;
 previous=h(&b);
 }
 need(r["checkpoint_before"]["head"]==previous&&r["checkpoint_before"]["count"]==pos&&r["checkpoint_before"]["witness"]==wt,"PREPARATION_HEAD")?;
 // The current marker and checkpoint must match the exact serialized wire bytes, not just parsed values.
 if stage!="RESERVATION_SYNCED"{let b=read(&case.join(&marker),4096)?;historic.insert(slot,h(&b));let a=json!({"trust":wt,"count":pos,"head":j(json!(["ALCHEMICAL-211R:inventory:v1",wt,historic]))});need(a==r["checkpoint"]["inventory"],"CURRENT_INVENTORY")?;}
 if stage=="CHECKPOINT_SYNCED"||stage=="CUSTODY_VERIFIED"{let b=read(&case.join(&checkpoint_path),4096)?;let c:Value=serde_json::from_slice(&b)?;need(c["previous"]==previous&&c["sequence"]==pos&&c["custodian"]==ct,"CURRENT_LINK")?;cp.verify_strict(json!(["ALCHEMICAL-213R:checkpoint:v1",pos,previous,c["inventory"],ct,"HOLD",false]).to_string().as_bytes(),&Signature::from_slice(&hex::decode(strv(&c["signature"])?)?)?)?;need(b==canonical_checkpoint(&c)?,"CURRENT_CHECKPOINT_WIRE")?;}
 need(entries.insert(seal.into(),h(&b)).is_none(),"DUPLICATE")?;
 }
 let a=json!({"count":n,"head":j(json!(["ALCHEMICAL-217R:inventory:v1",entries]))});need(a==anchors[n],"PREFIX")?;
 let b=read(&root.join(format!("finality/{n:08}.finality.json")),4096)?;let f:Value=serde_json::from_slice(&b)?;
 need(f["sequence"]==n&&f["previous"]==prev&&f["inventory"]==a&&f["custodian"]==trust,"FINALITY_LINK")?;
 let sig=Signature::from_slice(&hex::decode(strv(&f["signature"])?)?)?;public.verify_strict(json!(["ALCHEMICAL-218R:finality:v1",n,prev,a,trust,"HOLD",false]).to_string().as_bytes(),&sig)?;prev=h(&b);
 }
 need(m["finality_head"]==json!({"count":49,"head":prev,"trust":trust}),"FINALITY_HEAD")?;println!("PASS: 48 receipts, 49 checkpoints; HOLD");Ok(())
}
fn main(){let a:Vec<String>=std::env::args().collect();if a.len()!=3{std::process::exit(2)}if let Err(e)=verify(&PathBuf::from(&a[1]),&a[2]){eprintln!("HOLD: {e}");std::process::exit(1)}}
