//! VM instruksi sederhana: 8 register, memori RAM virtual, program aplikasi virtual.
#[derive(Clone, Debug)]
pub enum Instr {
    Load(usize, i64),      // reg = nilai
    Add(usize, usize),     // reg[a] += reg[b]
    Store(usize, usize),   // ram[addr] = reg
    LoadMem(usize, usize), // reg = ram[addr]
    Print(usize),          // keluarkan reg ke log
    Halt,
}

pub struct Vm {
    pub regs: [i64; 8],
    pub ram: Vec<i64>,
    pub log: Vec<String>,
    pub cycles: u64,
}

impl Vm {
    pub fn new(ram_cells: usize) -> Self {
        Vm { regs: [0; 8], ram: vec![0; ram_cells], log: Vec::new(), cycles: 0 }
    }
    pub fn run(&mut self, prog: &[Instr]) {
        for ins in prog {
            self.cycles += 1;
            match *ins {
                Instr::Load(r, v) => self.regs[r % 8] = v,
                Instr::Add(a, b) => self.regs[a % 8] += self.regs[b % 8],
                Instr::Store(addr, r) => {
                    if addr < self.ram.len() { self.ram[addr] = self.regs[r % 8]; }
                }
                Instr::LoadMem(r, addr) => {
                    if addr < self.ram.len() { self.regs[r % 8] = self.ram[addr]; }
                }
                Instr::Print(r) => self.log.push(format!("{}", self.regs[r % 8])),
                Instr::Halt => break,
            }
        }
    }
}

/// Program demo aplikasi virtual: hitung 40 + 2, simpan, cetak.
pub fn demo_program() -> Vec<Instr> {
    vec![
        Instr::Load(0, 40),
        Instr::Load(1, 2),
        Instr::Add(0, 1),
        Instr::Store(0, 0),
        Instr::LoadMem(2, 0),
        Instr::Print(2),
        Instr::Halt,
    ]
}
