//! SONDE TEMPORAIRE — dump du verdict io-read (revue open bus, S2-10).
//! Supprimée après analyse.

mod common;

use common::FlatBus;
use gba_core::{Bus, Machine};
use gba_cpu::Cpu;
use gba_mem::{KEY_A, KEY_B, KEY_DOWN};

const SRAM: u32 = 0x0E00_0000;
const SUITE_ID: u32 = 0x0300_00AC + 7;
const TEST_ID: u32 = 0x0300_00AC + 6;
const IDLE: u8 = 0xFF;

fn read8(bus: &mut FlatBus, addr: u32) -> u8 {
    bus.read8(addr)
}

fn spin(cpu: &mut Cpu<FlatBus>, n: u64) {
    for _ in 0..n {
        cpu.step_instruction();
    }
}

fn wait_for(
    cpu: &mut Cpu<FlatBus>,
    max: u64,
    probe: impl Fn(&mut FlatBus) -> Option<u8>,
) -> Option<u8> {
    for _ in 0..max {
        if let Some(v) = probe(cpu.bus_mut()) {
            return Some(v);
        }
        cpu.step_instruction();
    }
    None
}

#[test]
#[ignore = "trace"]
fn dump_journal() {
    let rom = std::fs::read("roms/suite.gba").unwrap_or_default();
    let mut cpu = Cpu::new(FlatBus::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu.bus_mut().set_keys(0);
    spin(&mut cpu, 3_600_000);

    // Aller directement à la suite n°1 (`ioReadTestSuite`) pour un journal
    // vierge — `savprintf` plafonne à 32 Ko et la suite memory l'occuperait.
    cpu.bus_mut().set_keys(KEY_DOWN);
    spin(&mut cpu, 45_000);
    cpu.bus_mut().set_keys(0);
    spin(&mut cpu, 8_000);

    cpu.bus_mut().set_keys(KEY_A);
    let entered = wait_for(&mut cpu, 1_000_000, |bus| {
        let id = read8(bus, SUITE_ID);
        (id != IDLE).then_some(id)
    });
    assert_eq!(entered, Some(1), "entrée suite ioRead (suiteId=1)");
    cpu.bus_mut().set_keys(0);
    wait_for(&mut cpu, 10_000_000, |bus| {
        let id = read8(bus, TEST_ID);
        (id != IDLE).then_some(id)
    })
    .expect("run() ioRead non démarré");

    loop {
        spin(&mut cpu, 8_000);
        cpu.bus_mut().set_keys(KEY_B);
        if wait_for(&mut cpu, 32_000, |bus| {
            let id = read8(bus, SUITE_ID);
            (id == IDLE).then_some(id)
        })
        .is_some()
        {
            break;
        }
    }
    cpu.bus_mut().set_keys(0);
    spin(&mut cpu, 8_000);

    // Compteurs passes/totalResults (paires IWRAM) pour corrélation.
    let mut counters = String::new();
    for i in 0..14_usize {
        let base = 0x0300_2E7C_u32 + u32::try_from(i).unwrap_or(0) * 8;
        let p = cpu.bus_mut().read32(base);
        let t = cpu.bus_mut().read32(base + 4);
        counters.push_str(&format!("[{i}] 0x{base:08X} passes={p} total={t}\n"));
    }
    std::fs::write(std::env::temp_dir().join("gba_counters.txt"), counters)
        .expect("écriture compteurs");

    let mut out = String::new();
    for i in 0..0x8000_u32 {
        let b = cpu.bus_mut().read8(SRAM.wrapping_add(i));
        if b == 0 {
            out.push('\u{1}');
        } else {
            out.push(char::from(b));
        }
    }
    let path = std::env::temp_dir().join("gba_journal.txt");
    std::fs::write(&path, &out).expect("écriture dump");
    eprintln!("dump écrit : {} ({} octets)", path.display(), out.len());
}
