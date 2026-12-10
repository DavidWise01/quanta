use daybreak_xcviii_succession::{hash,Row,persistent,recovery::{recover,State}};
use std::{fs::{self,File,OpenOptions},io::{Write,BufRead,BufReader},path::Path,process::{Command,Stdio}};
use fs2::FileExt;
fn fixture() -> (Vec<u8>,Vec<u8>) {
    let a=Row::new(hash(b"genesis"),b"c1",b"f1");
    let b=Row::new(a.commitment,b"c2",b"f2");
    let old=a.encode().to_vec(); let mut next=old.clone(); next.extend_from_slice(&b.encode()); (old,next)
}
#[test]
fn child_boundary() {
    let Ok(mode)=std::env::var("DB98R3_MODE") else {return};
    let root=std::path::PathBuf::from(std::env::var_os("DB98R3_ROOT").unwrap());
    let (_,next)=fixture();
    let p=root.join("registry.bin"); let q=root.join("registry.pending");
    let g=hash(b"genesis"); let a=Row::new(g,b"c1",b"f1"); let b=Row::new(a.commitment,b"c2",b"f2");
    let pairs:&[(&[u8], &[u8])]=&[(b"c1",b"f1")];
    if mode=="recover" || mode=="completed" {
        let state=recover(&root,g,pairs,a.commitment,b"c2",b"f2",b.commitment).unwrap();
        assert_eq!(state,if mode=="recover" {State::Recovered} else {State::Completed});
        let all:&[(&[u8], &[u8])]=&[(b"c1",b"f1"),(b"c2",b"f2")];
        assert!(persistent::append(&root,g,all,b.commitment,b"c2",b"f2").is_err());
        return;
    }
    let lock=OpenOptions::new().create(true).read(true).write(true).open(root.join("registry.lock")).unwrap();
    lock.lock_exclusive().unwrap();
    let mut out=OpenOptions::new().create_new(true).write(true).open(&q).unwrap();
    if mode=="partial" {out.write_all(&next[..127]).unwrap();} else {out.write_all(&next).unwrap();}
    if mode=="synced" || mode=="promoted" {out.sync_all().unwrap();}
    if mode=="promoted" {drop(out);fs::rename(&q,&p).unwrap();File::open(&root).unwrap().sync_all().unwrap();}
    println!("DB98R3_READY");std::io::stdout().flush().unwrap();
    loop {std::thread::park();}
}
fn child(root:&Path,mode:&str)->Command {
    let mut c=Command::new(std::env::current_exe().unwrap());
    c.args(["--exact","child_boundary","--nocapture"]).env("DB98R3_ROOT",root).env("DB98R3_MODE",mode);
    c
}
#[test]
fn killed_writer() {
    let base=std::env::temp_dir().join(format!("db98r3-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&base).unwrap();
    let (old,next)=fixture();
    for mode in ["partial","unsynced","synced","promoted"] {
        let root=base.join(mode);fs::create_dir(&root).unwrap();let p=root.join("registry.bin");let q=root.join("registry.pending");fs::write(&p,&old).unwrap();
        let mut proc=child(&root,mode).stdout(Stdio::piped()).spawn().unwrap();
        let mut reader=BufReader::new(proc.stdout.take().unwrap());
        let mut line=String::new();
        loop {line.clear();assert_ne!(reader.read_line(&mut line).unwrap(),0);if line.contains("DB98R3_READY"){break;}}
        proc.kill().unwrap();assert!(!proc.wait().unwrap().success());
        if mode=="partial" {
            let g=hash(b"genesis");let a=Row::new(g,b"c1",b"f1");let b=Row::new(a.commitment,b"c2",b"f2");
            assert!(recover(&root,g,&[(b"c1",b"f1")],a.commitment,b"c2",b"f2",b.commitment).is_err());
            assert_eq!(fs::read(&p).unwrap(),old);assert_eq!(fs::read(&q).unwrap(),next[..127]);continue;
        }
        assert!(child(&root,if mode=="promoted" {"completed"} else {"recover"}).status().unwrap().success());
        assert_eq!(fs::read(&p).unwrap(),next);assert!(!q.exists());
        assert!(child(&root,"completed").status().unwrap().success());
    }
    fs::remove_dir_all(base).unwrap();
}
