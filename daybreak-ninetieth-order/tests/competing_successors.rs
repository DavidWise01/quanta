use daybreak_xcviii_succession::{hash,Row,persistent};
use std::{fs,path::Path,process::{Command,Stdio},time::{Duration,Instant}};
fn wait_for(p:&Path) {
    let start=Instant::now();
    while !p.exists() { assert!(start.elapsed()<Duration::from_secs(15),"barrier timeout"); std::thread::sleep(Duration::from_millis(5)); }
}
#[test]
fn competing_child() {
    let Ok(id)=std::env::var("DB98R4_ID") else {return};
    let root=std::path::PathBuf::from(std::env::var_os("DB98R4_ROOT").unwrap());
    let g=hash(b"genesis");let a=Row::new(g,b"original-c",b"original-f");
    let c=format!("candidate-{id}");let f=format!("completion-{id}");
    fs::write(root.join(format!("ready-{id}")),b"ready").unwrap();
    wait_for(&root.join("go"));
    let result=persistent::append(&root,g,&[(b"original-c",b"original-f")],a.commitment,c.as_bytes(),f.as_bytes());
    match result {
        Ok(t)=>{assert_eq!(t,Row::new(a.commitment,c.as_bytes(),f.as_bytes()).commitment);fs::write(root.join(format!("result-{id}")),b"accepted").unwrap();},
        Err(e)=>{assert_eq!(e.kind(),std::io::ErrorKind::InvalidData);fs::write(root.join(format!("result-{id}")),b"denied").unwrap();}
    }
}
#[test]
fn competing_successors() {
    let base=std::env::temp_dir().join(format!("db98r4-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&base).unwrap();
    let g=hash(b"genesis");let a=Row::new(g,b"original-c",b"original-f");
    for i in 0..16 {
        let root=base.join(i.to_string());fs::create_dir(&root).unwrap();
        let p=root.join("registry.bin");fs::write(&p,a.encode()).unwrap();
        let spawn=|id:&str| Command::new(std::env::current_exe().unwrap()).args(["--exact","competing_child"]).env("DB98R4_ID",id).env("DB98R4_ROOT",&root).stdout(Stdio::null()).spawn().unwrap();
        let mut x=spawn("A");let mut y=spawn("B");
        wait_for(&root.join("ready-A"));wait_for(&root.join("ready-B"));fs::write(root.join("go"),b"go").unwrap();
        assert!(x.wait().unwrap().success());assert!(y.wait().unwrap().success());
        let ra=fs::read(root.join("result-A")).unwrap();let rb=fs::read(root.join("result-B")).unwrap();
        let winner=if ra==b"accepted" {assert_eq!(rb,b"denied");"A"} else {assert_eq!(ra,b"denied");assert_eq!(rb,b"accepted");"B"};
        let c=format!("candidate-{winner}");let f=format!("completion-{winner}");
        let b=Row::new(a.commitment,c.as_bytes(),f.as_bytes());
        let mut expected=a.encode().to_vec();expected.extend_from_slice(&b.encode());
        assert_eq!(fs::read(&p).unwrap(),expected);assert!(!root.join("registry.pending").exists());
        assert!(persistent::append(&root,g,&[(b"original-c",b"original-f"),(c.as_bytes(),f.as_bytes())],b.commitment,c.as_bytes(),f.as_bytes()).is_err());
        assert_eq!(fs::read(&p).unwrap(),expected);
    }
    fs::remove_dir_all(base).unwrap();
}
