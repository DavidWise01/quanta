use daybreak_xcviii_succession::{hash,Row,persistent,recovery::{recover,State}};
use fs2::FileExt;
use std::fs::{self,OpenOptions};

#[test]
fn bounded_paired_evidence(){
 for first_bit in 0..47 {
 let base=std::env::temp_dir().join(format!("db98r55-{first_bit}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
 fs::create_dir(&base).unwrap();
 let g=hash(b"genesis");let a=Row::new(g,b"original",b"complete");let b=Row::new(a.commitment,b"pending",b"finished");
 let original=a.encode().to_vec();let mut successor=original.clone();successor.extend_from_slice(&b.encode());
 let pairs:&[(&[u8],&[u8])]=&[(b"original",b"complete")];
 let start=0usize; let end=3583usize-first_bit;
 let mut receipt=Vec::new();
 let mut denied=0;let mut accepted=0;let mut competing=0;
 for order in ["ABC","ACB","BAC","BCA","CAB","CBA"]{
  for ordinal in start..=end{
   let authentic=ordinal==end;
   let (first,second)=if authentic{(3584,3584)}else{(first_bit,ordinal+first_bit+1)};
   let bit=ordinal;
   let root=base.join(format!("{order}-{bit}"));fs::create_dir(&root).unwrap();
   let p=root.join("registry.bin");let q=root.join("registry.pending");
   let mut old=original.clone();let mut pending=successor.clone();let mut pred=a.commitment;let mut succ=b.commitment;
   for bit in [first,second] { match bit {
    0..=1023=>old[bit/8]^=1u8<<(bit%8),
    1024..=3071=>{let k=bit-1024;pending[k/8]^=1u8<<(k%8);},
    3072..=3327=>{let k=bit-3072;pred[k/8]^=1u8<<(k%8);},
    3328..=3583=>{let k=bit-3328;succ[k/8]^=1u8<<(k%8);},
    3584=>(),_=>unreachable!()
   }}
   fs::write(&p,&old).unwrap();fs::write(&q,&pending).unwrap();
   for role in order.chars(){
    match role{
     'A'=>{let lock=OpenOptions::new().create(true).read(true).write(true).open(root.join("registry.lock")).unwrap();lock.lock_exclusive().unwrap();
      if q.exists(){assert_eq!(fs::read(&p).unwrap(),old);assert_eq!(fs::read(&q).unwrap(),pending);assert_eq!(old==original && pending==successor && pred==a.commitment && succ==b.commitment,authentic);}
      else{assert!(authentic);assert_eq!(fs::read(&p).unwrap(),successor);}},
     'B'=>{let result=recover(&root,g,pairs,pred,b"pending",b"finished",succ);if authentic{assert_eq!(result.unwrap(),State::Recovered);accepted+=1;}else{assert_eq!(result.unwrap_err().kind(),std::io::ErrorKind::InvalidData);assert_eq!(fs::read(&p).unwrap(),old);assert_eq!(fs::read(&q).unwrap(),pending);denied+=1;}},
     'C'=>{assert_eq!(persistent::append(&root,g,pairs,pred,b"competing",b"foreign").unwrap_err().kind(),std::io::ErrorKind::InvalidData);competing+=1;},
     _=>unreachable!()
    }
   }
   if authentic{assert_eq!(fs::read(&p).unwrap(),successor);assert!(!q.exists());assert_eq!(recover(&root,g,pairs,a.commitment,b"pending",b"finished",b.commitment).unwrap(),State::Completed);}
   else{assert_eq!(fs::read(&p).unwrap(),old);assert_eq!(fs::read(&q).unwrap(),pending);}
   receipt.extend_from_slice(format!("{order}|{ordinal}|{first}|{second}|{}\n",if authentic{"RECOVER"}else{"DENY"}).as_bytes());
   fs::remove_dir_all(root).unwrap();
  }
 }
 assert_eq!((accepted,denied,competing),(6,6*end,6*(end+1)));
 let out=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("r{}-receipt.txt",9+first_bit));
 let digest=hash(&receipt);let hex:String=digest.iter().map(|b|format!("{b:02x}")).collect();
 if first_bit==0 {assert_eq!(hex,"f3c6e7c9e1de37bb4465432832c2f8d66534451d2fedff53715cdc062c0e0617");}
 if first_bit==1 {assert_eq!(hex,"f96ed34726f67b2a1504279d6fa6e54144993a8e0da7b41f7fbb7a637bc887db");}
 if first_bit==2 {assert_eq!(hex,"841bf677022ae39d04c731de172e5fe487ba9f7f3e59c51277fc68c50c5b54a8");}
 if first_bit==3 {assert_eq!(hex,"46a7a4296a84abe879e68f6e7c21a553e9bc685b7bd1269aee4bf6a714bc6bfc");}
 if first_bit==4 {assert_eq!(hex,"daf2012c44cd7b94c00854937fe39f62cc574af7f1060318dd31a3bb5b65aef3");}
 if first_bit==5 {assert_eq!(hex,"b4fcbcc912a34b6f8334232e52a69eea7002c2f9e0dabfeb2339caa0b7caa479");}
 if first_bit==6 {assert_eq!(hex,"a997af288fb2b5c9f7dbd7a1471cd0b6b3493611e3ed258b2a0af8044ad8bd22");}
 if first_bit==7 {assert_eq!(hex,"373d3974a1c53c973b7f7d89cca7f8c4cc4f674eac1f7d95d280c567ca17d678");}
 if first_bit==8 {assert_eq!(hex,"11a1968d0f41eeed0b2fbd89b99daf387d5dcf8b0107e511e2d6b6ad32bd72eb");}
 if first_bit==9 {assert_eq!(hex,"1a0a1a113dbaa2d2cc51875a1dac3b46904ce09e8fdec3bcbc5cac2cc5abd3a6");}
 if first_bit==10 {assert_eq!(hex,"e5c4f3593adeaa44c127a0837df4266141758b20d8cbbaae7927d9aacf5e085c");}
 if first_bit==11 {assert_eq!(hex,"5a6c4ee016b1de01c85b7c65197f9b7605d10ecbae3036400aa2e137d89cb8d6");}
 if first_bit==12 {assert_eq!(hex,"f0591fbc0aaa9043851af8092eb8fecdd83b36fc4addc0221fad9d165beda063");}
 if first_bit==13 {assert_eq!(hex,"6fdd7538ceba94d48ce03984319b0b6b2f970cb2b795d536183be34d6a9f1f5d");}
 if first_bit==14 {assert_eq!(hex,"089dc035d3992598f1a33ac0c0ab59fd5f9f3c5eb326e0a29ac1560978622841");}
 if first_bit==15 {assert_eq!(hex,"35a5fdc34b8185d825d4c2ae93c308bd54ac3bdf6d7b86ea5c9eb22185e2f2cf");}
 if first_bit==16 {assert_eq!(hex,"789234988967e2231a565122b9b8dc72bf68d38d8398c117782cc57e81914869");}
 if first_bit==17 {assert_eq!(hex,"542747af05dfefff7593c733506529275c7de4d5aab0b61a34eb802bd4142fa1");}
 if first_bit==18 {assert_eq!(hex,"c683ff7bd39bb29ea1588eaae7e111707d8bf70c39f4d80530ac243a82a1e431");}
 if first_bit==19 {assert_eq!(hex,"2eb0f1f848100b19db7690b72daa3f87b072ad27582784ca6dc54001bc6ad003");}
 if first_bit==20 {assert_eq!(hex,"d509696e541540b7465b6f0847fee5a940d9c42ad95fb16192f4a736e695f0a2");}
 if first_bit==21 {assert_eq!(hex,"4fb5283c6bcf913d08faf103df2fe240c076ff860b760f6dccb2ecdaf2d5b8dc");}
 if first_bit==22 {assert_eq!(hex,"e16532b11b41e5631cde0cc9c389cd5a6274a38962999df2eda9d9c0864d569a");}
 if first_bit==23 {assert_eq!(hex,"5581fa6d4542078024bd01b2851d87c81c4e13afaf93af94703d5a81f471a580");}
 if first_bit==24 {assert_eq!(hex,"5162dce692d07be4f3a9e7ebd7e32ee623dbe59390a42d3701c4ca749d888a56");}
 if first_bit==25 {assert_eq!(hex,"10efe2f6b9ab6a3ba3b1f76263324df4d6990a0d649f7e68c703ac9b1abbb8e9");}
 if first_bit==26 {assert_eq!(hex,"f5f37a2cc59bafb9662ad0f2fba2cf2ecbd42ba1282a9ae94db84f5494f63d54");}
 if first_bit==27 {assert_eq!(hex,"09e529b533bae744e82fb749f00759d0c263fa74edae6c25f758f201e2c5a08f");}
 if first_bit==28 {assert_eq!(hex,"5601169f63690e6458fc1a7092a63eb851c98ab6ed5e8748f7f47a2a5173023f");}
 if first_bit==29 {assert_eq!(hex,"8ddea1eb1a0b6e057e44ebca1f7020388f8199b6470bbe1ad9145b4b05e2c5d4");}
 if first_bit==30 {assert_eq!(hex,"3f5d7b2c4b51b1d2da86221264aa081d3688743ed98b98b6d7eaf9ce8ff07ecc");}
 if first_bit==31 {assert_eq!(hex,"a82b5afb6f57eef2c039616578240f516204b601bccec245eeb6edd0687c5902");}
 if first_bit==32 {assert_eq!(hex,"162c0280e942dc26a5ebe6918fb5503a6e6192e2a959759faeeead84ddb22189");}
 if first_bit==33 {assert_eq!(hex,"af337abb670e84d08d18f58d876ebce900cc9024b17b48e1248c773e93aef044");}
 if first_bit==34 {assert_eq!(hex,"7bcdc3f2656897d6a3969f745b346cde9ef864c0ac649639796e574b7018ca67");}
 if first_bit==35 {assert_eq!(hex,"fa30639aa8b9e645ad71c1a4ddabadaa174b4ac759aa69525c7bfd5523a94068");}
 if first_bit==36 {assert_eq!(hex,"64c50b17ae6b9eed4af9deb9e875cdf774ec9ec19d542ad81c38d61f6a147604");}
 if first_bit==37 {assert_eq!(hex,"ecf639e3afacda7c8407d3bac6a772a52cc5aa22cfe360fe14589d58bf702b97");}
 if first_bit==38 {assert_eq!(hex,"3347b1d2d9e0b94ab930a32d17dd9e1325c79f97ce5e9b3bd9b380c7b2df826e");}
 if first_bit==39 {assert_eq!(hex,"84f960ad918c6f21463ca7f4c7575cc13a2c8113fd0bcdba7f7d49695eb32484");}
 if first_bit==40 {assert_eq!(hex,"7d393324601c3c65a4228f3e0472806033b263d0f696a3ec6eec0608d7c52d13");}
 if first_bit==41 {assert_eq!(hex,"661d36c4ea421d64932ba81eccd8ee388f03b23b2304e14902eae8dd053ae910");}
 if first_bit==42 {assert_eq!(hex,"f20de42a974571dc835637f758397e14dab5a86ec1519dac601b508611190a0e");}
 if first_bit==43 {assert_eq!(hex,"dccf25a73cc15b921354e976b3085da2c2b5e9242020c8c5ac3ebd06c4fa3168");}
 if first_bit==44 {assert_eq!(hex,"6c52474664ba043f1d38df732e274bcf56f7691bfd775ad5a248bc3337272658");}
 if first_bit==45 {assert_eq!(hex,"4a349847fa7d878879fdbebfbe5e229605f7c00ee7dcaa8150259aa80c77a2e7");}
 receipt.extend_from_slice(format!("SHA256|{hex}\n").as_bytes());
 if first_bit==1 {
 let prior=std::fs::read(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("r9-receipt.txt")).unwrap();
 let prior_body=&prior[..prior.len()-72];
 let mut chain=hash(prior_body).to_vec();chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("r10-chain.txt"),format!("PREDECESSOR|f3c6e7c9e1de37bb4465432832c2f8d66534451d2fedff53715cdc062c0e0617\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==2 {
 let prior="b30cd6604c8940ca7e0d9813d90a7c24c722397ab565786d14dd9f3a9f91fe1e";
 let expected=format!("PREDECESSOR|f3c6e7c9e1de37bb4465432832c2f8d66534451d2fedff53715cdc062c0e0617\nSUCCESSOR|f96ed34726f67b2a1504279d6fa6e54144993a8e0da7b41f7fbb7a637bc887db\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r10-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r11-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==3 {
 let prior="ccf65eb0ec557da6fe5284ba5136afbc04edf2711a640533f5092b3544e3782c";
 let expected=format!("PREDECESSOR|b30cd6604c8940ca7e0d9813d90a7c24c722397ab565786d14dd9f3a9f91fe1e\nSUCCESSOR|841bf677022ae39d04c731de172e5fe487ba9f7f3e59c51277fc68c50c5b54a8\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r11-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r12-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==4 {
 let prior="56e313b538ee307df481fdfdc318607ad993c2e7b15419add73993ea90b3fa55";
 let expected=format!("PREDECESSOR|ccf65eb0ec557da6fe5284ba5136afbc04edf2711a640533f5092b3544e3782c\nSUCCESSOR|46a7a4296a84abe879e68f6e7c21a553e9bc685b7bd1269aee4bf6a714bc6bfc\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r12-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r13-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==5 {
 let prior="d4790e0c176353ffb0020cff9873d9972cfa8a20e2e0ece2afca9d4504b2b222";
 let expected=format!("PREDECESSOR|56e313b538ee307df481fdfdc318607ad993c2e7b15419add73993ea90b3fa55\nSUCCESSOR|daf2012c44cd7b94c00854937fe39f62cc574af7f1060318dd31a3bb5b65aef3\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r13-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r14-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==6 {
 let prior="61e03512ada5cb3e0f83b4081ad9be91058863d234589e94352f7216050fa2dc";
 let expected=format!("PREDECESSOR|d4790e0c176353ffb0020cff9873d9972cfa8a20e2e0ece2afca9d4504b2b222\nSUCCESSOR|b4fcbcc912a34b6f8334232e52a69eea7002c2f9e0dabfeb2339caa0b7caa479\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r14-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r15-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==7 {
 let prior="8d6c5f53056f077de8425a2f31302f649caa89568a7498a278479ad54a0b07c8";
 let expected=format!("PREDECESSOR|61e03512ada5cb3e0f83b4081ad9be91058863d234589e94352f7216050fa2dc\nSUCCESSOR|a997af288fb2b5c9f7dbd7a1471cd0b6b3493611e3ed258b2a0af8044ad8bd22\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r15-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r16-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==8 {
 let prior="f3966156be78ca890c0300807da6aefc23eacfced9165b7aadb3800875b59e31";
 let expected=format!("PREDECESSOR|8d6c5f53056f077de8425a2f31302f649caa89568a7498a278479ad54a0b07c8\nSUCCESSOR|373d3974a1c53c973b7f7d89cca7f8c4cc4f674eac1f7d95d280c567ca17d678\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r16-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r17-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==9 {
 let prior="cf39009b8d2b54762d066bbfd4f13747bad0bdd1850fd4889a55040fabd72077";
 let expected=format!("PREDECESSOR|f3966156be78ca890c0300807da6aefc23eacfced9165b7aadb3800875b59e31\nSUCCESSOR|11a1968d0f41eeed0b2fbd89b99daf387d5dcf8b0107e511e2d6b6ad32bd72eb\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r17-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r18-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==10 {
 let prior="5ed1f32d0dc65d3722b907c6a6ee2a92e4f840518f7904b011ee5418f2321571";
 let expected=format!("PREDECESSOR|cf39009b8d2b54762d066bbfd4f13747bad0bdd1850fd4889a55040fabd72077\nSUCCESSOR|1a0a1a113dbaa2d2cc51875a1dac3b46904ce09e8fdec3bcbc5cac2cc5abd3a6\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r18-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r19-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==11 {
 let prior="423e8edf5e59c60deca8ec4a2137448d61278947551fea4992127006eb7cc2f8";
 let expected=format!("PREDECESSOR|5ed1f32d0dc65d3722b907c6a6ee2a92e4f840518f7904b011ee5418f2321571\nSUCCESSOR|e5c4f3593adeaa44c127a0837df4266141758b20d8cbbaae7927d9aacf5e085c\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r19-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r20-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==12 {
 let prior="627b44f4955e616f39100fb7a506c9042175ff5d7bbebb708a6e7a0b63dd6203";
 let expected=format!("PREDECESSOR|423e8edf5e59c60deca8ec4a2137448d61278947551fea4992127006eb7cc2f8\nSUCCESSOR|5a6c4ee016b1de01c85b7c65197f9b7605d10ecbae3036400aa2e137d89cb8d6\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r20-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r21-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==13 {
 let prior="27f5e37a2eb397e9e2e3e2f77854de8990abf46aa1b52649956a5827390c45f9";
 let expected=format!("PREDECESSOR|627b44f4955e616f39100fb7a506c9042175ff5d7bbebb708a6e7a0b63dd6203\nSUCCESSOR|f0591fbc0aaa9043851af8092eb8fecdd83b36fc4addc0221fad9d165beda063\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r21-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r22-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==14 {
 let prior="a8d05040cb1cb295e32b95287527ea39f0d8e15b6ea63b97f99896373296eb63";
 let expected=format!("PREDECESSOR|27f5e37a2eb397e9e2e3e2f77854de8990abf46aa1b52649956a5827390c45f9\nSUCCESSOR|6fdd7538ceba94d48ce03984319b0b6b2f970cb2b795d536183be34d6a9f1f5d\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r22-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r23-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==15 {
 let prior="1fc5bef65443b1cb47e5e2571a388ee11b723ff67a1dbecfb813819ea6122b7c";
 let expected=format!("PREDECESSOR|a8d05040cb1cb295e32b95287527ea39f0d8e15b6ea63b97f99896373296eb63\nSUCCESSOR|089dc035d3992598f1a33ac0c0ab59fd5f9f3c5eb326e0a29ac1560978622841\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r23-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r24-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==16 {
 let prior="0b7f275c936ad73e9d968c96b42e0fbfbe437007f08ef488265bfb7d075c8237";
 let expected=format!("PREDECESSOR|1fc5bef65443b1cb47e5e2571a388ee11b723ff67a1dbecfb813819ea6122b7c\nSUCCESSOR|35a5fdc34b8185d825d4c2ae93c308bd54ac3bdf6d7b86ea5c9eb22185e2f2cf\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r24-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r25-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==17 {
 let prior="5c1be667e571087dd65025a81b63746eef66582a5923d90f72cc420aec5400b9";
 let expected=format!("PREDECESSOR|0b7f275c936ad73e9d968c96b42e0fbfbe437007f08ef488265bfb7d075c8237\nSUCCESSOR|789234988967e2231a565122b9b8dc72bf68d38d8398c117782cc57e81914869\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r25-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r26-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==18 {
 let prior="848d90146bf56982d3032aefaf70d34c3a07da85b5fa0c2250f48a1856712c29";
 let expected=format!("PREDECESSOR|5c1be667e571087dd65025a81b63746eef66582a5923d90f72cc420aec5400b9\nSUCCESSOR|542747af05dfefff7593c733506529275c7de4d5aab0b61a34eb802bd4142fa1\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r26-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r27-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==19 {
 let prior="1b78a451c0726efb530e6b58478bba21cdb43b6d4addda2a32ea57681b031c7e";
 let expected=format!("PREDECESSOR|848d90146bf56982d3032aefaf70d34c3a07da85b5fa0c2250f48a1856712c29\nSUCCESSOR|c683ff7bd39bb29ea1588eaae7e111707d8bf70c39f4d80530ac243a82a1e431\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r27-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r28-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==20 {
 let prior="215b56af202d62c2016f985b86f4ac843dda015f7cabe5e9dcdd57cc51954362";
 let expected=format!("PREDECESSOR|1b78a451c0726efb530e6b58478bba21cdb43b6d4addda2a32ea57681b031c7e\nSUCCESSOR|2eb0f1f848100b19db7690b72daa3f87b072ad27582784ca6dc54001bc6ad003\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r28-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r29-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==21 {
 let prior="0d228722965302d51ce8cf81df529e596a447a899e1d38a6181d0352f1db986f";
 let expected=format!("PREDECESSOR|215b56af202d62c2016f985b86f4ac843dda015f7cabe5e9dcdd57cc51954362\nSUCCESSOR|d509696e541540b7465b6f0847fee5a940d9c42ad95fb16192f4a736e695f0a2\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r29-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r30-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==22 {
 let prior="8053e26320d9aca55d8558d5bd70578fe98324bd0b6c55cf560513d92ffccd0d";
 let expected=format!("PREDECESSOR|0d228722965302d51ce8cf81df529e596a447a899e1d38a6181d0352f1db986f\nSUCCESSOR|4fb5283c6bcf913d08faf103df2fe240c076ff860b760f6dccb2ecdaf2d5b8dc\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r30-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r31-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==23 {
 let prior="464c65762591915153cf82757036f1fa414b1506eb7a55945de45240e6bdda7f";
 let expected=format!("PREDECESSOR|8053e26320d9aca55d8558d5bd70578fe98324bd0b6c55cf560513d92ffccd0d\nSUCCESSOR|e16532b11b41e5631cde0cc9c389cd5a6274a38962999df2eda9d9c0864d569a\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r31-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r32-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==24 {
 let prior="624281ed775b532fe926cd8b500edf7f01af5ef9b89e190256708743830108a8";
 let expected=format!("PREDECESSOR|464c65762591915153cf82757036f1fa414b1506eb7a55945de45240e6bdda7f\nSUCCESSOR|5581fa6d4542078024bd01b2851d87c81c4e13afaf93af94703d5a81f471a580\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r32-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r33-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==25 {
 let prior="5b6e50a917e75ec9f3a0f97850202b88814b718c3ce47218b24d21a06d363a0a";
 let expected=format!("PREDECESSOR|624281ed775b532fe926cd8b500edf7f01af5ef9b89e190256708743830108a8\nSUCCESSOR|5162dce692d07be4f3a9e7ebd7e32ee623dbe59390a42d3701c4ca749d888a56\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r33-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r34-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==26 {
 let prior="fca1966bcb4ee0d9a2c673679a6d40819b446a733d2f722cd750ee27d9e95e55";
 let expected=format!("PREDECESSOR|5b6e50a917e75ec9f3a0f97850202b88814b718c3ce47218b24d21a06d363a0a\nSUCCESSOR|10efe2f6b9ab6a3ba3b1f76263324df4d6990a0d649f7e68c703ac9b1abbb8e9\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r34-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r35-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==27 {
 let prior="5f0c1f204dfd2ee10d4e477df7f39e588935524caf3eb19d2f5b7b2b89da9d7d";
 let expected=format!("PREDECESSOR|fca1966bcb4ee0d9a2c673679a6d40819b446a733d2f722cd750ee27d9e95e55\nSUCCESSOR|f5f37a2cc59bafb9662ad0f2fba2cf2ecbd42ba1282a9ae94db84f5494f63d54\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r35-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r36-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==28 {
 let prior="b89509d89b3a432faec6bd22aea40dbd54bd81262b633940e9ff049d140ad936";
 let expected=format!("PREDECESSOR|5f0c1f204dfd2ee10d4e477df7f39e588935524caf3eb19d2f5b7b2b89da9d7d\nSUCCESSOR|09e529b533bae744e82fb749f00759d0c263fa74edae6c25f758f201e2c5a08f\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r36-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r37-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==29 {
 let prior="9627241ac722c008931a89d71d96735e0fb52341315c033cb4550c560e053def";
 let expected=format!("PREDECESSOR|b89509d89b3a432faec6bd22aea40dbd54bd81262b633940e9ff049d140ad936\nSUCCESSOR|5601169f63690e6458fc1a7092a63eb851c98ab6ed5e8748f7f47a2a5173023f\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r37-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r38-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==30 {
 let prior="b7672309f1206968d3d6174216cad5582b9576981b6e00e6ad8c7bf5355c741a";
 let expected=format!("PREDECESSOR|9627241ac722c008931a89d71d96735e0fb52341315c033cb4550c560e053def\nSUCCESSOR|8ddea1eb1a0b6e057e44ebca1f7020388f8199b6470bbe1ad9145b4b05e2c5d4\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r38-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r39-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==31 {
 let prior="2d7dcc469d66d8a33eea232877ded10d36b778be53d0aad80651e9a5825ba0ac";
 let expected=format!("PREDECESSOR|b7672309f1206968d3d6174216cad5582b9576981b6e00e6ad8c7bf5355c741a\nSUCCESSOR|3f5d7b2c4b51b1d2da86221264aa081d3688743ed98b98b6d7eaf9ce8ff07ecc\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r39-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r40-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==32 {
 let prior="b0f9a39117817d67c07ea352680dfa5e74202ed1ea88999edb00c415cef7e270";
 let expected=format!("PREDECESSOR|2d7dcc469d66d8a33eea232877ded10d36b778be53d0aad80651e9a5825ba0ac\nSUCCESSOR|a82b5afb6f57eef2c039616578240f516204b601bccec245eeb6edd0687c5902\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r40-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r41-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==33 {
 let prior="45c0e64281c1145e68ab94161d010f543289843bfd32afb56a5b39c1c8985557";
 let expected=format!("PREDECESSOR|b0f9a39117817d67c07ea352680dfa5e74202ed1ea88999edb00c415cef7e270\nSUCCESSOR|162c0280e942dc26a5ebe6918fb5503a6e6192e2a959759faeeead84ddb22189\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r41-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r42-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==34 {
 let prior="fe9f2b0c9365d72af4a3a7e2e58095f623a5e7fea13033673a86b9f83659650f";
 let expected=format!("PREDECESSOR|45c0e64281c1145e68ab94161d010f543289843bfd32afb56a5b39c1c8985557\nSUCCESSOR|af337abb670e84d08d18f58d876ebce900cc9024b17b48e1248c773e93aef044\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r42-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r43-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==35 {
 let prior="01f79777733db0ac6c187c6f435615e1148a36433171b2bcb54e8f5e9a0e086d";
 let expected=format!("PREDECESSOR|fe9f2b0c9365d72af4a3a7e2e58095f623a5e7fea13033673a86b9f83659650f\nSUCCESSOR|7bcdc3f2656897d6a3969f745b346cde9ef864c0ac649639796e574b7018ca67\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r43-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r44-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==36 {
 let prior="515810fe854b55d5d8b8381474c0312e104487a835de7e222c630dcdc0bf434c";
 let expected=format!("PREDECESSOR|01f79777733db0ac6c187c6f435615e1148a36433171b2bcb54e8f5e9a0e086d\nSUCCESSOR|fa30639aa8b9e645ad71c1a4ddabadaa174b4ac759aa69525c7bfd5523a94068\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r44-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r45-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==37 {
 let prior="810ec62ed7de7364d823458bc19e8dcd45adcfb9edf3434d5e7841bfc43e52c0";
 let expected=format!("PREDECESSOR|515810fe854b55d5d8b8381474c0312e104487a835de7e222c630dcdc0bf434c\nSUCCESSOR|64c50b17ae6b9eed4af9deb9e875cdf774ec9ec19d542ad81c38d61f6a147604\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r45-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r46-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==38 {
 let prior="3ae451041f7ef0959d99482a355f632c252673322b9cf7eb8893026a67a08a27";
 let expected=format!("PREDECESSOR|810ec62ed7de7364d823458bc19e8dcd45adcfb9edf3434d5e7841bfc43e52c0\nSUCCESSOR|ecf639e3afacda7c8407d3bac6a772a52cc5aa22cfe360fe14589d58bf702b97\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r46-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r47-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==39 {
 let prior="ef8aee9ada5b53d52258c9900fae640a60a986e23d4f4e45f23afb58370e0301";
 let expected=format!("PREDECESSOR|3ae451041f7ef0959d99482a355f632c252673322b9cf7eb8893026a67a08a27\nSUCCESSOR|3347b1d2d9e0b94ab930a32d17dd9e1325c79f97ce5e9b3bd9b380c7b2df826e\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r47-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r48-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==40 {
 let prior="90f54ac7ebe16930261a2d5694cdb37b6780c1ba72cb6a44ebe0a737d3b8dcff";
 let expected=format!("PREDECESSOR|ef8aee9ada5b53d52258c9900fae640a60a986e23d4f4e45f23afb58370e0301\nSUCCESSOR|84f960ad918c6f21463ca7f4c7575cc13a2c8113fd0bcdba7f7d49695eb32484\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r48-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r49-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==41 {
 let prior="06ada3ee9e14f4493a18cc9da21e617e532279f28c740f7767ad87851a7344ff";
 let expected=format!("PREDECESSOR|90f54ac7ebe16930261a2d5694cdb37b6780c1ba72cb6a44ebe0a737d3b8dcff\nSUCCESSOR|7d393324601c3c65a4228f3e0472806033b263d0f696a3ec6eec0608d7c52d13\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r49-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r50-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==42 {
 let prior="671b9cd2b4ebc55c3da17332d8b7d259bf7cf731a5463a7831d3e98c87abf53c";
 let expected=format!("PREDECESSOR|06ada3ee9e14f4493a18cc9da21e617e532279f28c740f7767ad87851a7344ff\nSUCCESSOR|661d36c4ea421d64932ba81eccd8ee388f03b23b2304e14902eae8dd053ae910\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r50-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r51-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==43 {
 let prior="34e47fb6c15186724b791c9915ff2e547b5d4ed42ce26de239f93508709d82be";
 let expected=format!("PREDECESSOR|671b9cd2b4ebc55c3da17332d8b7d259bf7cf731a5463a7831d3e98c87abf53c\nSUCCESSOR|f20de42a974571dc835637f758397e14dab5a86ec1519dac601b508611190a0e\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r51-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r52-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==44 {
 let prior="6f82df55b77e2882105cf420bd6afce8513c55310483bb00f262532ee32183e5";
 let expected=format!("PREDECESSOR|34e47fb6c15186724b791c9915ff2e547b5d4ed42ce26de239f93508709d82be\nSUCCESSOR|dccf25a73cc15b921354e976b3085da2c2b5e9242020c8c5ac3ebd06c4fa3168\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r52-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r53-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==45 {
 let prior="f5ea033f7d074aa71e17005d0c3ce46d0bedf213f65ea05613371dd70ac7d689";
 let expected=format!("PREDECESSOR|6f82df55b77e2882105cf420bd6afce8513c55310483bb00f262532ee32183e5\nSUCCESSOR|6c52474664ba043f1d38df732e274bcf56f7691bfd775ad5a248bc3337272658\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r53-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r54-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 if first_bit==46 {
 let prior="6224d060b4a2b0ca8a8d5c28277515e7685557a22a58fbf830f76fd17eb4b2d3";
 let expected=format!("PREDECESSOR|f5ea033f7d074aa71e17005d0c3ce46d0bedf213f65ea05613371dd70ac7d689\nSUCCESSOR|4a349847fa7d878879fdbebfbe5e229605f7c00ee7dcaa8150259aa80c77a2e7\nCHAIN|{prior}\n");
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 assert_eq!(fs::read(dir.join("r54-chain.txt")).unwrap(),expected.as_bytes());
 let mut chain:Vec<u8>=(0..64).step_by(2).map(|i|u8::from_str_radix(&prior[i..i+2],16).unwrap()).collect();
 chain.extend_from_slice(&digest);
 let chained:String=hash(&chain).iter().map(|b|format!("{b:02x}")).collect();
 fs::write(dir.join("r55-chain.txt"),format!("PREDECESSOR|{prior}\nSUCCESSOR|{hex}\nCHAIN|{chained}\n")).unwrap();
 }
 fs::write(out,receipt).unwrap();
 fs::remove_dir_all(base).unwrap();
 }
}
