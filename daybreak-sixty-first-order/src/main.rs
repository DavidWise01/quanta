use sha2::{Digest,Sha256};
use fs2::FileExt;
use std::{fs,io::{self,Write},path::Path,collections::HashSet};
const FROZEN:&[u8]=include_bytes!("../../daybreak-forty-second-order/registry/db49-succession.json");
const PIN:&str="a8ed72f16235edbe0486ad5250dc7b71612ad10eace5cf8acd2b38a4b3ebc801";
const CAP:usize=1024;
fn h(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn row(i:usize,kind:&str,evidence:&str,prev:&str)->String{let p=format!("DB51-REGISTRY|{i}|{kind}|{evidence}|{prev}");format!("{p}|{}",h(p.as_bytes()))}
fn tip(r:&str)->&str{r.rsplit('|').next().unwrap()}
fn genesis()->Vec<String>{let a=row(1,"DB49-SUCCESSION",PIN,&"0".repeat(64));let b=row(2,"DB50-RETENTION",&h(FROZEN),tip(&a));vec![a,b]}
fn err(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s)}
fn hex(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
fn read(dir:&Path)->io::Result<Vec<String>>{let mut rows=Vec::new();let mut seen=HashSet::new();let mut prev="0".repeat(64);for i in 1..=CAP{let p=dir.join(format!("record-{i}.txt"));if !p.exists(){break}let s=fs::read_to_string(p)?;let f:Vec<_>=s.split('|').collect();if f.len()!=6||f[0]!="DB51-REGISTRY"||f[1]!=i.to_string()||!hex(f[3])||f[4]!=prev||s!=row(i,f[2],f[3],&prev)||!seen.insert(f[3].to_owned())|| (i>2&&f[2]!="DB52-ADMISSION"){return Err(err("invalid chain"))}prev=f[5].to_owned();rows.push(s);}for e in fs::read_dir(dir)?{let n=e?.file_name().to_string_lossy().into_owned();if n.starts_with("record-")&&n.ends_with(".txt"){let k=n[7..n.len()-4].parse::<usize>().map_err(|_|err("invalid filename"))?;if k==0||k>rows.len()||n!=format!("record-{k}.txt"){return Err(err("gap or foreign record"))}}}let g=genesis();if rows.iter().zip(g.iter()).any(|(a,b)|a!=b){return Err(err("genesis mismatch"))}Ok(rows)}
fn put(dir:&Path,i:usize,s:&str,stop:&str)->io::Result<()>{let dst=dir.join(format!("record-{i}.txt"));let tmp=dir.join(format!("record-{i}.tmp"));let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;if stop=="opened"{std::process::exit(91)}f.write_all(s.as_bytes())?;if stop=="written"{std::process::exit(91)}f.sync_all()?;drop(f);if stop=="synced"{std::process::exit(91)}fs::hard_link(&tmp,&dst)?;if stop=="linked"{std::process::exit(91)}fs::remove_file(tmp)?;if stop=="unlinked"{std::process::exit(91)}fs::File::open(dir)?.sync_all()?;if stop=="directory-synced"{std::process::exit(91)}Ok(())}
fn locked(dir:&Path)->io::Result<fs::File>{fs::create_dir_all(dir)?;let f=fs::OpenOptions::new().read(true).write(true).create(true).open(dir.join("writer.lock"))?;f.lock_exclusive()?;Ok(f)}
fn recover(dir:&Path)->io::Result<Vec<String>>{let r=read(dir)?;for e in fs::read_dir(dir)?{let e=e?;let n=e.file_name().to_string_lossy().into_owned();if n.starts_with("record-")&&n.ends_with(".tmp"){let i=n[7..n.len()-4].parse::<usize>().map_err(|_|err("invalid staging"))?;if i==0||i>CAP||i>r.len()+1||n!=format!("record-{i}.tmp"){return Err(err("unexpected staging"))}if i<=r.len()&&fs::read(e.path())?!=r[i-1].as_bytes(){return Err(err("conflicting staging"))}fs::remove_file(e.path())?;}}fs::File::open(dir)?.sync_all()?;Ok(r)}
fn init(dir:&Path)->io::Result<Vec<String>>{let mut r=recover(dir)?;for s in genesis().into_iter().skip(r.len()){put(dir,r.len()+1,&s,"")?;r.push(s)}Ok(r)}
fn check_pin(r:&[String],count:usize,pin:&str)->io::Result<()>{
 if count<2||count>CAP||r.len()<count||!hex(pin)||tip(&r[count-1])!=pin{return Err(err("retained highwater mismatch"))}Ok(())
}
fn admit(dir:&Path,prev:&str,evidence:&str,count:usize,pin:&str,stop:&str)->io::Result<String>{
 let _guard=locked(dir)?;let observed=read(dir)?;check_pin(&observed,count,pin)?;
 if observed.len()>=CAP||!hex(evidence)||tip(observed.last().unwrap())!=prev||observed.iter().any(|s|s.split('|').nth(3)==Some(evidence)){return Err(err("admission denied"))}
 let r=recover(dir)?;check_pin(&r,count,pin)?;if r!=observed{return Err(err("registry changed during recovery"))}
 if r.len()>=CAP||!hex(evidence)||tip(r.last().unwrap())!=prev||r.iter().any(|s|s.split('|').nth(3)==Some(evidence)){return Err(err("admission denied"))}let s=row(r.len()+1,"DB52-ADMISSION",evidence,prev);put(dir,r.len()+1,&s,stop)?;Ok(tip(&s).to_owned())}
fn highwater(dir:&Path,count:usize,pin:&str)->io::Result<()>{
 let _guard=locked(dir)?;let r=read(dir)?;
 if count<2||count>CAP||r.len()<count||!hex(pin)||tip(&r[count-1])!=pin{return Err(err("retained highwater mismatch"))}Ok(())
}
fn journal(j:&Path,r:&[String])->io::Result<usize>{
 let mut last=1;let mut prev="0".repeat(64);
 for i in 2..=CAP{let p=j.join(format!("pin-{i}.txt"));if !p.exists(){break}
 let raw=fs::read_to_string(p)?;if r.len()<i{return Err(err("journal rollback"))}
 let payload=format!("DB55-HIGHWATER|{i}|{}|{prev}",tip(&r[i-1]));let digest=h(payload.as_bytes());
 if raw!=format!("{payload}|{digest}"){return Err(err("journal mismatch"))}prev=digest;last=i;
 }
 for e in fs::read_dir(j)?{let n=e?.file_name().to_string_lossy().into_owned();if n.starts_with("pin-")&&n.ends_with(".txt"){let i=n[4..n.len()-4].parse::<usize>().map_err(|_|err("bad journal name"))?;if i<2||i>last||n!=format!("pin-{i}.txt"){return Err(err("journal gap"))}}}
 if last==1{return Err(err("journal not enrolled"))}Ok(last)
}
fn advance(j:&Path,r:&[String],from:usize,to:usize)->io::Result<()>{advance_at(j,r,from,to,"")}
fn advance_at(j:&Path,r:&[String],from:usize,to:usize,stop:&str)->io::Result<()>{
 let mut prev=if from==1{"0".repeat(64)}else{tip(&fs::read_to_string(j.join(format!("pin-{from}.txt")))?).to_owned()};
 for i in from+1..=to{let payload=format!("DB55-HIGHWATER|{i}|{}|{prev}",tip(&r[i-1]));let digest=h(payload.as_bytes());let raw=format!("{payload}|{digest}");let tmp=j.join(format!("pin-{i}.tmp"));let dst=j.join(format!("pin-{i}.txt"));publish_at(j,&tmp,&dst,&raw,"pin",stop)?;prev=digest;}Ok(())
}
fn separate(dir:&Path,j:&Path)->io::Result<()>{
 if fs::canonicalize(dir)?==fs::canonicalize(j)?{return Err(err("journal must be separate"))}Ok(())
}
fn enroll(dir:&Path,j:&Path)->io::Result<()>{
 let _g=locked(dir)?;let r=read(dir)?;if r.len()!=2{return Err(err("enroll at genesis only"))}
 fs::create_dir(j)?;separate(dir,j)?;let _w=locked(j)?;advance(j,&r,1,2)
}
fn publish_at(dir:&Path,tmp:&Path,dst:&Path,s:&str,kind:&str,stop:&str)->io::Result<()>{
 let cut=|stage:&str|{if stop==format!("{kind}-{stage}"){std::process::exit(91)}};
 let mut f=fs::OpenOptions::new().write(true).create_new(true).open(tmp)?;cut("opened");f.write_all(s.as_bytes())?;cut("written");f.sync_all()?;drop(f);cut("synced");fs::hard_link(tmp,dst)?;cut("linked");fs::remove_file(tmp)?;cut("unlinked");fs::File::open(dir)?.sync_all()?;cut("directory-synced");Ok(())
}
fn prepare(j:&Path,i:usize,s:&str,stop:&str)->io::Result<()>{
 publish_at(j,&j.join(format!("prepare-{i}.tmp")),&j.join(format!("prepare-{i}.txt")),s,"prepare",stop)
}
fn clean_journal_staging(j:&Path,r:&[String],last:usize)->io::Result<()>{
 let mut remove=Vec::new();
 for e in fs::read_dir(j)?{let e=e?;let n=e.file_name().to_string_lossy().into_owned();if !n.ends_with(".tmp"){continue}
 let (kind,k)=if let Some(x)=n.strip_prefix("prepare-"){("prepare",x)}else if let Some(x)=n.strip_prefix("pin-"){("pin",x)}else{return Err(err("foreign staging"))};
 let i=k.strip_suffix(".tmp").unwrap_or("").parse::<usize>().map_err(|_|err("bad staging index"))?;
 if i<3||i>CAP||i>last+1||n!=format!("{kind}-{i}.tmp"){return Err(err("unexpected journal staging"))}
 let raw=fs::read(e.path())?;let dst=j.join(format!("{kind}-{i}.txt"));
 if dst.exists(){if raw!=fs::read(dst)?{return Err(err("conflicting journal staging"))}}
 else if kind=="prepare"{if i!=last+1||r.len()!=last{return Err(err("unexpected preparation staging"))}
 if !raw.is_empty(){let text=std::str::from_utf8(&raw).map_err(|_|err("invalid preparation staging"))?;let f:Vec<_>=text.split('|').collect();
 if f.len()!=6||!hex(f[3])||text!=row(i,"DB52-ADMISSION",f[3],tip(&r[last-1]))||r.iter().any(|x|x.split('|').nth(3)==Some(f[3])){return Err(err("invalid preparation staging"))}}}
 else{if i!=last+1||r.len()!=i||fs::read(j.join(format!("prepare-{i}.txt")))?!=r[i-1].as_bytes(){return Err(err("unprepared pin staging"))}
 let prev=tip(&fs::read_to_string(j.join(format!("pin-{last}.txt")))?).to_owned();let p=format!("DB55-HIGHWATER|{i}|{}|{prev}",tip(&r[i-1]));let expected=format!("{p}|{}",h(p.as_bytes()));
 if !prefix_gate(expected.as_bytes(),&raw,false){return Err(err("conflicting pin staging"))}}
 remove.push(e.path());}
 for p in remove{fs::remove_file(p)?}fs::File::open(j)?.sync_all()?;Ok(())
}
fn reconcile(dir:&Path,j:&Path)->io::Result<Vec<String>>{
 let mut r=read(dir)?;let last=journal(j,&r)?;
 clean_receipt_staging(j,&r,last)?;
 validate_receipts(j,&r,last)?;
 if r.len()>last+1{return Err(err("unprepared registry suffix"))}
 // Every completed post-genesis position must retain its preparation.
 for i in 3..=last{if fs::read(j.join(format!("prepare-{i}.txt")))?!=r[i-1].as_bytes(){return Err(err("conflicting preparation"))}}
 clean_journal_staging(j,&r,last)?;
 let i=last+1;let p=j.join(format!("prepare-{i}.txt"));
 for e in fs::read_dir(j)?{let n=e?.file_name().to_string_lossy().into_owned();
 if n.ends_with(".tmp"){return Err(err("unqualified journal staging"))}
 if n.starts_with("prepare-")&&n.ends_with(".txt"){let k=n[8..n.len()-4].parse::<usize>().map_err(|_|err("invalid preparation"))?;if k<3||k>CAP||k>i||n!=format!("prepare-{k}.txt"){return Err(err("foreign preparation"))}}
 }
 if !p.exists(){if r.len()!=last{return Err(err("missing preparation"))}return Ok(r)}
 if i>CAP{return Err(err("capacity"))}
 let s=fs::read_to_string(p)?;let f:Vec<_>=s.split('|').collect();
 let prev=tip(&r[last-1]);if f.len()!=6||!hex(f[3])||s!=row(i,"DB52-ADMISSION",f[3],prev)||r[..last].iter().any(|x|x.split('|').nth(3)==Some(f[3])){return Err(err("invalid prepared successor"))}
 if r.len()==i&&r[i-1]!=s{return Err(err("conflicting published successor"))}
 let staged=dir.join(format!("record-{i}.tmp"));if staged.exists(){let raw=fs::read(&staged)?;if !prefix_gate(s.as_bytes(),&raw,r.len()==i){return Err(err("conflicting registry staging"))}}
 let observed=recover(dir)?;if observed!=r{return Err(err("recovery changed history"))}
 if r.len()==last{put(dir,i,&s,"")?;r.push(s)}
 advance(j,&r,last,i)?;Ok(r)
}
fn guarded(dir:&Path,j:&Path,prev:&str,evidence:&str,count:usize,pin:&str,stop:&str)->io::Result<String>{
 let _g=locked(dir)?;separate(dir,j)?;let _w=locked(j)?;
 guarded_locked(dir,j,prev,evidence,count,pin,stop)
}
fn guarded_locked(dir:&Path,j:&Path,prev:&str,evidence:&str,count:usize,pin:&str,stop:&str)->io::Result<String>{
 let r=reconcile(dir,j)?;
 if count<r.len(){return Err(err("monotonic highwater denied"))}check_pin(&r,count,pin)?;
 if r.len()>=CAP||!hex(evidence)||tip(r.last().unwrap())!=prev||r.iter().any(|s|s.split('|').nth(3)==Some(evidence)){return Err(err("admission denied"))}
 let i=r.len()+1;let s=row(i,"DB52-ADMISSION",evidence,prev);prepare(j,i,&s,stop)?;
 if stop=="prepared"{std::process::exit(91)}
 put(dir,i,&s,stop)?;
 if stop=="registry-published"{std::process::exit(91)}
 let mut next=r;next.push(s);advance_at(j,&next,i-1,i,stop)?;
 if stop=="journal-published"{std::process::exit(91)}
 Ok(tip(next.last().unwrap()).to_owned())
}
fn prefix_gate(expected:&[u8],candidate:&[u8],published:bool)->bool{if published{candidate==expected}else{expected.starts_with(candidate)}}
fn main()->io::Result<()>{let a:Vec<String>=std::env::args().collect();let dir=Path::new(&a[2]);match a[1].as_str(){"inventory"=>{let j=Path::new(&a[3]);let _g=locked(dir)?;separate(dir,j)?;let _w=locked(j)?;let root=inventory68(dir,j)?;if let Some(pin)=a.get(4){if !hex(pin)||*pin!=root{return Err(err("external inventory mismatch"))}}println!("{root}");},"consume"=>println!("{}",consume64(dir,Path::new(&a[3]),&fs::read_to_string(&a[4])?,a.get(5).map(String::as_str).unwrap_or(""))?),"enroll"=>enroll(dir,Path::new(&a[3]))?,"reconcile"=>{let _g=locked(dir)?;let j=Path::new(&a[3]);separate(dir,j)?;let _w=locked(j)?;let r=reconcile(dir,j)?;println!("{}|{}",r.len(),tip(r.last().unwrap()));},"read"=>{let _g=locked(dir)?;let existing=read(dir)?;if existing.len()>2{return Err(err("use reconcile with witness for historical readback"))}let r=init(dir)?;println!("{}|{}",r.len(),tip(r.last().unwrap()));},_=>return Err(err("unknown command"))}Ok(())}
#[cfg(test)]mod tests{use super::*;#[test]fn inherited(){let r=genesis();assert_eq!(r.len(),2);assert_eq!(r[1].split('|').nth(4),Some(tip(&r[0])))}#[test]fn bounds(){assert_eq!(CAP,1024);assert!(hex(PIN));assert!(!hex("bad"));}}

#[cfg(test)]mod exhaustive_staging{use super::*;
#[test]fn canonical_prefix_and_mutation_inventory(){
 let r=genesis();let s=row(3,"DB52-ADMISSION",&h(b"fixture"),tip(&r[1]));
 let p2=format!("DB55-HIGHWATER|2|{}|{}",tip(&r[1]),"0".repeat(64));
 let p3=format!("DB55-HIGHWATER|3|{}|{}",tip(&s),h(p2.as_bytes()));
 let pin=format!("{p3}|{}",h(p3.as_bytes()));
 let mut prefixes=0u64;let mut mutations=0u64;
 for raw in [s.as_bytes(),s.as_bytes(),pin.as_bytes()]{
 for l in 0..=raw.len(){assert!(prefix_gate(raw,&raw[..l],false));assert_eq!(prefix_gate(raw,&raw[..l],true),l==raw.len());if l<raw.len(){prefixes+=1}
 let mut b=raw[..l].to_vec();for i in 0..l{for bit in 0..8{b[i]^=1<<bit;assert!(!prefix_gate(raw,&b,false));assert!(!prefix_gate(raw,&b,true));b[i]^=1<<bit;mutations+=1}}}
 }println!("PASS prefixes {prefixes}, bit mutations {mutations}");
}
}

fn paired_gate(a:&[u8],b:&[u8],x:&[u8],y:&[u8],ap:bool,bp:bool)->bool{
 if bp&&!ap{return false}
 if !ap&&!y.is_empty(){return false}
 prefix_gate(a,x,ap)&&prefix_gate(b,y,bp)
}
#[cfg(test)]mod paired_staging{use super::*;
#[test]fn cartesian_prefixes(){
 let g=genesis();let a=row(3,"DB52-ADMISSION",&h(b"fixture"),tip(&g[1]));
 let p2=format!("DB55-HIGHWATER|2|{}|{}",tip(&g[1]),"0".repeat(64));
 let p3=format!("DB55-HIGHWATER|3|{}|{}",tip(&a),h(p2.as_bytes()));
 let pin=format!("{p3}|{}",h(p3.as_bytes()));
 let mut cases=0u64;let mut accepted=0u64;
 for (x,y) in [(a.as_bytes(),a.as_bytes()),(a.as_bytes(),pin.as_bytes()),(a.as_bytes(),pin.as_bytes())]{
 for i in 0..=x.len(){for j in 0..=y.len(){for ap in [false,true]{for bp in [false,true]{
 let want=match(ap,bp){(false,false)=>j==0,(true,false)=>i==x.len(),(true,true)=>i==x.len()&&j==y.len(),(false,true)=>false};
 let got=paired_gate(x,y,&x[..i],&y[..j],ap,bp);assert_eq!(got,want);cases+=1;if got{accepted+=1}
 }}}}
 }
 assert_eq!(cases,587600);assert_eq!(accepted,1331);
 println!("PASS paired prefixes {cases}, accepted {accepted}, denied {}",cases-accepted);
}
#[test]fn foreign_successor(){
 let g=genesis();let a=row(3,"DB52-ADMISSION",&h(b"fixture"),tip(&g[1]));let b=row(3,"DB52-ADMISSION",&h(b"foreign"),tip(&g[1]));
 assert!(!paired_gate(a.as_bytes(),a.as_bytes(),a.as_bytes(),b.as_bytes(),true,true));
 assert!(!paired_gate(a.as_bytes(),a.as_bytes(),b.as_bytes(),a.as_bytes(),true,true));
}
}

#[cfg(test)]mod paired_bits{use super::*;
#[test]fn exhaustive_paired_bit_mutations(){
 let g=genesis();let a=row(3,"DB52-ADMISSION",&h(b"fixture"),tip(&g[1]));
 let p2=format!("DB55-HIGHWATER|2|{}|{}",tip(&g[1]),"0".repeat(64));
 let p3=format!("DB55-HIGHWATER|3|{}|{}",tip(&a),h(p2.as_bytes()));
 let pin=format!("{p3}|{}",h(p3.as_bytes()));
 let mut total=0u64;
 for (x,y) in [(a.as_bytes(),a.as_bytes()),(a.as_bytes(),pin.as_bytes()),(a.as_bytes(),pin.as_bytes())]{
 let mut count=0u64;
 for i in 0..=x.len(){for j in 0..=y.len(){
 let mut l=x[..i].to_vec();let mut r=y[..j].to_vec();
 for k in 0..i{for bit in 0..8{l[k]^=1<<bit;for ap in [false,true]{for bp in [false,true]{assert!(!paired_gate(x,y,&l,&r,ap,bp));count+=1}}l[k]^=1<<bit;}}
 for k in 0..j{for bit in 0..8{r[k]^=1<<bit;for ap in [false,true]{for bp in [false,true]{assert!(!paired_gate(x,y,&l,&r,ap,bp));count+=1}}r[k]^=1<<bit;}}
 }}
 assert_eq!(count,16*(x.len() as u64+1)*(y.len() as u64+1)*(x.len()+y.len()) as u64);
 println!("PASS paired bit assertions {count}");total+=count;
 }
 assert_eq!(total,1036215424);
 println!("PASS total paired bit assertions {total}");
}
}

#[cfg(test)]mod historical_substitution{use super::*;
#[test]fn nine_historical_successors(){
 let mut g=genesis();
 let p2=format!("DB55-HIGHWATER|2|{}|{}",tip(&g[1]),"0".repeat(64));
 let mut prev_pin=h(p2.as_bytes());
 let mut inventory=Vec::new();
 for i in 3..=11{
 let a=row(i,"DB52-ADMISSION",&h(format!("DB61-evidence-{i}").as_bytes()),tip(g.last().unwrap()));
 let p=format!("DB55-HIGHWATER|{i}|{}|{prev_pin}",tip(&a));
 prev_pin=h(p.as_bytes());let pin=format!("{p}|{prev_pin}");
 inventory.push([a.clone(),a.clone(),pin]);g.push(a);
 }
 let mut cases=0u64;let mut denied=0u64;let mut matching=0u64;let mut full=0u64;
 for i in 0..9{for j in 0..9{if i==j{continue}
 for (a,b) in [(0,1),(1,2),(0,2)]{
 let x=inventory[i][a].as_bytes();let y=inventory[i][b].as_bytes();
 let u=inventory[j][a].as_bytes();let v=inventory[j][b].as_bytes();
 for (l,r) in [(u,y),(x,v),(u,v)]{
 assert!(!paired_gate(x,y,l,r,true,true));full+=1;
 for k in 0..=l.len().min(x.len()){for m in 0..=r.len().min(y.len()){
 for ap in [false,true]{for bp in [false,true]{
 let left=&l[..k];let right=&r[..m];
 let want=(!bp||ap)&&(ap||right.is_empty())&&(!ap||k==x.len())&&(!bp||m==y.len())&&left==&x[..k]&&right==&y[..m];
 let got=paired_gate(x,y,left,right,ap,bp);assert_eq!(got,want);cases+=1;
 if got{matching+=1}else{denied+=1}
 }}}}
 }
 }
 }}
 assert_eq!(full,648);assert_eq!(cases,denied+matching);
 println!("PASS historical substitution cases {cases}, rejected {denied}, indistinguishable canonical prefixes {matching}, full replacements {full}");
}
}

#[cfg(test)]mod extended_register;

mod receipt63;

mod receipt64;
fn consume64(dir:&Path,j:&Path,raw:&str,stop:&str)->io::Result<String>{
 let _g=locked(dir)?;separate(dir,j)?;let _w=locked(j)?;
 let r=reconcile(dir,j)?;let i=r.len()+1;let prev=tip(r.last().unwrap());
 if i>CAP||!receipt69::verify(raw,i as u64,prev){return Err(err("canonical receipt denied"))}
 let evidence=h(raw.as_bytes());if r.iter().any(|s|s.split('|').nth(3)==Some(&evidence)){return Err(err("duplicate receipt"))}
 let dst=j.join(format!("receipt-{i}.txt"));let tmp=j.join(format!("receipt-{i}.pending"));
 if dst.exists(){if fs::read(&dst)?!=raw.as_bytes(){return Err(err("conflicting retained receipt"))}}
 else{publish_at(j,&tmp,&dst,raw,"receipt",stop)?;}
 if stop=="receipt-retained"{std::process::exit(91)}
 guarded_locked(dir,j,prev,&evidence,r.len(),prev,stop)
}

mod receipt65;
fn receipt_valid(raw:&str,i:usize,prev:&str)->bool{
 receipt64::verify(raw,i as u64,prev)||receipt65::verify(raw,i as u64,prev)||receipt66::verify(raw,i as u64,prev)||receipt67::verify(raw,i as u64,prev)||receipt68::verify(raw,i as u64,prev)||receipt69::verify(raw,i as u64,prev)
}
fn validate_receipts(j:&Path,r:&[String],last:usize)->io::Result<()>{
 if last<2||r.len()<last||r.len()>last+1{return Err(err("invalid retained boundary"))}
 for i in 3..=r.len(){
 let raw=fs::read_to_string(j.join(format!("receipt-{i}.txt")))?;
 let prev=tip(&r[i-2]);let digest=h(raw.as_bytes());
 if !receipt_valid(&raw,i,prev)||r[i-1]!=row(i,"DB52-ADMISSION",&digest,prev){return Err(err("retained receipt mismatch"))}
 }
 let next=last+1;
 if next<=CAP{
 let receipt=j.join(format!("receipt-{next}.txt"));let prep=j.join(format!("prepare-{next}.txt"));
 if prep.exists()&&!receipt.exists(){return Err(err("orphaned preparation"))}
 if receipt.exists(){let raw=fs::read_to_string(&receipt)?;let prev=tip(&r[last-1]);
 if !receipt_valid(&raw,next,prev){return Err(err("invalid pending receipt"))}
 if prep.exists()&&fs::read_to_string(prep)?!=row(next,"DB52-ADMISSION",&h(raw.as_bytes()),prev){return Err(err("prepared receipt mismatch"))}
 }}
 for e in fs::read_dir(j)?{let n=e?.file_name().to_string_lossy().into_owned();
 if n.starts_with("receipt-"){
 let i=n.strip_prefix("receipt-").and_then(|x|x.strip_suffix(".txt")).and_then(|x|x.parse::<usize>().ok()).ok_or_else(||err("unexpected receipt staging"))?;
 if i<3||i>CAP||i>next||n!=format!("receipt-{i}.txt"){return Err(err("foreign retained receipt"))}
 }}
 Ok(())
}

mod receipt66;
fn clean_receipt_staging(j:&Path,r:&[String],last:usize)->io::Result<()>{
 if last<2||r.len()<last||r.len()>last+1{return Err(err("invalid retained boundary"))}
 let mut cleanup=Vec::new();
 for e in fs::read_dir(j)?{
 let e=e?;let n=e.file_name().to_string_lossy().into_owned();
 if !n.starts_with("receipt-")||!n.ends_with(".pending"){continue}
 let i=n.strip_prefix("receipt-").and_then(|x|x.strip_suffix(".pending")).and_then(|x|x.parse::<usize>().ok()).ok_or_else(||err("invalid receipt staging"))?;
 if i!=last+1||i>CAP||n!=format!("receipt-{i}.pending"){return Err(err("unexpected receipt staging"))}
 let raw=fs::read(e.path())?;let dst=j.join(format!("receipt-{i}.txt"));
 if dst.exists(){if raw!=fs::read(dst)?{return Err(err("conflicting published receipt staging"))}}
 else{
 if r.len()!=last||j.join(format!("prepare-{i}.txt")).exists(){return Err(err("orphan receipt staging"))}
 if !raw.is_empty(){let text=std::str::from_utf8(&raw).map_err(|_|err("invalid staged receipt"))?;
 if !receipt69::verify(text,i as u64,tip(&r[last-1])){return Err(err("noncanonical staged receipt"))}}
 }
 cleanup.push(e.path());
 }
 for p in cleanup{fs::remove_file(p)?}fs::File::open(j)?.sync_all()?;Ok(())
}

mod receipt67;

mod receipt68;
fn inventory68(dir:&Path,j:&Path)->io::Result<String>{
 let r=read(dir)?;let last=journal(j,&r)?;
 if r.len()!=CAP||last!=CAP{return Err(err("full inventory required"))}
 validate_receipts(j,&r,last)?;
 let mut digest=Sha256::new();digest.update(b"DB69-INVENTORY|4091\n");
 for (kind,start,base) in [("record",1,dir),("pin",2,j),("prepare",3,j),("receipt",3,j)]{
 for i in start..=CAP{
 let raw=fs::read(base.join(format!("{kind}-{i}.txt")))?;
 if kind=="prepare"&&raw!=r[i-1].as_bytes(){return Err(err("preparation mismatch"))}
 digest.update(format!("{kind}|{i}|{}|{}\n",raw.len(),h(&raw)).as_bytes());
 }}
 for base in [dir,j]{for e in fs::read_dir(base)?{let n=e?.file_name().to_string_lossy().into_owned();if n=="writer.lock"{continue}
 let valid=if base==dir{["record"].as_slice()}else{["pin","prepare","receipt"].as_slice()};
 if !valid.iter().any(|k|{let start=if *k=="record"{1}else if *k=="pin"{2}else{3};n.strip_prefix(&format!("{k}-")).and_then(|x|x.strip_suffix(".txt")).and_then(|x|x.parse::<usize>().ok()).map(|i|i>=start&&i<=CAP&&n==format!("{k}-{i}.txt")).unwrap_or(false)}){return Err(err("foreign inventory entry"))}
 }}
 Ok(format!("{:x}",digest.finalize()))
}

mod receipt69;
