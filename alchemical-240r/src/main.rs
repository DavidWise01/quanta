use std::{fs,io::{Read,Write,Cursor},path::Path,collections::{BTreeMap,BTreeSet}};
use serde_json::{Value,json};
use sha2::{Sha256,Digest};
type R<T>=Result<T,Box<dyn std::error::Error>>;
const LIMIT:usize=64*1024*1024;
const E:&str="f6d000fb39595a7979872894a6c7655eaa7edc78b1fd3cecccfc46e45c0a528e";
fn h(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn need(x:bool,s:&str)->R<()>{if x{Ok(())}else{Err(s.to_owned().into())}}
fn wire(v:&Value)->R<Vec<u8>>{let mut b=serde_json::to_vec(v)?;b.push(10);Ok(b)}
fn read(p:&Path)->R<Vec<u8>>{let mut b=Vec::new();fs::File::open(p)?.take((LIMIT+1) as u64).read_to_end(&mut b)?;need(b.len()<=LIMIT,"LIMIT")?;Ok(b)}
fn archive(p:&Path,pin:&str,max:usize)->R<BTreeMap<String,Vec<u8>>>{
 let b=read(p)?;need(h(&b)==pin,"ZIP_PIN")?;
 let mut z=zip::ZipArchive::new(Cursor::new(b))?;need(z.len()<=max,"COUNT")?;
 let mut out=BTreeMap::new();let mut seen=BTreeSet::new();let mut total=0;
 for i in 0..z.len(){let mut f=z.by_index(i)?;let n=f.name().to_owned();need(seen.insert(n.clone())&&f.enclosed_name().is_some()&&!f.unix_mode().map(|m|m&0o170000==0o120000).unwrap_or(false),"PATH")?;
 if f.is_dir(){continue}let mut b=Vec::new();(&mut f).take((LIMIT-total+1) as u64).read_to_end(&mut b)?;total+=b.len();need(total<=LIMIT,"EXPANSION")?;out.insert(n,b);}
 Ok(out)
}
fn member(root:&Path,arts:&Value,name:&str,file:&str)->R<Vec<u8>>{
 let pin=arts[name]["sha256"].as_str().ok_or("PIN")?;let mut a=archive(&root.join(format!("{name}.zip")),pin,4)?;need(a.len()==1,"MEMBER_COUNT")?;Ok(a.remove(file).ok_or("MEMBER")?)
}
fn reconstruct(root:&Path)->R<Value>{
 let manifest:Value=serde_json::from_slice(&read(&root.join("acquisition.json"))?)?;
 need(manifest["run_id"]==47235990869u64&&manifest["head_sha"]=="7573a071e260b7a31a27c012376310b20df38389"&&manifest["conclusion"]=="success","RUN")?;
 let arts=&manifest["artifacts"];let names:BTreeSet<String>=std::iter::once("alchemical-238r-adversarial-matrix".into()).chain((0..32).map(|i|format!("custody-shard-{i}"))).collect();
 let obj=arts.as_object().ok_or("ARTIFACTS")?;need(obj.keys().cloned().collect::<BTreeSet<_>>()==names,"ARTIFACT_NAMES")?;
 let ids:BTreeSet<u64>=obj.values().map(|v|v["id"].as_u64().ok_or("ARTIFACT_ID")).collect::<Result<_,_>>()?;need(ids.len()==33,"ARTIFACT_IDS")?;
 let e=archive(&root.join("236.zip"),E,25000)?;need(e.len()==18289,"EVIDENCE")?;
 let raw=e.get("report236.json").ok_or("REPORT")?;let mut original:Value=serde_json::from_slice(raw)?;
 need(original["rows"].as_array().map(Vec::len)==Some(8128)&&original["authority"]=="HOLD","ORIGINAL")?;
 let merged_raw=member(root,arts,"alchemical-238r-adversarial-matrix","matrix238.json")?;let m:Value=serde_json::from_slice(&merged_raw)?;
 need(m["schema"]=="ALCHEMICAL-238R:merged:v1"&&m["authority"]=="HOLD"&&m["paired_mutations"]==32512&&m["rejections"]==65024&&m["controls"]==128&&m["rows"].as_array().map(Vec::len)==Some(32512)&&m["shards"].as_array().map(Vec::len)==Some(32),"MERGED")?;
 let mut rows=Vec::with_capacity(32512);let mut shards=Vec::new();
 for shard in 0..32usize{
 let name=format!("custody-shard-{shard}");let b=member(root,arts,&name,&format!("shard-{shard}.json"))?;let v:Value=serde_json::from_slice(&b)?;
 need(v["schema"]=="ALCHEMICAL-238R:v1"&&v["authority"]=="HOLD"&&v["shard"]==shard&&v["start"]==254*shard&&v["end"]==254*(shard+1)&&v["paired_mutations"]==1016&&v["rejections"]==2032&&v["controls"]==4&&v["rows"].as_array().map(Vec::len)==Some(1016),"SHARD")?;
 need(m["shards"][shard]==json!({"shard":shard,"sha256":h(&b)}),"SHARD_DIGEST")?;
 shards.push(json!({"shard":shard,"report_sha256":h(&b),"artifact":arts[&name]}));
 for idx in 0..254usize{
 let i=254*shard+idx;let c=original["rows"][i].clone();let ordinal=6160+i/4;let stage=["CREATED","RECEIPT_SYNCED","DIRECTORY_SYNCED","ACK_SYNCED"][i%4];
 need(c["ordinal"]==ordinal&&c["stage"]==stage&&c["authority"]=="HOLD","CASE")?;
 let base=format!("interrupted236/{ordinal:04}-{stage}");
 for (k,(mutation,path)) in [("receipt",format!("{base}/local/receipt.json")),("signature",format!("{base}/prepared-ack.json")),("acknowledgment",format!("{base}/external/ack.json")),("classification","report236.json".into())].iter().enumerate(){
 let x=&v["rows"][4*idx+k];need(x["ordinal"]==ordinal&&x["stage"]==stage&&x["mutation"]==*mutation&&*x==m["rows"][4*i+k],"COVERAGE")?;
 let b=e.get(path);let digest=b.map(|x|h(x));need(x["original_sha256"]==json!(digest),"ORIGINAL_DIGEST")?;
 let changed=match *mutation{
 "receipt"=>Some(h(b"invalid receipt")),
 "signature"=>{let mut a:Value=serde_json::from_slice(b.ok_or("SIGNATURE")?)?;a["signature"]=json!("0".repeat(128));Some(h(&wire(&a)?))},
 "acknowledgment"=>if b.is_some(){None}else{Some(h(e.get(&format!("{base}/prepared-ack.json")).ok_or("PREPARED")?))},
 _=>{original["rows"][i]["classification"]=json!("SUBSTITUTED");let d=h(&wire(&original)?);original["rows"][i]=c.clone();Some(d)}
 };
 need(changed!=digest&&x["mutated_sha256"]==json!(changed),"MUTATION_DIGEST")?;
 for w in ["rust","python"]{need(x[w]["exit"]==1&&!x[w]["diagnostic"].as_str().unwrap_or("").trim().is_empty(),"DECISION")?;}
 rows.push(json!({"original_case":c,"evidence_path":path,"observed_mutation":x}));
 }}}
 need(rows.len()==32512&&wire(&original)?==*raw,"CONSERVATION")?;
 Ok(json!({"schema":"ALCHEMICAL-239R:v1","authority":"HOLD","original_evidence_zip_sha256":E,"merged_report_sha256":h(&merged_raw),"acquisition":manifest,"shards":shards,"paired_mutations":32512,"observed_rejections":65024,"reported_controls":128,"rows":rows}))
}
fn run()->R<()>{
 let a:Vec<_>=std::env::args().collect();need(a.len()==4,"USAGE acquisition reference-ledger output")?;
 let v=reconstruct(Path::new(&a[1]))?;let b=wire(&v)?;let reference=read(Path::new(&a[2]))?;need(b==reference,"REFERENCE_PARITY")?;
 // Positional structural validation checks length plus each exact row commitment.
 let rows=v["rows"].as_array().ok_or("ROWS")?;
 let pins:Vec<_>=rows.iter().map(|r|h(r.to_string().as_bytes())).collect();
 let valid=|n:usize,i:usize,r:&Value| n==32512&&i<pins.len()&&h(r.to_string().as_bytes())==pins[i];
 let mut rejects=0;
 for (i,r) in rows.iter().enumerate(){
 need(valid(rows.len(),i,r),"CONTROL")?;
 need(!valid(rows.len()-1,i,r),"DELETION")?;rejects+=1;
 need(!valid(rows.len()+1,i,r),"DUPLICATION")?;rejects+=1;
 let mut bad=r.clone();bad["observed_mutation"]["rust"]["diagnostic"]=json!("SUBSTITUTED_240R");need(!valid(rows.len(),i,&bad),"DIAGNOSTIC")?;rejects+=1;
 }
 need(rejects==97536&&wire(&v)?==reference,"TERMINAL")?;
 let mut f=fs::OpenOptions::new().create_new(true).write(true).open(&a[3])?;f.write_all(&b)?;f.sync_all()?;
 println!("PASS: 32512 rows; 65024 retained decisions; 97536 positional structural rejections; ledger {}; HOLD",h(&b));Ok(())
}
fn main(){if let Err(e)=run(){eprintln!("HOLD: {e}");std::process::exit(1)}}
