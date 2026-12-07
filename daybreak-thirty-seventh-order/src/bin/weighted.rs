use sha2::{Digest,Sha256};
use serde::{Deserialize,Serialize};
use std::{fs,io::Write};
#[derive(Serialize,Deserialize)]struct Row{index:usize,counts:[u64;2],prev:String,hash:String}
#[derive(Serialize,Deserialize)]struct Checkpoint{rows:Vec<Row>,pin:String}
#[derive(Serialize,Deserialize)]struct Envelope{checkpoint:Checkpoint,digest:String}
const EXPECTED:[[u64;2];9]=[[234692304,27582720],[234289968,27557376],[240917424,27962880],[240491328,27937536],[240491328,27937536],[250692288,28520448],[251154816,28545792],[250692288,28520448],[257311824,28875264]];
fn sha(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn verify(raw:&[u8],count:usize,pin:&str)->bool{
 let Ok(e)=serde_json::from_slice::<Envelope>(raw)else{return false};
 if e.checkpoint.rows.len()!=count||count>9||e.checkpoint.pin!=pin{return false}
 if serde_json::to_vec(&e).unwrap()!=raw||sha(&serde_json::to_vec(&e.checkpoint).unwrap())!=e.digest{return false}
 let mut prev="0".repeat(64);
 for (i,r) in e.checkpoint.rows.iter().enumerate(){if r.index!=i||r.counts!=EXPECTED[i]||r.prev!=prev||r.hash!=sha(format!("DB45-BATCH|{}|{}|{}|{}",i,r.counts[0],r.counts[1],prev).as_bytes()){return false}prev=r.hash.clone()}
 prev==pin
}
fn gate(a:&[u8],b:&[u8],len:usize,count:usize,pin:&str)->bool{a.len()==len&&b.len()==len&&a==b&&verify(a,count,pin)&&verify(b,count,pin)}
fn main(){
 let final_report:serde_json::Value=serde_json::from_slice(&fs::read("browser/coverage.json").unwrap()).unwrap();
 let(mut structural,mut explicit,mut prefixes)=(0u64,0u64,0u64);
 for i in 1..=9{let a=fs::read(format!("native/batch-{}.json",i)).unwrap();let b=fs::read(format!("browser/intermediate/batch-{}.json",i)).unwrap();let n=a.len();let pin=final_report["rows"][i-1]["hash"].as_str().unwrap();assert!(gate(&a,&b,n,i,pin));
 let before=structural+explicit;
 for l in 0..=n{for r in 0..=n{if l==n&&r==n{continue}assert!(!gate(&a[..l],&b[..r],n,i,pin));structural+=8*(l+r) as u64;prefixes+=1;}}
 for side in 0..2{let mut m=if side==0{a.clone()}else{b.clone()};for k in 0..n{for bit in 0..8{m[k]^=1<<bit;assert!(!if side==0{gate(&m,&b,n,i,pin)}else{gate(&a,&m,n,i,pin)});m[k]^=1<<bit;explicit+=1;}}}
 assert_eq!(structural+explicit-before,8*n as u64*(n as u64+1).pow(2));}
 assert_eq!(prefixes,13556616);assert_eq!(explicit,161856);assert_eq!(structural,160889010144);
 let report=serde_json::json!({"represented":(structural+explicit).to_string(),"structural":structural.to_string(),"explicit":explicit.to_string()});
 let mut f=fs::OpenOptions::new().write(true).create_new(true).open("weighted-rust.json").unwrap();f.write_all(&serde_json::to_vec(&report).unwrap()).unwrap();f.sync_all().unwrap();println!("{}",report);
}
