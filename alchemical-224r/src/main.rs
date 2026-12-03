use std::{fs,io::{Read,Cursor,Write},path::Path,collections::{BTreeMap,BTreeSet}};
use serde_json::{Value,json};
use sha2::{Sha256,Digest};
type R<T>=Result<T,Box<dyn std::error::Error>>;
const ZIP:&str="ab6c40e2bb6697a2dc7abf3d59467d3b3913fba360dace3f2bd047d225ba1e9b";
const PIN:&str="bbedb610bf0bb39ad8ddc20bc575d6f6ea1182f9589b2fb24b9f890476709078";
const LEDGER:&str="12b71cac2ffe3bd3b03605e7fe22b6a9d66b9ce5462e36ac9afaceed60741b5f";
fn h(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn need(x:bool,s:&str)->R<()>{if x{Ok(())}else{Err(s.to_owned().into())}}
fn read(p:&Path,max:usize)->R<Vec<u8>>{let mut b=Vec::new();fs::File::open(p)?.take((max+1)as u64).read_to_end(&mut b)?;need(b.len()<=max,"LIMIT")?;Ok(b)}
fn archive(p:&Path,pin:&str)->R<BTreeMap<String,Vec<u8>>>{
 let b=read(p,8<<20)?;need(h(&b)==pin,"ZIP_PIN")?;
 let mut z=zip::ZipArchive::new(Cursor::new(b))?;need(z.len()<=4096,"ZIP_COUNT")?;
 let mut entries=BTreeMap::new();let mut total=0;
 for i in 0..z.len(){let mut f=z.by_index(i)?;need(f.enclosed_name().is_some()&&!f.is_dir(),"ZIP_PATH")?;let name=f.name().to_owned();let mut b=Vec::new();(&mut f).take(8<<20).read_to_end(&mut b)?;total+=b.len();need(total<=16<<20,"ZIP_LIMIT")?;need(entries.insert(name,b).is_none(),"ZIP_DUPLICATE")?;}
 Ok(entries)
}
fn reconstruct(root:&Path)->R<Value>{
 let z=archive(&root.join("alchemical-219r-frozen-corpus.zip"),ZIP)?;
 let raw=z.get("frozen219/manifest.json").ok_or("MANIFEST")?;need(h(raw)==PIN,"MANIFEST_PIN")?;
 let m:Value=serde_json::from_slice(raw)?;let files=m["files"].as_object().ok_or("FILES")?;need(files.len()==1237,"FILE_COUNT")?;
 for (p,d) in files{need(h(z.get(&format!("frozen219/{p}")).ok_or("CORPUS_FILE")?)==d.as_str().ok_or("DIGEST")?,"CORPUS_DIGEST")?;}
 let mut rows=Vec::new();let mut sources=Vec::new();let mut seen=BTreeSet::new();
 for (n,count,zh,rh) in [(221,291,"00c6943df78778dc8da8068482498dbda07d344d1a09a68ae502e7e1fef110f8","9f14fe4e2706631f0873c38c045e1cb76bd58bfaf62beb2fb55b1ef7bdde7853"),(222,3420,"6c92c9461543567268543641456c35e9b12d7d23e43e066756ce771ceecf8226","154cf498b82ae417335a1de9ffab3059ff8c53a99cd0904d39a02a130b6449aa")]{
 let z=archive(&root.join(format!("matrix{n}.zip")),zh)?;need(z.len()==1,"REPORT_SET")?;
 let raw=z.get(&format!("matrix{n}.json")).ok_or("REPORT_FILE")?;need(h(raw)==rh,"REPORT_PIN")?;
 let r:Value=serde_json::from_slice(raw)?;need(r["schema"]==format!("ALCHEMICAL-{n}R:v1")&&r["authority"]=="HOLD"&&r["original_zip_sha256"]==ZIP&&r["original_manifest_sha256"]==PIN,"REPORT_ANCESTRY")?;
 let rr=r["rows"].as_array().ok_or("ROWS")?;need(rr.len()==count&&r["mutation_cases"]==count&&r["rejection_decisions"]==2*count&&r["control_acceptances"]==4,"COUNTS")?;
 for c in ["baseline","terminal"]{let a=r[c].as_array().ok_or("CONTROL")?;need(a.len()==2&&a.iter().all(|v|v["decision"]=="ACCEPT"&&v["diagnostic"].as_str().unwrap_or("").starts_with("PASS:")),"CONTROL")?;}
 let mut expected=BTreeSet::new();for p in files.keys(){if p.starts_with("cases/")== (n==222){for k in ["deletion","truncation","substitution"]{expected.insert((p.clone(),k.to_owned()));}}}
 for (i,x) in rr.iter().enumerate(){let p=x["record"].as_str().ok_or("PATH")?;let k=x["mutation"].as_str().ok_or("MUTATION")?;let id=(p.to_owned(),k.to_owned());need(expected.remove(&id)&&seen.insert(id),"ROW_IDENTITY")?;need(files.get(p)==Some(&x["original_sha256"]),"ROW_ANCESTRY")?;
 for v in ["rust","python"]{need(x[v]["decision"]=="REJECT"&&x[v]["diagnostic"].as_str().unwrap_or("").starts_with("HOLD:"),"ROW_DECISION")?;}
 need((x["test_manifest_sha256"]==PIN)==(k!="substitution"),"ROW_PIN")?;
 rows.push(json!({"source":n,"ordinal":i,"original":x}));}
 need(expected.is_empty(),"COVERAGE")?;sources.push(json!({"revision":n,"zip_sha256":zh,"json_sha256":rh,"baseline":r["baseline"],"terminal":r["terminal"]}));
 }
 need(seen.len()==3711,"TOTAL")?;
 Ok(json!({"schema":"ALCHEMICAL-223R:v1","authority":"HOLD","original_zip_sha256":ZIP,"original_manifest_sha256":PIN,"sources":sources,"records":1237,"paired_mutations":3711,"rejections":7422,"controls":8,"rows":rows}))
}
fn wire(v:&Value)->R<Vec<u8>>{let mut b=serde_json::to_vec(v)?;b.push(10);Ok(b)}
// Full structural parity; comparison short-circuits at the first divergent row.
fn verify(original:&Value,candidate:&Value)->bool{original==candidate}
fn run()->R<()>{
 let args:Vec<_>=std::env::args().collect();need(args.len()==3,"USAGE root output")?;
 let original=reconstruct(Path::new(&args[1]))?;let b=wire(&original)?;need(h(&b)==LEDGER,"LEDGER_PARITY")?;
 let reference=archive(&Path::new(&args[1]).join("ledger223.zip"),"49e6ddcd790ad1f91b1ae2c9ad0a6d1360e033cb418dc47bd8cdcc48e84e4533")?;
 need(reference.len()==1&&reference.get("ledger223.json")==Some(&b),"HOSTED_LEDGER_BYTES")?;
 let mut candidate=original.clone();need(verify(&original,&candidate),"CONTROL")?;
 let n=original["rows"].as_array().ok_or("ROWS")?.len();let mut count=0;
 for i in 0..n{
 let rows=candidate["rows"].as_array_mut().ok_or("ROWS")?;let old=rows.remove(i);
 need(!verify(&original,&candidate),"DELETE_ACCEPTED")?;count+=1;
 candidate["rows"].as_array_mut().unwrap().insert(i,old.clone());
 candidate["rows"].as_array_mut().unwrap().insert(i,old.clone());
 need(!verify(&original,&candidate),"DUPLICATE_ACCEPTED")?;count+=1;
 candidate["rows"].as_array_mut().unwrap().remove(i);
 candidate["rows"][i]["original"]["rust"]["diagnostic"]=json!("HOLD: substituted diagnostic");
 need(!verify(&original,&candidate),"SUBSTITUTE_ACCEPTED")?;count+=1;
 candidate["rows"][i]=old;
 }
 need(count==11133&&verify(&original,&candidate)&&wire(&candidate)?==b,"TERMINAL")?;
 let mut out=fs::OpenOptions::new().write(true).create_new(true).open(&args[2])?;out.write_all(&b)?;out.sync_all()?;
 println!("PASS: native ledger parity {}; {} mutation rejections; 2 controls; HOLD",h(&b),count);Ok(())
}
fn main(){if let Err(e)=run(){eprintln!("HOLD: {e}");std::process::exit(1)}}
