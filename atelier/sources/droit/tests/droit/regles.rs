//! LES REGLES QUE LA LOI CHIFFRE (`regles-base.json`) : chacune dit sa valeur, et de quel cote elle retient, dans les mots
//! de son texte. Le programme les refuse sinon, le jour ou un calcul les lit : ici, avant de les livrer.

#[test]
fn chaque_regle_de_la_loi_est_dite_par_son_texte() {
    droit::regles::regles().unwrap_or_else(|e| panic!("{}", e.en_lignes()));
}
