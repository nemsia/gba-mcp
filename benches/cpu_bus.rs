//! Benchmark `criterion` du coût par appel au bus mémoire (ticket S2-11).
//!
//! Mesure un **nombre fixe** d'appels à l'API publique de `gba-mem` (`Bus`
//! sur `MemoryMap`) : une lecture 32 bits puis une écriture 32 bits par
//! adresse, soit un coût moyen **par appel mémoire**. Aucune ROM externe,
//! aucune horloge système, aucune allocation explicite dans le corps du banc :
//! le bus et le tableau d'adresses sont pré-alloués avant la mesure.
//!
//! Vague W17-01 (chemin typé W18) : mesure également **une** consignation par
//! trame via `gba_mcp::McpServer::consigner_audio_hote`, avec un récepteur qui
//! expose son état matériel par `FournirEtatRecepteurApu` et une tranche
//! d'écritures pré-allouée. Aucune boucle d'instruction, aucune ROM, aucune
//! horloge système directe et aucune valeur d'oracle dans la mesure : aucune
//! allocation explicite dans le corps du banc, mais la mesure inclut la
//! conversion typée de l'état du récepteur et la copie des écritures
//! effectuées par `consigner_audio_hote` (coût hôte complet, pas un coût isolé),
//! sans sérialisation JSON à la frontière de trame.
//!
//! Exécution : `cargo bench --bench cpu_bus`

use criterion::{Criterion, black_box, criterion_group, criterion_main};
use gba_core::{AudioRegisterWrite, Bus, TMNCNT_H_BASE};
use gba_mcp::{EtatRecepteurApu, FournirEtatRecepteurApu, McpServer};
use gba_mem::{IWRAM_BASE, MemoryMap};
use serde::{Deserialize, Serialize};

/// Nombre d'adresses visitées par itération : 1 024 lectures et 1 024
/// écritures (4 Ko, bien dans les 32 Ko de l'IWRAM).
const ADRESSES: usize = 1_024;

/// Écritures miroir conservées dans le récepteur de la trame (GBATEK :
/// `TMnCNT_H`, bit 7 de validation). Tableau de taille fixe, sans allocation.
const ECRITURES_PAR_TRAME: usize = 4;

/// Récepteur APU de l'hôte, état pré-alloué une seule fois : son état matériel
/// est exposé par `FournirEtatRecepteurApu` à la frontière de trame, sans
/// sérialisation du récepteur.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct RecepteurAudioBan {
    ecritures: [AudioRegisterWrite; ECRITURES_PAR_TRAME],
}

/// Expose l'état matériel du récepteur en données pures : les seules
/// écritures miroir qu'il conserve sont projetées dans les registres GBATEK
/// `TMnCNT_L` / `TMnCNT_H` des quatre timers. Les champs que le récepteur ne
/// possède pas gardent leur valeur par défaut ; les FIFO restent vides
/// (`Vec::new()`, aucun tas touché). Aucune allocation dans la portion
/// mesurée, aucun cycle propre, aucune horloge système, aucune valeur d'oracle.
impl FournirEtatRecepteurApu for RecepteurAudioBan {
    fn etat_recepteur_apu(&self) -> EtatRecepteurApu {
        let mut etat = EtatRecepteurApu::default();
        for ecriture in self.ecritures.iter() {
            for timer in 0..=3_u8 {
                let index = usize::from(timer);
                if AudioRegisterWrite::timer_reload_addr(timer) == Some(ecriture.addr) {
                    etat.tm_cnt_l[index] = ecriture.value;
                }
                if AudioRegisterWrite::timer_control_addr(timer) == Some(ecriture.addr) {
                    etat.tm_cnt_h[index] = ecriture.value;
                }
            }
        }
        etat
    }
}

fn bench_bus_lectures_ecritures(c: &mut Criterion) {
    // Tableau sur la pile pré-alloué avant la mesure, rempli sans allocation.
    let mut adresses = [IWRAM_BASE; ADRESSES];
    let mut suivante = IWRAM_BASE;
    for adresse in adresses.iter_mut() {
        *adresse = suivante;
        suivante = suivante.wrapping_add(4);
    }

    // Le bus est construit une seule fois, hors de la boucle mesurée.
    let mut bus = MemoryMap::new();

    c.bench_function("cpu_bus/cout_par_appel_memoire", |b| {
        b.iter(|| {
            let mut somme = 0_u32;
            for &adresse in adresses.iter() {
                let valeur = black_box(bus.read32(black_box(adresse)));
                bus.write32(black_box(adresse), black_box(valeur.wrapping_add(1)));
                somme = somme.wrapping_add(valeur);
            }
            black_box(somme)
        })
    });
}

/// Coût d'une consignation audio de l'hôte par trame (un seul appel dans
/// `b.iter()`) : le serveur, le récepteur sérialisable et la tranche
/// d'écritures sont construits hors de la mesure.
fn bench_consigner_audio_par_trame(c: &mut Criterion) {
    let mut serveur = McpServer::new();
    let recepteur = RecepteurAudioBan {
        ecritures: [AudioRegisterWrite::new(TMNCNT_H_BASE, 0x0080); ECRITURES_PAR_TRAME],
    };
    let ecritures = [AudioRegisterWrite::new(TMNCNT_H_BASE, 0x0080); ECRITURES_PAR_TRAME];

    c.bench_function("cpu_bus/consignation_audio_par_trame", |b| {
        b.iter(|| {
            serveur.consigner_audio_hote(black_box(&recepteur), black_box(&ecritures));
        })
    });
}

criterion_group!(
    bancs,
    bench_bus_lectures_ecritures,
    bench_consigner_audio_par_trame
);
criterion_main!(bancs);
