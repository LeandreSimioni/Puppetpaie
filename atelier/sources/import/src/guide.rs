//! LE GUIDE DE L'IMPORT : ce qu'une compagnie qui vient d'un logiciel precedent met dans sa boite aux lettres `import/`,
//! ce que le moteur sait lire de chaque piece, et ce qui restera a dire (`GUIDE`) ; chaque phrase dit ce que le code de l'import lit, et rien d'autre :
//! - les bulletins : `bulletin_lu` (`Entreprise`, `Salarie`, `BulletinLu`), et la fiche que `bulletins` en tire
//!   (`fiche_entreprise`, `statut_et_metier`) ;
//! - les DSN : `declarations::dsn_lue::lire` (`DsnLue` : `EntrepriseDeclaree`, `IndividuDeclare`, `ContratDeclare`, `VersementLu`, le bloc 20, la licence 40.049,
//!   le numero d'adherent Conges Spectacles 40.022, le contact S20.G00.07) et `parametrage` (le code risque 40.040, les
//!   adhesions S21.G00.15) ;
//! - les certificats Congés Spectacles : `certificat_lu` (`Certificat`), et ce que `bulletins` en tire
//!   (`fiche_de_certificats`, `entreprise_du_certificat`, `contrat_du_certificat`) ;
//! - les AEM : `dsn_aem::lire_aem` (`ContratAtteste`) ; en PDF, `aem_lu` (`Aem`), et `bulletins` (`contrat_de_l_aem`) ;
//! - les AER Cinéma Spectacle et les feuillets du GUSO : `aem_lu::lire_un_formulaire` (par les champs du formulaire, une
//!   `Aem` par periode) ;
//! - les archives : `tri` (un zip s'ouvre, son contenu se trie comme le reste ; un PDF sans texte ne se lit pas).
//!
//! L'ESSENTIEL D'ABORD : les bulletins refont l'historique, une DSN deposee pre-remplit la configuration
//! (`routes::importation::parametrage`) ; puis ce qu'on peut mettre si certains documents manquent.
//!
//! Ce qui restera a dire : ce qu'aucune de ces lectures ne donne -- la nature d'un contrat de permanent
//! (`nature`), et ce que « Pour demarrer » demande encore (les conges d'un permanent repris compris)
//! (`declarations::demarrage`), que la page montre apres l'import ; ce qu'une DSN pourrait donner s'y dit a part
//! (`declarations::demarrage::ParUneDsn`). Un document ajoute ensuite se reprend de meme : seul le neuf est repris.

/// Le guide, tel que le « i » de la page le dit (`routes::explication`).
pub const GUIDE: [&str; 6] = [
    "Reprenez toutes vos fiches de paie en PDF, telles que votre ancien logiciel les imprime : elles refont les salariés, les spectacles, les contrats et les paies. Pas de photo ni de scan : le logiciel lit le texte du PDF.",
    "Ajoutez une DSN déposée sur net-entreprises : elle remplit la configuration (Siret, organismes, taux d'accidents du travail, prévoyance) et la naissance des salariés.",
    "S'il manque des bulletins : les certificats Congés Spectacles (PDF d'Audiens), les attestations employeur (fichier AEM ou PDF), les AER de France Travail et les feuillets du GUSO (PDF) les remplacent, sans rien reprendre deux fois.",
    "Une archive zip se dépose telle quelle.",
    "Après l'import, ce qu'aucune pièce ne porte vous est demandé, une fois.",
    "Un document qui ne se lit pas est dit et ne change rien au reste. Une fiche déjà remplie ne reçoit que ce qui lui manque.",
];

/// LA COMPAGNIE COMMENCE PAR L'IMPORT : elle est venue par « d'un logiciel precedent » (`compagnies::Venue`) et rien
/// n'en est encore repris (aucun contrat ni aucune paie importes, `engagement::importe`). La page s'ouvre alors sur le
/// guide (`routes::ouverture::etat`).
pub fn commencer_par_l_import(lu: &droit::contexte::LuDeLaCompagnie) -> socle::echec::R<bool> {
    // Un jour d'ajout qui ne se lit pas n'ouvre pas le guide, et n'empeche rien d'autre.
    Ok(socle::echec::de_cote(compagnie::installation::venue(&lu.racine))?.flatten() == Some(compagnie::installation::Venue::LogicielPrecedent)
        && engagement::importe::contrats_lus(lu)?.is_empty()
        && engagement::importe::paies_lues(lu)?.is_empty())
}
