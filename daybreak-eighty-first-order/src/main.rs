use sha2::{Digest,Sha256};
use fs2::FileExt;
use std::{fs,io,path::Path,io::Write};
const ARCHIVE:&str="cdd7b4da1c96f0dfb5463724b43862e64d41ff15d979895d241e63ad5d1a7fe7";
fn h(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn err(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s)}
fn receipt()->String{format!("DB86-CONSUMED|48147848310|16210021173|{ARCHIVE}")}
fn row()->String{format!("DB86-SUCCESSOR|78|{}",h(receipt().as_bytes()))}
fn pin()->String{format!("DB86-HIGHWATER|78|{}",h(row().as_bytes()))}
fn complete()->String{format!("DB86-COMPLETE|{}|{}|{}",h(receipt().as_bytes()),h(row().as_bytes()),h(pin().as_bytes()))}
fn cut(stop:&str,stage:&str){if stop==stage{std::process::exit(91)}}
fn publish(d:&Path,n:&str,b:&[u8],stop:&str)->io::Result<()>{
 let tmp=d.join(format!("{n}.pending"));let dst=d.join(n);
 let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
 cut(stop,&format!("{n}-opened"));f.write_all(b)?;cut(stop,&format!("{n}-written"));f.sync_all()?;drop(f);cut(stop,&format!("{n}-synced"));fs::hard_link(&tmp,&dst)?;cut(stop,&format!("{n}-linked"));fs::remove_file(tmp)?;cut(stop,&format!("{n}-unlinked"));fs::File::open(d)?.sync_all()?;cut(stop,&format!("{n}-directory-synced"));Ok(())
}
fn check(d:&Path,n:&str,b:&[u8])->io::Result<bool>{
 if !d.exists(){return Ok(false)}
 let p=d.join(n);
 match fs::symlink_metadata(&p){Ok(m)=>{if !m.file_type().is_file()||fs::read(p)?!=b{return Err(err("conflicting retained record"))}Ok(true)},Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(false),Err(e)=>Err(e)}
}
fn inventory(d:&Path,allowed:&[&str])->io::Result<()>{
 if !d.exists(){return Ok(())}
 for e in fs::read_dir(d)?{let e=e?;if !e.file_type()?.is_file()||!allowed.iter().any(|n|e.file_name()==std::ffi::OsStr::new(n)){return Err(err("foreign or interrupted staging inventory"))}}Ok(())
}
fn state(d:&Path,j:&Path,c:&Path)->io::Result<(bool,bool,bool,bool)>{
 inventory(c,&["writer.lock","consumed.txt","complete.txt"])?;
 inventory(d,&["successor.txt"])?;inventory(j,&["highwater.txt"])?;
 let a=check(c,"consumed.txt",receipt().as_bytes())?;
 let b=check(d,"successor.txt",row().as_bytes())?;
 let p=check(j,"highwater.txt",pin().as_bytes())?;
 let z=check(c,"complete.txt",complete().as_bytes())?;
 if (b&&!a)||(p&&!b)||(z&&!(a&&b&&p)){return Err(err("missing published ancestry"))}
 Ok((a,b,p,z))
}
fn lock(c:&Path)->io::Result<fs::File>{
 let f=fs::OpenOptions::new().read(true).write(true).create(true).open(c.join("writer.lock"))?;
 f.try_lock_exclusive()?;Ok(f)
}
fn recover_staging(d:&Path,j:&Path,c:&Path)->io::Result<()>{
 let records=[(c,"consumed.txt",receipt()),(d,"successor.txt",row()),(j,"highwater.txt",pin()),(c,"complete.txt",complete())];
 let mut flags=[false;4];let mut pending=[false;4];let mut observed:[Vec<u8>;4]=std::array::from_fn(|_|Vec::new());
 inventory(c,&["writer.lock","consumed.txt","complete.txt","consumed.txt.pending","complete.txt.pending"])?;
 inventory(d,&["successor.txt","successor.txt.pending"])?;
 inventory(j,&["highwater.txt","highwater.txt.pending"])?;
 for (i,(base,name,raw)) in records.iter().enumerate(){
  flags[i]=check(base,name,raw.as_bytes())?;
  let path=base.join(format!("{name}.pending"));
  if path.exists(){
   let bytes=fs::read(&path)?;
   if !prefix_gate(raw.as_bytes(),&bytes,flags[i]){return Err(err("conflicting staging"))}
   pending[i]=true;observed[i]=bytes;
  }
  if flags[i]&&!pending[i]{observed[i]=raw.as_bytes().to_vec();}
  if i>0&&(flags[i]||pending[i])&&!flags[i-1]{return Err(err("missing staged predecessor"))}
 }
 for i in 0..4{for j in i+1..4{
 if !paired_gate(records[i].2.as_bytes(),records[j].2.as_bytes(),&observed[i],&observed[j],flags[i],flags[j]){return Err(err("paired ancestry mismatch"))}
 }}
 for i in 0..4{for j in i+1..4{for k in j+1..4{
 if !triad_gate([records[i].2.as_bytes(),records[j].2.as_bytes(),records[k].2.as_bytes()],[&observed[i],&observed[j],&observed[k]],[flags[i],flags[j],flags[k]]){return Err(err("triadic ancestry mismatch"))}
 }}}
 if pending.iter().filter(|&&x|x).count()>1{return Err(err("multiple interrupted publications"))}
 if flags[3]&&!(flags[0]&&flags[1]&&flags[2]){return Err(err("completed history missing"))}
 // An unpublished consumption fragment is not authorization; require explicit initialization again.
 for (i,(base,name,_)) in records.iter().enumerate(){
  if pending[i]{fs::remove_file(base.join(format!("{name}.pending")))?;fs::File::open(base)?.sync_all()?;}
 }
 Ok(())
}
fn finish(d:&Path,j:&Path,c:&Path,stop:&str)->io::Result<()>{
 let (a,b,p,z)=state(d,j,c)?;
 if !a{return Err(err("original consumption required"))}
 if z{return Ok(())}
 if !d.exists(){fs::create_dir(d)?;fs::File::open(d.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or(Path::new(".")))?.sync_all()?}
 cut(stop,"registry-created");
 if !b{publish(d,"successor.txt",row().as_bytes(),stop)?}
 cut(stop,"registry-published");
 if !j.exists(){fs::create_dir(j)?;fs::File::open(j.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or(Path::new(".")))?.sync_all()?}
 cut(stop,"witness-created");
 if !p{publish(j,"highwater.txt",pin().as_bytes(),stop)?}
 cut(stop,"witness-published");
 publish(c,"complete.txt",complete().as_bytes(),stop)?;
 cut(stop,"completion-published");Ok(())
}
fn main()->io::Result<()>{
 if std::env::args().nth(1).as_deref()==Some("partition"){return partition_cli();}
 let a:Vec<_>=std::env::args().collect();if a.len()<6||a.len()>7{return Err(err("initialize|verify|reconcile REGISTRY WITNESS CONSUMPTION ARCHIVE [stop]"))}
 let d=Path::new(&a[2]);let j=Path::new(&a[3]);let c=Path::new(&a[4]);let archive=Path::new(&a[5]);let stop=a.get(6).map(String::as_str).unwrap_or("");
 if h(&fs::read(archive)?)!=ARCHIVE{return Err(err("archive digest mismatch"))}
 let resolve=|p:&Path|->io::Result<std::path::PathBuf>{if p.exists(){return fs::canonicalize(p)}let base=p.parent().filter(|x|!x.as_os_str().is_empty()).unwrap_or(Path::new("."));Ok(fs::canonicalize(base)?.join(p.file_name().ok_or_else(||err("invalid path"))?))};
 let paths=[resolve(d)?,resolve(j)?,resolve(c)?];
 for i in 0..3{for k in i+1..3{if paths[i].starts_with(&paths[k])||paths[k].starts_with(&paths[i]){return Err(err("overlapping domains"))}}}
 let ac=fs::canonicalize(archive)?;if paths.iter().any(|p|ac.starts_with(p)){return Err(err("archive inside retention domain"))}
 if !c.is_dir(){return Err(err("retained consumption authority absent"))}
 let _c=lock(c)?;
 match a[1].as_str(){
 "initialize"=>{if state(d,j,c)?!=(false,false,false,false)||d.exists()||j.exists(){return Err(err("enrollment already consumed or local history exists"))}publish(c,"consumed.txt",receipt().as_bytes(),stop)?;cut(stop,"consumed");finish(d,j,c,stop)?;},
 "reconcile"=>{recover_staging(d,j,c)?;finish(d,j,c,stop)?;},
 "verify"=>{},
 _=>return Err(err("unknown command"))
 }
 if state(d,j,c)?!=(true,true,true,true){return Err(err("incomplete original enrollment"))}
 println!("PASS DB86 {}",h(complete().as_bytes()));Ok(())
}

fn prefix_gate(raw:&[u8],observed:&[u8],published:bool)->bool{
 if published{raw==observed}else{raw.starts_with(observed)}
}
#[cfg(test)]mod qualification{use super::*;
 #[test]fn exhaustive_prefixes(){
 let records=[receipt(),row(),pin(),complete()];
 let mut controls=0u64;let mut mutations=0u64;
 assert_eq!(records.iter().map(|r|r.len()).collect::<Vec<_>>(),vec![102,82,82,208]);
 for record in records{
  let raw=record.as_bytes();
  for k in 0..=raw.len(){
   let mut b=raw[..k].to_vec();
   assert!(prefix_gate(raw,&b,false));
   assert_eq!(prefix_gate(raw,&b,true),k==raw.len());controls+=1;
   for i in 0..k{for bit in 0..8{
    b[i]^=1<<bit;
    assert!(!prefix_gate(raw,std::hint::black_box(&b),false));
    assert!(!prefix_gate(raw,std::hint::black_box(&b),true));
    b[i]^=1<<bit;mutations+=1;
   }}
  }
 }
 assert_eq!(controls,478);assert_eq!(mutations,270360);
 println!("PASS {controls} canonical prefixes; {mutations} mutations; {} two-state mutation assertions",2*mutations);
 }
}

fn paired_gate(a:&[u8],b:&[u8],x:&[u8],y:&[u8],ap:bool,bp:bool)->bool{
 if !ap&&(bp||!y.is_empty()){return false}
 prefix_gate(a,x,ap)&&prefix_gate(b,y,bp)
}
#[cfg(test)]mod paired_tests{use super::*;
 #[test]fn exhaustive_pairs(){
 let records=[receipt(),row(),pin(),complete()];
 let mut total=0u64;let mut accepts=0u64;
 for a in 0..4{for b in a+1..4{
 let x=records[a].as_bytes();let y=records[b].as_bytes();
 for i in 0..=x.len(){for j in 0..=y.len(){
 for ap in [false,true]{for bp in [false,true]{
 let actual=paired_gate(x,y,std::hint::black_box(&x[..i]),std::hint::black_box(&y[..j]),ap,bp);
 let want=match(ap,bp){(false,false)=>j==0,(false,true)=>false,(true,false)=>i==x.len(),(true,true)=>i==x.len()&&j==y.len()};
 assert_eq!(actual,want);total+=1;if actual{accepts+=1}
 }}}}
 }}
 assert_eq!(total,320832);assert_eq!(accepts,1440);
 println!("PASS {total} paired states, {accepts} accepts, {} denials",total-accepts);
 }
}

#[cfg(test)]mod paired_mutations{use super::*;
 #[test]fn all_four_states(){
 let records=[receipt(),row(),pin(),complete()];
 let mut count=0u64;let mut pairs=0u64;
 for a in 0..4{for b in a+1..4{
 let x=records[a].as_bytes();let y=records[b].as_bytes();
 for i in 0..=x.len(){for j in 0..=y.len(){
 pairs+=1;
 let mut u=x[..i].to_vec();let mut v=y[..j].to_vec();
 for ap in [false,true]{for bp in [false,true]{
 for k in 0..i{for bit in 0..8{
 u[k]^=1<<bit;
 assert!(!std::hint::black_box(paired_gate(x,y,std::hint::black_box(&u),&v,ap,bp)));
 u[k]^=1<<bit;count+=1;
 }}
 for k in 0..j{for bit in 0..8{
 v[k]^=1<<bit;
 assert!(!std::hint::black_box(paired_gate(x,y,&u,std::hint::black_box(&v),ap,bp)));
 v[k]^=1<<bit;count+=1;
 }}
 }}
 }}
 }}
 assert_eq!(pairs,80208);assert_eq!(count,336167328);
 println!("PASS {pairs} prefix pairs; {count} four-state single-bit rejection assertions");
 }
}

fn triad_gate(raw:[&[u8];3],seen:[&[u8];3],flags:[bool;3])->bool{
 for i in 0..3{for j in i+1..3{
  if !paired_gate(raw[i],raw[j],seen[i],seen[j],flags[i],flags[j]){return false}
 }}
 true
}
#[cfg(test)]mod triadic_tests{use super::*;
 #[test]fn exhaustive_triads(){
 let records=[receipt(),row(),pin(),complete()];
 let mut total=0u64;let mut accepts=0u64;
 for a in 0..4{for b in a+1..4{for c in b+1..4{
 let raw=[records[a].as_bytes(),records[b].as_bytes(),records[c].as_bytes()];
 for i in 0..=raw[0].len(){for j in 0..=raw[1].len(){for k in 0..=raw[2].len(){
 for mask in 0..8{
 let flags=[mask&1!=0,mask&2!=0,mask&4!=0];
 let seen=[&raw[0][..i],&raw[1][..j],&raw[2][..k]];
 let actual=triad_gate(raw,std::hint::black_box(seen),std::hint::black_box(flags));
 let want=match mask{0=>j==0&&k==0,1=>i==raw[0].len()&&k==0,3=>i==raw[0].len()&&j==raw[1].len(),7=>i==raw[0].len()&&j==raw[1].len()&&k==raw[2].len(),_=>false};
 assert_eq!(actual,want);total+=1;if actual{accepts+=1}
 }
 }}}
 }}}
 assert_eq!(total,45782800);assert_eq!(accepts,1438);
 println!("PASS {total} triadic states, {accepts} accepts, {} denials",total-accepts);
 }
}

const TRIADS:[[usize;3];4]=[[0,1,2],[0,1,3],[0,2,3],[1,2,3]];
const LIMIT:u64=100_000_000;
const TOTALS:[u64;4]=[6039834304,22412879104,22412879104,17139391104];
fn partition_cli()->io::Result<()>{
 let a:Vec<_>=std::env::args().collect();
 if a.len()!=6{return Err(err("partition TRIAD START END ARCHIVE"))}
 let parse=|s:&str|s.parse::<u64>().map_err(|_|err("invalid integer"));
 let t=parse(&a[2])?;let start=parse(&a[3])?;let end=parse(&a[4])?;
 if t>=4||start>=end||end>TOTALS[t as usize]||end-start>LIMIT{return Err(err("invalid bounded interval"))}
 if h(&fs::read(&a[5])?)!=ARCHIVE{return Err(err("archive digest mismatch"))}
 let records=[receipt(),row(),pin(),complete()];
 let raw=TRIADS[t as usize].map(|i|records[i].as_bytes());
 let mut ordinal=0u64;let mut count=0u64;
 'scan: for i in 0..=raw[0].len(){for j in 0..=raw[1].len(){for k in 0..=raw[2].len(){
 let lens=[i,j,k];let block=64*(i+j+k) as u64;
 if ordinal+block<=start{ordinal+=block;continue}
 if ordinal>=end{break 'scan}
 let mut seen=[raw[0][..i].to_vec(),raw[1][..j].to_vec(),raw[2][..k].to_vec()];
 for side in 0..3{for byte in 0..lens[side]{for bit in 0..8{
 seen[side][byte]^=1<<bit;
 for mask in 0..8{
 if ordinal>=start&&ordinal<end{
 let flags=[mask&1!=0,mask&2!=0,mask&4!=0];
 let v=[seen[0].as_slice(),seen[1].as_slice(),seen[2].as_slice()];
 if std::hint::black_box(triad_gate(raw,std::hint::black_box(v),std::hint::black_box(flags))){return Err(err("mutation accepted"))}
 count+=1;
 }
 ordinal+=1;
 }
 seen[side][byte]^=1<<bit;
 }}}
 }}}
 if count!=end-start{return Err(err("incomplete interval"))}
 let line=format!("DB86-PARTITION|{ARCHIVE}|{t}|{start}|{end}|{count}|PASS");
 println!("{line}|{}",h(line.as_bytes()));Ok(())
}
