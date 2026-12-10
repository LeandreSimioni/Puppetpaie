//! Le binaire livre (`moteur`, construit sans la feature `atelier`, que seule la crate `atelier` allume) ne contient pas
//! la redirection de l'atelier ni l'identite du poste de l'editeur : ni les noms des variables `PUPPETPAIE_ATELIER_*`,
//! ni la phrase du refus. Il reste ici :
//! il lit le binaire `moteur`, que seuls les essais du moteur voient.
#![forbid(unsafe_code)]

#[cfg(not(feature = "atelier"))]
mod livre {
    const LIVRE: &str = env!("CARGO_BIN_EXE_moteur");

    fn contient(octets: &[u8], aiguille: &[u8]) -> bool {
        octets.windows(aiguille.len()).any(|f| f == aiguille)
    }

    /// Le binaire livre ne porte ni les noms des variables de redirection, ni la phrase du refus, ni l'adresse refusee :
    /// le code de l'atelier n'y est pas compile. On n'y cherche que ce que seul ce code ecrit : les donnees livrees
    /// rangees dans le programme peuvent nommer l'outil qui les a extraites (`moteur-atelier extraire emplois`).
    #[test]
    fn le_binaire_livre_ne_contient_pas_la_redirection() {
        let octets = std::fs::read(LIVRE).unwrap();
        for absent in ["PUPPETPAIE_ATELIER", "Ceci est le binaire de l'atelier", "adresse-non-locale-refusee"] {
            assert!(!contient(&octets, absent.as_bytes()), "le binaire livre contient « {} »", absent);
        }
    }
}
