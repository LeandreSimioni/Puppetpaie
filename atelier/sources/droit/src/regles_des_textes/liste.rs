// Une regle par ligne : son nom, ce qu'elle recoit, ce qu'elle rend, la donnee qui cite son texte et l'endroit de sa source.
// `build.rs` la lit dans le texte, et le logiciel ne se fabrique pas si elle n'en sort pas ; `regles_des_textes.rs` la donne a la paie.
regles_des_textes! {
    indemnite_de_fin_de_contrat: (Brut,) => IndemniteDeFinDeContrat, "permanents-base.json", "/indemnite_precarite/indemnite/montant/source";
}
