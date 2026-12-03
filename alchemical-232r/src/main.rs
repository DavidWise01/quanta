use std::{fs,io::{Read,Cursor,Write},collections::{BTreeMap,BTreeSet},path::Path};
use serde_json::{Value,json};
use sha2::{Sha256,Digest};
type R<T>=Result<T,Box<dyn std::error::Error>>;
const E:&str="7582314bdef1482613a2db5e4593366afd0abc393d780979e9bf2694b5ad9695";
const M:&str="4ed005065a109223fedbdfb5ec7e3747282b4c0b630361b9a373016d3f5c2f34";
const L:&str="3ac61a55e345b0fb03c9d8cbaeb9c97f37520b5ad8855e80da467ed6117eeab8";
fn h(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn need(ok:bool,s:&str)->R<()>{if ok{Ok(())}else{Err(s.to_owned().into())}}
fn wire(v:&Value)->R<Vec<u8>>{let mut b=serde_json::to_vec(v)?;b.push(10);Ok(b)}
fn archive(p:&Path,pin:&str)->R<BTreeMap<String,Vec<u8>>>{
 let mut raw=Vec::new();fs::File::open(p)?.take((8<<20)+1).read_to_end(&mut raw)?;need(raw.len()<=8<<20&&h(&raw)==pin,"ZIP_PIN")?;
 let mut z=zip::ZipArchive::new(Cursor::new(raw))?;need(z.len()<=4096,"ENTRY_LIMIT")?;
 let mut a=BTreeMap::new();let mut seen=BTreeSet::new();let mut total=0usize;
 for i in 0..z.len(){let mut f=z.by_index(i)?;let name=f.name().to_owned();need(f.enclosed_name().is_some()&&seen.insert(name.clone()),"ENTRY")?;if f.is_dir(){continue}let mut b=Vec::new();(&mut f).take((16<<20)+1).read_to_end(&mut b)?;total+=b.len();need(b.len()<=16<<20&&total<=64<<20,"EXPANSION")?;a.insert(name,b);}
 Ok(a)
}
fn reconstruct(ep:&Path,mp:&Path)->R<Value>{
 let e=archive(ep,E)?;let z=archive(mp,M)?;need(e.len()==3466&&z.len()==1,"INVENTORY")?;
 let raw=z.get("matrix230.json").ok_or("MATRIX")?;let r:Value=serde_json::from_slice(raw)?;
 let original=e.get("report228.json").ok_or("ORIGINAL")?;let o:Value=serde_json::from_slice(original)?;
 let old=o["rows"].as_array().ok_or("ORIGINAL_ROWS")?;let rows=r["rows"].as_array().ok_or("ROWS")?;
 need(old.len()==1540&&rows.len()==6160&&r["schema"]=="ALCHEMICAL-230R:v1"&&r["authority"]=="HOLD"&&r["paired_mutations"]==6160&&r["rejections"]==12320&&r["controls"]==4,"REPORT")?;
 let mut out=Vec::with_capacity(6160);let mut seen=BTreeSet::new();
 for (i,c) in old.iter().enumerate(){let ordinal=c["ordinal"].as_u64().ok_or("ORDINAL")?;let stage=c["stage"].as_str().ok_or("STAGE")?;let base=format!("interrupted228/{ordinal:04}-{stage}");
 for (k,(mutation,path)) in [("receipt",format!("{base}/local/receipt.json")),("signature",format!("{base}/prepared-ack.json")),("acknowledgment",format!("{base}/external/ack.json")),("classification","report228.json".into())].iter().enumerate(){
 let x=&rows[4*i+k];need(seen.insert((ordinal,stage,*mutation))&&x["ordinal"]==ordinal&&x["stage"]==stage&&x["mutation"]==*mutation,"IDENTITY")?;
 let b=e.get(path);let digest=b.map(|b|h(b));need(x["original_sha256"]==json!(digest),"ORIGINAL_DIGEST")?;
 let changed=match *mutation{
 "receipt"=>Some(h(b"invalid receipt")),
 "signature"=>{let mut a:Value=serde_json::from_slice(b.ok_or("SIGNATURE")?)?;a["signature"]=json!("0".repeat(128));Some(h(&wire(&a)?))},
 "acknowledgment"=>if b.is_some(){None}else{Some(h(e.get(&format!("{base}/prepared-ack.json")).ok_or("PREPARED")?))},
 _=>{let mut a=o.clone();a["rows"][i]["classification"]=json!("SUBSTITUTED");Some(h(&wire(&a)?))}
 };
 need(x["mutated_sha256"]==json!(changed)&&changed!=digest,"MUTATION_DIGEST")?;
 for v in ["rust","python"]{need(x[v]["exit"]==1&&!x[v]["diagnostic"].as_str().unwrap_or("").trim().is_empty(),"DECISION")?;}
 out.push(json!({"original_case":c,"evidence_path":path,"observed_mutation":x}));
 }}
 need(seen.len()==6160,"COVERAGE")?;
 Ok(json!({"schema":"ALCHEMICAL-231R:v1","authority":"HOLD","original_evidence_zip_sha256":E,"mutation_report_zip_sha256":M,"mutation_report_sha256":h(raw),"paired_mutations":6160,"observed_rejections":12320,"reported_controls":4,"rows":out}))
}
fn run()->R<()>{
 let a:Vec<_>=std::env::args().collect();need(a.len()==4,"USAGE evidence matrix output")?;
 let v=reconstruct(Path::new(&a[1]),Path::new(&a[2]))?;let b=wire(&v)?;need(h(&b)==L,"LEDGER_PIN")?;
 let mut c=v.clone();need(c==v,"CONTROL")?;let n=6160;let mut rejects=0;
 for i in 0..n{let old=c["rows"].as_array_mut().ok_or("ROWS")?.remove(i);need(c!=v,"DELETE")?;rejects+=1;
 c["rows"].as_array_mut().unwrap().insert(i,old.clone());c["rows"].as_array_mut().unwrap().insert(i,old.clone());need(c!=v,"DUPLICATE")?;rejects+=1;c["rows"].as_array_mut().unwrap().remove(i);
 c["rows"][i]["observed_mutation"]["rust"]["diagnostic"]=json!("SUBSTITUTED_DIAGNOSTIC_232R");need(c!=v,"SUBSTITUTE")?;rejects+=1;c["rows"][i]=old;}
 need(rejects==18480&&c==v&&wire(&c)?==b,"TERMINAL")?;
 let mut f=fs::OpenOptions::new().create_new(true).write(true).open(&a[3])?;f.write_all(&b)?;f.sync_all()?;
 println!("PASS: 6160 rows; 12320 retained rejections; 18480 structural rejections; 2 controls; ledger {}; HOLD",h(&b));Ok(())
}
fn main(){if let Err(e)=run(){eprintln!("HOLD: {e}");std::process::exit(1)}}
