use std::io::Read;
fn main(){
 let mut b=Vec::new();std::io::stdin().take(8193).read_to_end(&mut b).unwrap();
 assert!(b.len()<=8192);
 let r:alchemical_169r::Receipt=serde_json::from_slice(&b).unwrap();
 println!("{}",alchemical_169r::seal(&r));
}
