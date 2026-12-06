// Positive phase is clockwise in screen coordinates (y down).
const ROM: [u8; 10] = [0,1,2,3,4,5,6,7,8,9];
const EXPECTED: [u32; 6] = [1,0,0,0,0,1];
#[derive(Debug)]
struct Vm { registers: [u32;8], memory: [u32;256], ledger: Vec<(u32,u8,u32)>, depth: u32, external: u32, internal: u64, spin: u32, halted: bool }
impl Vm {
 fn new(depth:u32)->Self { assert!((1..=9).contains(&depth)); let mut r=[0;8];r[0]=1;Self{registers:r,memory:[0;256],ledger:Vec::new(),depth,external:0,internal:0,spin:0,halted:false} }
 fn step(&mut self)->bool { if self.halted || self.ledger.len()>=128 {return false} let pc=self.registers[7] as usize; let op=ROM[pc]; self.external+=1;self.internal+=1_000_000/(1+self.depth as u64);self.spin=(self.spin+37)%360; if pc<3 {self.registers[1]=pc as u32+1;} else if pc<9 {let i=pc-3;self.memory[i]=EXPECTED[i];self.registers[2+i%4]=EXPECTED[i];self.registers[6]+=1;} else {self.halted=true;} self.registers[7]+=1;self.ledger.push((pc as u32,op,self.registers[0]));true }
}
fn main(){let mut v=Vm::new(5);while v.step(){} println!("{:?}",v);}
#[test] fn all_depths(){for d in 1..=9 {let mut v=Vm::new(d);while v.step(){} assert_eq!(v.registers[0],1);assert_eq!(v.external,10);assert_eq!(v.spin,10);assert_eq!(v.internal,10*(1_000_000/(1+d as u64)));assert_eq!(&v.memory[..6],&EXPECTED);assert_eq!(v.ledger.len(),10);assert!(!v.step());}}
