//! Décomposition RGB555 partagée par les deux conversions hôtes (GUI `egui`
//! et encodeur PNG). GBATEK : un demi-mot vaut `0b0bbbbbgggggrrrrr`, donc le
//! rouge occupe les bits 0-4, le vert les bits 5-9 et le bleu les bits 10-14.
//!
//! Le framebuffer du PPU reste brut : cette lecture n'a lieu que dans
//! l'adaptateur hôte, sans cycle ajouté ni allocation.

/// Décompose un demi-mot RGB555 en triplet `(r, g, b)` 8 bits.
///
/// Chaque composante 5 bits est étendue sur 8 bits par `(valeur * 255) / 31`
/// (GBATEK), sans facteur empirique. Aucune allocation et aucune panique : la
/// conversion d'entier est ramenée à zéro si elle déborde, ce qui ne peut pas
/// arriver ici (au plus `255`).
pub fn rgb555_vers_rgb8(demi_mot: u16) -> (u8, u8, u8) {
    let r = u32::from(demi_mot & 0x1F);
    let g = u32::from((demi_mot >> 5) & 0x1F);
    let b = u32::from((demi_mot >> 10) & 0x1F);
    let canal = |valeur: u32| -> u8 {
        let etendu = (valeur * 255) / 31;
        u8::try_from(etendu).unwrap_or_default()
    };
    (canal(r), canal(g), canal(b))
}

#[cfg(test)]
mod tests {
    use super::rgb555_vers_rgb8;

    /// Ciel du jeu : `0x7F0E` = r14, g24, b31 → extension 5→8 bits.
    #[test]
    fn ciel_gbatek_est_bleu() {
        assert_eq!(rgb555_vers_rgb8(0x7F0E), (115, 197, 255));
    }

    /// Demi-mot symétrique : seul le rouge est posé, pas le bleu.
    #[test]
    fn rouge_pur() {
        assert_eq!(rgb555_vers_rgb8(0x001F), (255, 0, 0));
    }

    /// Contrôle complémentaire sur le canal médian.
    #[test]
    fn vert_pur() {
        assert_eq!(rgb555_vers_rgb8(0x03E0), (0, 255, 0));
    }

    /// Valeur maximale : les trois canaux saturent à 255.
    #[test]
    fn blanc() {
        assert_eq!(rgb555_vers_rgb8(0x7FFF), (255, 255, 255));
    }
}
