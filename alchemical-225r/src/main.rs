// ALCHEMICAL-225R: bounded positional Merkle index. .dlw
use sha2::{Digest,Sha256};
use serde_json::{Value,json};
use std::{fs,io::{Read,Write},path::Path};
type Hash=[u8;32];
type R<T>=Result<T,Box<dyn std::error::Error>>;
const N:usize=3711;
const CAP:usize=4096;
const DEPTH:usize=12;
const LEDGER:&str="12b71cac2ffe3bd3b03605e7fe22b6a9d66b9ce5462e36ac9afaceed60741b5f";
fn hash(b:&[u8])->Hash{Sha256::digest(b).into()}
fn digest(tag:&[u8],parts:&[&[u8]])->Hash{let mut h=Sha256::new();h.update(tag);for p in parts{h.update(p);}h.finalize().into()}
fn leaf(i:usize,row:&Value)->Hash{digest(b"ALCHEMICAL-225R:leaf:v1\0",&[&(i as u64).to_be_bytes(),row.to_string().as_bytes()])}
fn empty(i:usize)->Hash{digest(b"ALCHEMICAL-225R:empty:v1\0",&[&(i as u64).to_be_bytes()])}
fn parent(a:&Hash,b:&Hash)->Hash{digest(b"ALCHEMICAL-225R:node:v1\0",&[a,b])}
fn root_pin(top:&Hash)->Hash{digest(b"ALCHEMICAL-225R:root:v1\0",&[&(N as u64).to_be_bytes(),top])}
fn proof(tree:&[Hash],i:usize)->Vec<Hash>{let mut p=CAP+i;let mut out=Vec::with_capacity(DEPTH);while p>1{out.push(tree[p^1]);p/=2;}out}
fn verify(root:&Hash,i:usize,row:&Value,p:&[Hash])->bool{
 if i>=N||p.len()!=DEPTH{return false}
 let mut x=leaf(i,row);let mut pos=i;
 for sibling in p{x=if pos&1==0{parent(&x,sibling)}else{parent(sibling,&x)};pos>>=1;}
 root_pin(&x)==*root
}
fn need(x:bool,s:&str)->R<()>{if x{Ok(())}else{Err(s.to_owned().into())}}
fn run()->R<()>{
 let a:Vec<_>=std::env::args().collect();need(a.len()==3,"USAGE ledger.json index.json")?;
 let mut bytes=Vec::new();fs::File::open(&a[1])?.take((8<<20)+1).read_to_end(&mut bytes)?;
 need(bytes.len()<=8<<20&&hex::encode(hash(&bytes))==LEDGER,"LEDGER_PIN")?;
 let v:Value=serde_json::from_slice(&bytes)?;let rows=v["rows"].as_array().ok_or("ROWS")?;need(rows.len()==N&&v["authority"]=="HOLD","LEDGER_SHAPE")?;
 let mut tree=vec![[0u8;32];2*CAP];
 for i in 0..CAP{tree[CAP+i]=if i<N{leaf(i,&rows[i])}else{empty(i)};}
 for i in (1..CAP).rev(){tree[i]=parent(&tree[2*i],&tree[2*i+1]);}
 let root=root_pin(&tree[1]);let mut records=Vec::with_capacity(N);let mut rejected=0;
 for i in 0..N{
 let p=proof(&tree,i);need(verify(&root,i,&rows[i],&p),"VALID_PROOF")?;
 let mut altered=rows[i].clone();altered["original"]["rust"]["diagnostic"]=json!("HOLD: substituted proof diagnostic");
 need(!verify(&root,i,&altered,&p),"ROW_SUBSTITUTION")?;rejected+=1;
 let mut bad=p.clone();bad[i%DEPTH][0]^=1;need(!verify(&root,i,&rows[i],&bad),"SIBLING_SUBSTITUTION")?;rejected+=1;
 need(!verify(&root,(i+1)%N,&rows[i],&p),"POSITION_SUBSTITUTION")?;rejected+=1;
 records.push(json!({"ordinal":i,"leaf":hex::encode(tree[CAP+i]),"siblings":p.iter().map(hex::encode).collect::<Vec<_>>()}));
 }
 need(rejected==11133,"COUNT")?;
 need(!verify(&root,N,&rows[0],&proof(&tree,0)),"OUT_OF_RANGE")?;
 need(!verify(&root,0,&rows[0],&[]),"SHORT_PROOF")?;
 let mut long=proof(&tree,0);long.push([0;32]);need(!verify(&root,0,&rows[0],&long),"LONG_PROOF")?;
 need(fs::read(Path::new(&a[1]))?==bytes,"SOURCE_CHANGED")?;
 let out=json!({"schema":"ALCHEMICAL-225R:v1","ledger_sha256":LEDGER,"root":hex::encode(root),"rows":N,"leaf_capacity":CAP,"depth":DEPTH,"valid_proofs":N,"mutation_rejections":rejected,"boundary_rejections":3,"proofs":records,"authority":"HOLD"});
 let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&a[2])?;f.write_all(out.to_string().as_bytes())?;f.write_all(b"\n")?;f.sync_all()?;
 println!("PASS: root {}; 3711 valid proofs; 11133 mutation rejections; 3 boundary rejections; HOLD",hex::encode(root));Ok(())
}
fn main(){if let Err(e)=run(){eprintln!("HOLD: {e}");std::process::exit(1)}}
