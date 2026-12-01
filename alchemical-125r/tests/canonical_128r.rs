#[path="../src/canonical_128r.rs"] mod wire;
pub use alchemical_125r::{extension,Anchor,Match,LIMIT};
use serde_json::json;
#[test]
fn canonical_admission(){
 let h="0".repeat(64);
 let row=format!("{{\"seq\":1,\"prev\":\"{h}\",\"kind\":\"ISSUE\",\"challenge\":\"{h}\",\"trust\":\"{h}\",\"binding\":\"{h}\",\"digest\":\"{h}\"}}\n");
 assert_eq!(wire::canonical(row.as_bytes()),Ok(()));
 assert_eq!(wire::canonical(b""),Ok(()));
 for bad in [row.replace("\"seq\":1","\"seq\":9,\"seq\":1"),row.replace("\"seq\":1","\"seq\":1.0"),row.replace("\"seq\":1","\"seq\":1e0"),row.replace("\"seq\":1","\"seq\":01"),row.replace("\"seq\"","\"s\\u0065q\""),row.replace('\n',"\r\n"),format!("\u{feff}{row}"),row.trim_end().to_string(),format!(" {row}"),row.replace('{',"{\"extra\":0,"),row.replace("\"seq\":1","\"seq\":0"),row.replace("\"seq\":1","\"seq\":9007199254740992"),json!({"seq":1}).to_string()+"\n"]{
 assert_eq!(wire::canonical(bad.as_bytes()),Err("NONCANONICAL_BYTES"),"{bad}");
 }
 assert_eq!(wire::canonical(&[255,10]),Err("NONCANONICAL_BYTES"));
 assert_eq!(wire::canonical(&vec![0;LIMIT+1]),Err("SNAPSHOT_INVALID"));
}
