//! Sonde temporaire (S2-15) : WAITCNT bit 14 (prefetch) influence-t-il le
//! coût mesuré de séquences identiques ?

mod common;

use common::FlatBus;
use gba_core::{Bus, Machine};
use gba_cpu::Cpu;

fn machine(code: &[u32]) -> Cpu<FlatBus> {
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE + code.len() * 4];
    for (index, word) in code.iter().enumerate() {
        let bytes = word.to_le_bytes();
        let start = index * 4;
        rom[start..start + 4].copy_from_slice(&bytes);
    }
    let mut cpu = Cpu::new(FlatBus::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu
}

fn total(code: &[u32], waitcnt: u16) -> u64 {
    let mut cpu = machine(code);
    cpu.bus_mut().write16(0x0400_0204, waitcnt);
    let mut sum = 0_u64;
    for _ in 0..code.len() {
        sum = sum.saturating_add(cpu.step_instruction());
    }
    sum
}

#[test]
fn probe_bit14() {
    // 1) 16 NOP ARM en ROM (fetch seul).
    let nops = [0xE1A0_0000_u32; 16];
    let a = total(&nops, 0x0000);
    let b = total(&nops, 0x4000);
    println!(
        "NOPs ARM        0000={a}  4000={b}  delta={}",
        b as i64 - a as i64
    );

    // 2) 16 nops avec WAITCNT 0x0004 / 0x4004 (WS0 N=3).
    let c = total(&nops, 0x0004);
    let d = total(&nops, 0x4004);
    println!(
        "NOPs ARM  N     0004={c}  4004={d}  delta={}",
        d as i64 - c as i64
    );

    // 3) 16 nops avec WAITCNT 0x0010 / 0x4010 (WS0 S=1).
    let e = total(&nops, 0x0010);
    let f = total(&nops, 0x4010);
    println!(
        "NOPs ARM  S     0010={e}  4010={f}  delta={}",
        f as i64 - e as i64
    );

    // 4) Charge depuis la ROM : LDR r1, [r0] avec r0 = 0x08000000.
    //    MOV r0,#0x08000000 n'existe pas en immédiat : MOV r0,#8 puis LSL 24.
    let ldr = [
        0xE3A0_0008, // MOV r0, #8
        0xE1A0_0240, // MOV r0, r0, LSL #24  -> 0x08000000
        0xE590_1000, // LDR r1, [r0]
        0xE590_1000, // LDR r1, [r0]
        0xE590_1000, // LDR r1, [r0]
        0xE590_1000, // LDR r1, [r0]
        0xE1A0_0000, // NOP
        0xE1A0_0000,
        0xE1A0_0000,
        0xE1A0_0000,
        0xE1A0_0000,
        0xE1A0_0000,
        0xE1A0_0000,
        0xE1A0_0000,
    ];
    for (w0, w1, label) in [
        (0x0000, 0x4000, "LDR"),
        (0x0004, 0x4004, "LDR+N"),
        (0x0010, 0x4010, "LDR+S"),
        (0x0014, 0x4014, "LDR+NS"),
    ] {
        let g = total(&ldr, w0);
        let h = total(&ldr, w1);
        println!(
            "{label:8}         {w0:04x}={g}  {w1:04x}={h}  delta={}",
            h as i64 - g as i64
        );
    }

    // 5) Recopie du contenu de WAITCNT relu après écriture.
    let mut cpu = machine(&nops);
    cpu.bus_mut().write16(0x0400_0204, 0x4000);
    println!("WAITCNT relu = {:#06x}", cpu.bus_mut().read16(0x0400_0204));
}
