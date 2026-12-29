//! LE CONTRAT ECRIT, quelle que soit sa nature : ce que la loi exige qu'il dise, et les valeurs qui le disent.
//!
//! Le contrat a duree determinee « est etabli par ecrit » avec ses mentions (code du travail L. 1242-12,
//! `atelier/reference/sources/code-du-travail/xml/L1242-12.xml`) ; tout salarie recoit par ecrit les informations
//! principales de sa relation de travail (L. 1221-5-1 ; leur liste, R. 1221-34 ; le renvoi aux textes, R. 1221-35 :
//! `xml/L1221-5-1.xml`, `xml/R1221-34.xml`, `xml/R1221-35.xml`) ; le contrat a temps partiel dit sa duree et sa
//! repartition (L. 3123-6, `xml/L3123-6.xml`). Chaque nature de `contrats-base.json` dit son modele de base et ses
//! mentions obligatoires, chacune par son marqueur (`contrat_ecrit`) : un modele -- la base ou un modele special de la
//! compagnie -- qui n'en cite pas une ne fait pas de contrat (le verificateur, `manques`).
//!
//! Ici, les valeurs propres au contrat d'un permanent (`marqueurs_au_mois` : son salaire au mois, sa duree du travail,
//! son motif et son terme), celles que tout contrat ecrit porte (`poser_les_mentions` : la categorie d'emploi, la
//! periode d'essai, les organismes, les mentions de renvoi, les clauses particulieres), et la liste des champs qu'un
//! modele peut citer (`champs_des_modeles`), que l'ecran montre a qui ecrit le sien.

use droit::fiche::Lue as _;

use crate::marqueurs::{ModeleLu, Valeurs};
use droit::marqueurs::Marqueur;

use crate::avenant::{de_devant, et, fait_le_brut, ligne_citee, minuscule_initiale, remuneration_hors_brut};
use socle::texte::chiffres_en_euros;
use droit::contexte::Contexte;
use droit::natures::{self, Nature, NatureDeContrat};
use engagement::calcul::Paie;
use engagement::Engagement;
use socle::echec::{erreur, Classe, R};
use socle::grandeurs::Montant;

/// Un texte de l'engagement, non vide (ses blancs ote).
fn texte(t: Option<&str>) -> Option<&str> {
    t.map(str::trim).filter(|s| !s.is_empty())
}

/// Ce que la saisie dit du contrat ecrit (`engagement::ContratEcrit`), non vide.
fn ecrit(eng: &Engagement, quoi: fn(&engagement::ContratEcrit) -> Option<&str>) -> Option<String> {
    texte(quoi(&eng.ecrit)).map(str::to_string)
}

/// La duree de la periode d'essai que la saisie dit, non nulle.
fn periode_essai(eng: &Engagement) -> Option<String> {
    let jours = eng.ecrit.periode_essai_jours.filter(|j| !j.nulle())?;
    Some(jours.jours_a_ecrire().to_string())
}

/// Qui le contrat nomme, pour un refus : les parties le posent toujours (`avenant::parties`).
fn qui(m: &Valeurs) -> R<String> {
    posee(m, Marqueur::SalarieNomComplet)
}

/// Une valeur que les parties ont posee (`avenant::parties`).
fn posee(m: &Valeurs, k: Marqueur) -> R<String> {
    m.get(&k).cloned().ok_or_else(|| socle::refus!("le contrat n'a pas de valeur {}", k))
}

/// Le lieu que le contrat de `eng` dira de lui-meme, a dire avant de valider la carte du mois ou il commence ; `None` quand
/// la carte le dit, ou que sa nature n'ecrit pas ce contrat-la.
pub fn lieu_a_dire(eng: &Engagement, nat: &Nature, mois: socle::mois::Mois) -> R<Option<droit::avis::Avis>> {
    if !nat.mensuelle() || nat.modele_contrat().is_none() || texte(Some(&eng.lieu)).is_some() || eng.contrat().debut().mois_civil() != mois {
        return Ok(None);
    }
    Ok(Some(droit::avis::Avis::info(
        droit::dit!("Son contrat dira qu'il travaille au siège. Si c'est ailleurs, remplissez « Lieu »."),
        &droit::avis::textes()?.lieu_dit_au_salarie,
    )))
}

/// Les valeurs du contrat d'un permanent, paye au mois, que les parties (`avenant::parties`) ne portent pas : le motif
/// et le terme d'un CDD, le lieu, la remuneration, sa periodicite, la duree du travail ; la remuneration, le brut et le
/// net sont ceux de la paie `paie` du mois.
pub fn marqueurs_au_mois(paie: &Paie, regles: &droit::catalogue::Regles, nat: &Nature, m: &mut Valeurs) -> R<()> {
    let eng = &paie.engagement;
    let nom = qui(m)?;
    let textes = droit::avis::textes()?;
    // LE TERME (L1242-12, 2°) : un contrat a duree determinee le dit ; un CDI n'en a pas.
    match eng.contrat().fin() {
        Some(f) => {
            m.insert(Marqueur::ContratFin, f.jj_mm_aaaa());
        }
        None if !nat.duree_indeterminee => {
            return Err(socle::refus!("Le contrat de {} ({}) n'a pas de date de fin : un contrat à durée déterminée dit son terme. Rien n'est écrit.", nom, nat.libelle)
                .selon(&textes.terme_d_un_cdd))
        }
        None => {}
    }
    // LE MOTIF (L1242-12, premier alinea) et, pour un remplacement, la personne remplacee (1°).
    if nat.motif_recours_exige() {
        let code = eng.motif_recours.ok_or_else(|| socle::refus!("Le contrat de {} ne dit pas son motif de recours. Choisissez-le dans l'engagement (Plus d'options › Motif de recours). Rien n'est écrit.", nom).selon(&textes.cdd_par_ecrit))?;
        let libelle = nat.libelle_motif_recours(code).ok_or_else(|| socle::refus!("Motif de recours {} inconnu pour un {}.", code, nat.libelle))?;
        m.insert(Marqueur::ContratMotif, minuscule_initiale(&libelle));
        if nat.motif_de_remplacement(code) {
            let qui_remplace = ecrit(eng, |c| c.personne_remplacee.as_deref()).ok_or_else(|| {
                socle::refus!("Le contrat de {} est conclu pour un remplacement et ne dit pas qui est remplacé. Écrivez-le dans l'engagement (Plus d'options › Personne remplacée). Rien n'est écrit.", nom).selon(&textes.personne_remplacee)
            })?;
            m.insert(Marqueur::ContratPersonneRemplacee, qui_remplace);
        }
    }
    // LE LIEU DE TRAVAIL (R1221-34, 2°) : celui que l'engagement dit ; case vide, le siege de l'employeur, ce que la carte
    // annonce avant d'etre validee (`lieu_a_dire`).
    let lieu = match texte(Some(&eng.lieu)) {
        Some(l) => format!("à {}", l),
        None => format!(
            "au siège de l'employeur, {}, {} {}",
            posee(m, Marqueur::EmployeurAdresse)?,
            posee(m, Marqueur::EmployeurCodePostal)?,
            posee(m, Marqueur::EmployeurCommune)?
        ),
    };
    m.insert(Marqueur::ContratLieu, lieu);
    // LA REMUNERATION ET SES COMPOSANTES (L1242-12, 7° ; R1221-34, 11°) : le salaire mensuel de base (le taux de la ligne
    // de salaire de base, pas son montant du mois, que le prorata d'une entree en cours de mois reduit), puis ce qui
    // s'y ajoute et fait le brut. Un mois coupe par un avenant a une ligne de salaire de base par periode, dans l'ordre
    // des jours : le contrat dit celui de la derniere, ses termes a partir de l'avenant.
    let mut morceaux = Vec::new();
    let mut base = None;
    let dite = engagement::au_contrat::RemunerationDuContrat::de(paie, regles);
    for l in dite.lignes.iter().filter(|l| fait_le_brut(l)) {
        if l.conges_pris {
            continue;
        }
        if l.salaire_de_base {
            // Le taux du salaire de base, le salaire du mois entier.
            base = Some(format!("un salaire mensuel brut de {}", l.paiement.taux().dit()));
        } else if l.montant > Montant::ZERO {
            morceaux.push(ligne_citee(l, regles));
        }
    }
    if let Some(b) = base {
        morceaux.insert(0, b);
    }
    if morceaux.is_empty() {
        return Err(socle::refus!("Le contrat de {} ne dit aucune rémunération : la paie de son premier mois n'a pas de salaire de base. Rien n'est écrit.", nom));
    }
    m.insert(Marqueur::RemunerationDetail, et(&morceaux));
    if let Some(h) = remuneration_hors_brut(&dite.lignes, regles) {
        m.insert(Marqueur::RemunerationHorsBrut, h);
    }
    m.insert(Marqueur::RemunerationBrut, chiffres_en_euros(dite.brut));
    m.insert(Marqueur::RemunerationNetEstime, chiffres_en_euros(paie.net_a_payer));
    // LA PERIODICITE DU PAIEMENT (R1221-34, 11°) : une fois par mois (L3242-1). Le moyen :
    // `droit::en_attente::PaiementAuContrat` ; une compagnie qui paie autrement l'ecrit dans son modele.
    let paiement = droit::regles::regles()?.en_attente.paiement_au_contrat.dit.fait(|c| match c {
        droit::en_attente::PaiementDuSalaire::ParVirement => "chaque mois, par virement",
    });
    m.insert(Marqueur::ContratPaiement, paiement.into());
    m.insert(Marqueur::SalarieCaseSignature, "Le salarié".into());
    if let Some(p) = eng.versement_dit()? {
        m.insert(Marqueur::ContratDatePaiement, p.jj_mm_aaaa());
    }
    // LA DUREE DU TRAVAIL (R1221-34, 12°) : la quotite du contrat, en heures par mois ; sans elle, celle que la DSN
    // declare (S21.G00.40.013, `quotite`). Sous la duree de reference, c'est un temps partiel, dont le contrat dit la
    // repartition (L3123-6, 1°).
    use socle::grandeurs::{Heures, NombreDeMois, Par, Semaines};
    let q = match eng.quotite_contrat {
        Some(q) => q,
        None => eng.quotite()?.heures("La durée du travail d'un contrat écrit")?,
    };
    let dites = socle::texte::virgule::<Par<Heures, NombreDeMois>>;
    // Le temps partiel comme la DSN le declare (S21.G00.40.014, `Engagement::modalite_temps_travail`) : la modalite
    // saisie, sinon une quotite sous la reference de l'entreprise, plafonnee a la duree legale ; sans reference, le temps
    // plein.
    let legale = nat.quotite_reference_defaut();
    let reference = match (eng.quotite_reference_saisie, legale) {
        (Some(r), Some(l)) => Some(r.min(l)),
        (r, l) => r.or(l),
    };
    let partiel = match eng.modalite_temps_travail_saisie {
        Some(m) => m == droit::natures::ModaliteDuTempsDeTravail::TempsPartiel,
        None => reference.is_some_and(|r| q < r),
    };
    let mut duree = format!("{} heures par mois", dites(q));
    if partiel {
        let plein = if let Some(r) = reference { format!(", pour {} à temps plein", dites(r)) } else { String::new() };
        let repartition = ecrit(eng, |c| c.repartition_horaire.as_deref()).ok_or_else(|| {
            socle::refus!(
                "Le contrat de {} est à temps partiel ({} heures par mois{}) et ne dit pas comment ses heures se répartissent. Écrivez-le dans l'engagement (Plus d'options › Répartition des horaires). Rien n'est écrit.",
                nom,
                dites(q),
                plein
            )
            .selon(&textes.contrat_a_temps_partiel)
        })?;
        duree = format!("{}, à temps partiel, réparties ainsi : {}", duree, repartition);
    } else if legale.is_some_and(|l| q.a_deux_decimales() == l) {
        let semaine = droit::mots::duree_legale()?;
        duree.push_str(&format!(", soit la durée légale de {} heures par semaine (article L. 3121-27 du code du travail)", socle::texte::virgule::<Par<Heures, Semaines>>(semaine)));
    }
    m.insert(Marqueur::ContratDureeTravail, duree);
    Ok(())
}

/// Un organisme que le contrat nomme : son nom, et son adresse quand la donnee la porte.
struct Organisme {
    nom: String,
    adresse: Option<String>,
}

impl Organisme {
    /// « Audiens Retraite, 74 rue Jean Bleuzen, 92177 Vanves Cedex ».
    fn nom_et_adresse(&self) -> Option<String> {
        self.adresse.as_ref().map(|a| format!("{}, {}", self.nom, a))
    }
}

/// Les organismes de la compagnie : ses versements et ses adhesions (`mur::organismes`), et la partie normative
/// livree (`organismes-base.json`), qui porte les adresses et les organismes que la branche nomme.
struct Organismes {
    compagnie: droit::organismes::Organismes,
    idcc: Option<droit::fiche::Idcc>,
}

impl Organismes {
    fn lire(ctx: &Contexte, ent: &droit::fiche::ChampsEntreprise) -> R<Organismes> {
        Ok(Organismes { compagnie: mur::organismes(ctx)?, idcc: ent.idcc.clone() })
    }

    /// L'organisme que paie le versement `v` : son nom, et l'adresse que la donnee livree lui donne.
    fn paye(v: &droit::organismes::Versement) -> Organisme {
        Organisme { nom: v.nom.to_string(), adresse: v.adresse.as_ref().map(ToString::to_string) }
    }

    /// La caisse de retraite complementaire : l'organisme a qui la compagnie verse la cotisation du regime unifie
    /// Agirc-Arrco (code 131 du bloc S21.G00.81, `organismes-base.json`).
    fn retraite(&self) -> Option<Organisme> {
        let v = self.compagnie.versements().into_iter().find(|v| v.codes81.iter().any(|c| *c == droit::code_cotisation::CodeCotisation81::AgircArrco.into()))?;
        Some(Organismes::paye(v))
    }

    /// L'organisme de l'adhesion `cle` (la prevoyance, la sante) : celui que la compagnie a enregistre, sinon celui que
    /// sa convention nomme pour ses permanents. `None` : ni l'un ni l'autre ne le disent.
    fn adhesion(&self, cle: &droit::organismes::CleDeContrat) -> Option<Organisme> {
        let enregistre = self.compagnie.adhesions_prevoyance.iter().find(|a| a.cle == *cle).map(|a| &a.delegataire);
        let nomme = || self.compagnie.base.permanents(self.idcc.as_ref()).zip(cle.role()).and_then(|(p, role)| p.de(role).organisme.as_ref());
        let organisme = droit::organismes::OrganismeDeLaDsn::Identifie(enregistre.or_else(nomme)?.clone());
        self.compagnie.base.versement(&organisme).map(Organismes::paye)
    }
}

/// Les valeurs que tout contrat ecrit porte, quelle que soit sa nature : la categorie d'emploi (R1221-34, 3°), le motif
/// d'un contrat d'usage, la periode d'essai (L1242-12, 6° ; R1221-34, 7°), les organismes de retraite complementaire et
/// de prevoyance (L1242-12, 8° ; R1221-34, 14°), les mentions de renvoi (R1221-34, 8° a 10° et 14°, que R1221-35 permet
/// de dire par un renvoi aux textes), et les clauses particulieres de l'engagement, s'il en dit (le modele les imprime
/// par un alinea `[si contrat.clauses_particulieres]`).
pub fn poser_les_mentions(ctx: &Contexte, ent: &droit::fiche::ChampsEntreprise, sal: &droit::fiche::ChampsSalarie, eng: &Engagement, nat: &Nature, m: &mut Valeurs) -> R<()> {
    let nom = qui(m)?;
    let textes = droit::avis::textes()?;
    // LA CATEGORIE D'EMPLOI : le classement conventionnel (S21.G00.40.002), sinon le statut cadre ou non cadre de la
    // retraite complementaire (S21.G00.40.003), sinon le statut du spectacle (artiste, technicien).
    let categorie = match sal.statut_conventionnel.dite().map(|c| natures::categorie_d_emploi(*c, sal.statut.dite().copied())).transpose()?.flatten() {
        Some(c) => c,
        None => match sal.statut_categoriel_rc.dite() {
            Some(droit::fiche::StatutCategorielRc::Cadre | droit::fiche::StatutCategorielRc::Extension) => "cadre".to_string(),
            Some(droit::fiche::StatutCategorielRc::NonCadre) => "non cadre".to_string(),
            None => sal.statut.code().map(str::to_string).ok_or_else(|| {
                socle::refus!("La fiche de {} ne dit pas sa catégorie d'emploi, que le contrat écrit porte. Choisissez son métier dans la liste, ou saisissez son classement conventionnel sur sa fiche ({}). Rien n'est écrit.", nom, droit::page!(Salaries)).selon(&textes.emploi_dit_au_salarie)
            })?,
        },
    };
    m.insert(Marqueur::SalarieCategorie, categorie);
    // LES PHRASES DE RENVOI de la nature (R. 1221-35) : une nature sans contrat ecrit n'en fait pas.
    let phrases = nat.phrases().ok_or_else(|| socle::refus!("La nature {} n'a pas de contrat écrit.", nat.libelle))?;
    if let Some(motif) = &phrases.motif {
        m.insert(Marqueur::ContratMotif, motif.texte.clone());
    }
    m.insert(
        Marqueur::ContratPeriodeEssai,
        match periode_essai(eng) {
            Some(j) => format!("{} jour{}", j, if j == "1" { "" } else { "s" }),
            None => "aucune".into(),
        },
    );
    // LES ORGANISMES : le nom ET l'adresse (L1242-12, 8°) ; une adresse que la donnee ne porte pas ne se devine pas.
    let org = Organismes::lire(ctx, ent)?;
    let retraite = org.retraite().ok_or_else(|| socle::echec::refus_avec(format!(socle::du_logiciel!("Le contrat de {} nomme sa caisse de retraite complémentaire, et la table livrée des versements n'en nomme aucune. Rien n'est écrit."), nom), socle::echec::Lieu { fichier: Some(droit::organismes::BASE), cle: Some("131".into()), ..Default::default() }))?;
    let manque_adresse = |o: &Organisme| socle::refus!("Le contrat de {} donne le nom et l'adresse de {}, et cette adresse n'est pas connue du logiciel. Rien n'est écrit.", nom, o.nom).selon(&textes.caisses_dites_au_contrat);
    m.insert(Marqueur::OrganismesRetraite, retraite.nom_et_adresse().ok_or_else(|| manque_adresse(&retraite))?);
    use droit::organismes::{INTERBRANCHE, PREVOYANCE_PERMANENTS, SANTE_PERMANENTS};
    // L'INTERMITTENT n'est affilie par son contrat qu'a la prevoyance de l'accord interbranche : la Garantie Sante
    // Intermittents, il choisit d'y souscrire, et le Fonds collectif du spectacle pour la sante l'aide a la payer
    // (`reference/sources/accord-interbranche-prevoyance-intermittents/LISEZ-MOI.md`, avenant 8) ; TSINTERMITTENTS est sa
    // sante au travail (Thalie Sante, `organismes-base.json`), pas des frais de sante.
    let (cle_prevoyance, cle_sante) = if nat.permanent() { (&PREVOYANCE_PERMANENTS, Some(&SANTE_PERMANENTS)) } else { (&INTERBRANCHE, None) };
    let prevoyance = org.adhesion(cle_prevoyance);
    m.insert(
        Marqueur::OrganismesPrevoyance,
        match &prevoyance {
            Some(p) => p.nom_et_adresse().ok_or_else(|| manque_adresse(p))?,
            None => "aucun".into(),
        },
    );
    m.insert(Marqueur::MentionsFormation, phrases.formation.texte.clone());
    m.insert(Marqueur::MentionsRupture, phrases.rupture.texte.clone());
    let conges = phrases.conges.texte.clone();
    let conges = if conges.contains("{congesspectacles}") { conges.replace("{congesspectacles}", &crate::conges_spectacles::adherent(ent)?) } else { conges };
    m.insert(Marqueur::MentionsConges, conges);
    // LES REGIMES OBLIGATOIRES ET LA PROTECTION SOCIALE COMPLEMENTAIRE (R1221-34, 14°) : le regime de base que la nature
    // declare (S21.G00.40.018, 200 : le regime general), la retraite complementaire, et les contrats collectifs.
    const REGIME_DE_BASE: natures::RubriqueDeLaNorme = natures::RubriqueDeLaNorme::du_moteur("S21.G00.40.018");
    let regime = match nat.code(REGIME_DE_BASE).as_deref() {
        Some("200") => "Le salarié est affilié au régime général de la sécurité sociale".to_string(),
        Some(autre) => return Err(socle::refus!("Le contrat de {} : le régime de base {} de la nature {} n'a pas de libellé pour le contrat écrit.", nom, autre, nat.libelle)),
        None => return Err(socle::refus!("Le contrat de {} : la nature {} ne dit pas son régime de base (S21.G00.40.018).", nom, nat.libelle)),
    };
    let aupres = |nom: &str| format!("auprès {}{}", de_devant(nom), nom);
    let mut protection = format!("{} ; sa retraite complémentaire est celle du régime Agirc-Arrco, {}", regime, aupres(&retraite.nom));
    let sante = cle_sante.and_then(|c| org.adhesion(c));
    let collectifs: Vec<String> = match (&prevoyance, &sante) {
        (Some(p), Some(s)) if p.nom == s.nom => vec![format!("de prévoyance et de frais de santé {}", aupres(&p.nom))],
        _ => [prevoyance.as_ref().map(|p| format!("de prévoyance {}", aupres(&p.nom))), sante.as_ref().map(|s| format!("de frais de santé {}", aupres(&s.nom)))].into_iter().flatten().collect(),
    };
    if !collectifs.is_empty() {
        protection.push_str(&format!(". Il bénéficie des garanties collectives {}, prévues par la convention collective", et(&collectifs)));
    }
    protection.push('.');
    m.insert(Marqueur::MentionsProtectionSociale, protection);
    if let Some(c) = ecrit(eng, |c| c.clauses_particulieres.as_deref()) {
        m.insert(Marqueur::ContratClausesParticulieres, c);
    }
    Ok(())
}

/// UN MODELE DE CONTRAT TEL QU'IL SERT A UN CONTRAT : comment une phrase le nomme (« le modèle de base « … » », « le
/// modèle « Tournée » »), s'il est la base de sa nature, son texte lu, et celui de son avenant.
#[derive(Debug, Clone)]
pub struct ModeleDuContrat {
    pub nom: String,
    pub base: bool,
    pub lu: ModeleLu,
    pub avenant: ModeleLu,
}

/// La phrase de L. 1221-3 que le verificateur rappelle : il ne detecte aucune langue, il dit la regle
/// (`atelier/reference/sources/legifrance-versions-datees/legifrance-ct-L1221-3-20080501.txt`).
pub fn en_francais() -> R<droit::avis::Avis> {
    Ok(droit::avis::Avis::info(
        droit::dit!("Un contrat de travail s'écrit en français : une traduction s'y ajoute, elle ne le remplace pas."),
        &droit::avis::textes()?.contrat_en_francais,
    ))
}

/// Les valeurs qui peuvent etre vides : un modele ne les cite que dans un alinea qui commence par `[si ce.marqueur]`.
const PEUVENT_ETRE_VIDES: [Marqueur; 6] = [Marqueur::SpectacleNumeroObjet, Marqueur::SpectaclePremiere, Marqueur::RemunerationPeriode, Marqueur::RemunerationHorsBrut, Marqueur::ContratPersonneRemplacee, Marqueur::ContratClausesParticulieres];

/// LE VERIFICATEUR D'UN MODELE DE CONTRAT, paragraphe par paragraphe : sa grammaire ; dans chaque article (et le
/// preambule, le titre, les signatures), chaque champ cite connu du logiciel et permis a un contrat, chaque condition
/// `[si …]` sur un champ connu, chaque valeur qui peut etre vide dans un alinea conditionne par elle ; puis chaque mention
/// que la loi exige de sa nature (`contrat_ecrit.mentions`) citee dans un alinea qui s'ecrit (sans condition, ou
/// conditionne par elle-meme), et de meme les clauses particulieres de l'engagement (`CLAUSES_EXIGEES`). Une mention
/// `si_dite` (la personne remplacee, les clauses) n'est due que si sa valeur est dite :
/// `valeurs` celles d'un contrat ; `None`, un modele qu'on ecrit, ou chacune se demande comme si elle l'etait. Rend les
/// manques, chacun une phrase qui nomme le paragraphe ou la donnee ; vide : le modele est bon.
pub fn manques(nat: &Nature, texte: &str, valeurs: Option<&Valeurs>) -> R<Vec<String>> {
    let m = match fabrique_pdf::modele::lire_modele(texte, "le modèle") {
        Ok(m) => m,
        Err(r) => return Ok(vec![format!("Ce modèle ne se lit pas : {}.", r.phrase)]),
    };
    let (mut dits, ecrits) = champs_cites(&m, &crate::marqueurs::DU_REMPLACEMENT, &[]);
    for exigee in nat.mentions_obligatoires().into_iter().flatten() {
        let cle = exigee.marqueur;
        let due = !exigee.si_dite || valeurs.is_none_or(|v| v.get(&cle).is_some_and(|x| !x.trim().is_empty()));
        if due && !ecrits.iter().any(|(x, c)| *x == cle && c.is_none_or(|c| c == cle)) {
            let textes = exigee.mention.source.sources().into_iter().map(droit::source::Source::nom_a_lire).collect::<Vec<_>>().join(", ");
            dits.push(format!("Il manque {}, que la loi exige d'un {} : {} ({}).", ce_qu_il_imprime(cle)?, nat.nom_du_contrat(), exigee.mention.texte, textes));
        }
    }
    // Les clauses de l'engagement, exigees de tout modele comme une mention due si elle est dite.
    let cle = Marqueur::ContratClausesParticulieres;
    let dites = valeurs.is_none_or(|v| v.get(&cle).is_some_and(|x| !x.trim().is_empty()));
    if dites && !ecrits.iter().any(|(x, c)| *x == cle && c.is_none_or(|c| c == cle)) {
        dits.push(format!("Il manque les clauses particulières de l'engagement : {}.", CLAUSES_EXIGEES));
    }
    Ok(dits)
}

/// Ce qu'imprime le champ `cle`, en mots (`CHAMPS`) : un manque le nomme ainsi, comme la liste des champs le montre.
fn ce_qu_il_imprime(cle: Marqueur) -> R<&'static str> {
    CHAMPS.iter().find(|c| c.cle == cle).map(|c| c.quoi).ok_or_else(|| socle::refus!("Une mention que la loi exige n'est pas un champ des modèles ({}).", cle.nom()))
}

/// Pourquoi tout modele de contrat cite les clauses particulieres de l'engagement : un choix de l'editeur (une seule
/// facon de personnaliser un contrat), pas un texte de loi. Elles ne s'impriment que par lui ; un modele qui ne le
/// citerait pas les tairait sans le dire.
const CLAUSES_EXIGEES: &str = "les clauses particulières qu'un engagement dit ne s'impriment que par lui, dans un alinéa [si contrat.clauses_particulieres] ; un modèle qui ne le cite pas les perdrait sans le dire";

/// LES CHAMPS QU'UN MODELE CITE, lieu par lieu (le titre, le preambule, la phrase d'annulation, le bloc de modification,
/// chaque article, les signatures) : les manques de grammaire des champs (un champ inconnu, ou que ce modele ne porte
/// pas ; une condition sur un champ inconnu ; une valeur qui peut etre vide hors de son alinea `[si …]`), et chaque champ
/// cite avec la condition de son alinea. Un contrat porte les champs de `CHAMPS` ; `annulation` : ceux que sa phrase
/// d'annulation ajoute ; `partout` : ceux qu'un avenant ajoute.
fn champs_cites(m: &fabrique_pdf::modele::Modele, annulation: &[Marqueur], partout: &[Marqueur]) -> (Vec<String>, Vec<(Marqueur, Option<Marqueur>)>) {
    let permis = |c: &Marqueur| CHAMPS.iter().any(|x| x.cle == *c) || partout.contains(c);
    let mut lieux: Vec<(String, &[String], &[Marqueur])> = vec![
        ("le titre".into(), m.titre.as_slice(), &[]),
        ("le sous-titre".into(), m.soustitre.as_slice(), &[]),
        ("le préambule".into(), &m.preambule, &[]),
        ("la phrase d'annulation".into(), &m.annule, annulation),
        ("le bloc de modification".into(), &m.modification, &[]),
    ];
    for (n, (titre, alineas)) in m.articles.iter().enumerate() {
        lieux.push((format!("l'article {} « {} »", n + 1, titre), alineas, &[]));
    }
    lieux.push(("les signatures".into(), &m.signatures, &[]));
    let (mut dits, mut ecrits) = (Vec::new(), Vec::new());
    for (ou, alineas, en_plus) in &lieux {
        for a in alineas.iter() {
            let (condition, corps) = match fabrique_pdf::modele::condition(a) {
                Some((c, t)) => match Marqueur::lire(c).filter(|x| permis(x)) {
                    Some(x) => (Some(x), t),
                    None => {
                        dits.push(format!("Dans {}, la condition [si {}] ne nomme pas un champ du logiciel.", ou, c));
                        continue;
                    }
                },
                None => (None, a.as_str()),
            };
            for cite in crate::marqueurs::cites(corps) {
                match cite {
                    Ok(x) if permis(&x) || en_plus.contains(&x) => {
                        if PEUVENT_ETRE_VIDES.contains(&x) && condition != Some(x) {
                            dits.push(format!("Dans {}, {} peut être vide : l'écrire dans un alinéa qui commence par [si {}].", ou, x, x.nom()));
                        }
                        ecrits.push((x, condition));
                    }
                    Ok(x) => dits.push(format!("Dans {}, {} n'est pas un champ de ce modèle.", ou, x)),
                    Err(inconnu) => dits.push(format!("Dans {}, {{{{{}}}}} n'est pas un champ du logiciel : le corriger d'après la liste des champs, ou l'écrire en texte.", ou, inconnu)),
                }
            }
        }
    }
    (dits, ecrits)
}

/// LE VERIFICATEUR D'UN MODELE D'AVENANT, le meme que celui du contrat (`champs_cites`), ses champs en plus
/// (`CHAMPS_DE_L_AVENANT`) : il a un bloc MODIFICATION:, qui dit ce qui change (R. 1221-40 pour un permanent :
/// `atelier/reference/sources/code-du-travail/xml/R1221-40.xml`), et ce bloc porte `modification.phrase`, seul a s'ecrire
/// pour ce qu'aucun article cite ne dit (`crate::avenant::dit_par_un_article`). Rend les manques ; vide : le modele est
/// bon.
pub fn manques_de_l_avenant(texte: &str) -> Vec<String> {
    let m = match fabrique_pdf::modele::lire_modele(texte, "le modèle d'avenant") {
        Ok(m) => m,
        Err(r) => return vec![format!("Ce modèle d'avenant ne se lit pas : {}.", r.phrase)],
    };
    let (mut dits, _) = champs_cites(&m, &crate::marqueurs::DU_REMPLACEMENT, &CHAMPS_DE_L_AVENANT.map(|c| c.cle));
    if m.modification.is_empty() {
        dits.push("L'avenant n'a pas de bloc MODIFICATION: : c'est lui qui dit, article par article, ce qui change.".into());
    } else if !m.modification.iter().any(|b| crate::marqueurs::cites(b).contains(&Ok(Marqueur::ModificationPhrase))) {
        dits.push(format!("Le bloc de modification de l'avenant ne cite pas {} : ce qu'aucun article du contrat ne dit s'y écrit en clair.", Marqueur::ModificationPhrase));
    }
    dits
}

/// LE MODELE `m` FAIT-IL CE CONTRAT ? (`manques`, avec ses valeurs). Le refus, `ModeleIncomplet`, dit chaque manque et
/// quoi faire.
pub fn refuser_un_modele_incomplet(m: &ModeleDuContrat, nat: &Nature, valeurs: &Valeurs) -> R<()> {
    let dits = manques(nat, &m.lu.texte, Some(valeurs)).map_err(|e| e.reclasser(Classe::ModeleIncomplet))?;
    if dits.is_empty() {
        return Ok(());
    }
    let phrase = |quoi_faire: &str| format!("{} ne fait pas ce contrat : {} {} Rien n'est écrit.", m.nom, dits.join(" "), quoi_faire);
    Err(if m.base {
        erreur(Classe::ModeleIncomplet, phrase("C'est un défaut du logiciel : le signaler."))
    } else {
        droit::fiche::CaseARemplir::page(droit::page::PageDeLaConfiguration::ModelesContrat)
            .refus(Classe::ModeleIncomplet, phrase("Corriger ce modèle, ou choisir un autre modèle pour ce contrat."))
    })
}

const TOUS: &[NatureDeContrat] = &[NatureDeContrat::CdduSpectacle, NatureDeContrat::Cdi, NatureDeContrat::Cdd];
const CDDU: &[NatureDeContrat] = &[NatureDeContrat::CdduSpectacle];
const CDD: &[NatureDeContrat] = &[NatureDeContrat::Cdd];
const AU_TERME: &[NatureDeContrat] = &[NatureDeContrat::CdduSpectacle, NatureDeContrat::Cdd];
const PERMANENTS: &[NatureDeContrat] = &[NatureDeContrat::Cdd, NatureDeContrat::Cdi];

/// UN CHAMP QU'UN MODELE PEUT CITER : son marqueur, ce dont il parle (`groupe`), le nom court sous lequel l'ecran le montre
/// (au choix, et dans le texte), ce qu'il imprime en toutes lettres (`quoi`), et les natures ou il vaut.
pub struct ChampCitable {
    pub cle: Marqueur,
    pub groupe: &'static str,
    pub nom: &'static str,
    pub quoi: &'static str,
    pub natures: &'static [NatureDeContrat],
}

const fn champ(cle: Marqueur, groupe: &'static str, nom: &'static str, quoi: &'static str, natures: &'static [NatureDeContrat]) -> ChampCitable {
    ChampCitable { cle, groupe, nom, quoi, natures }
}

/// LES CHAMPS D'UN MODELE DE CONTRAT : ce que l'ecran offre a qui ecrit le modele de sa compagnie.
pub const CHAMPS: &[ChampCitable] = &[
    champ(Marqueur::EmployeurRaisonSociale, "La compagnie", "raison sociale de la compagnie", "la raison sociale de la compagnie", TOUS),
    champ(Marqueur::EmployeurAdresse, "La compagnie", "rue de la compagnie", "l'adresse de la compagnie (la rue)", TOUS),
    champ(Marqueur::EmployeurCodePostal, "La compagnie", "code postal de la compagnie", "le code postal de la compagnie", TOUS),
    champ(Marqueur::EmployeurCommune, "La compagnie", "commune de la compagnie", "la commune de la compagnie", TOUS),
    champ(Marqueur::EmployeurSiret, "La compagnie", "SIRET de la compagnie", "le SIRET de la compagnie", TOUS),
    champ(Marqueur::EmployeurNaf, "La compagnie", "code APE de la compagnie", "le code APE de la compagnie", TOUS),
    champ(Marqueur::EmployeurLicence, "La compagnie", "licence de la compagnie", "la licence d'entrepreneur de spectacles de la compagnie", CDDU),
    champ(Marqueur::EmployeurIdcc, "La compagnie", "numéro de la convention", "le numéro (IDCC) de la convention collective de la compagnie", TOUS),
    champ(Marqueur::EmployeurConvention, "La compagnie", "convention collective", "l'intitulé de la convention collective de la compagnie", TOUS),
    champ(Marqueur::EmployeurCongesspectacles, "La compagnie", "numéro aux Congés Spectacles", "le numéro d'adhérent de la compagnie aux Congés Spectacles", CDDU),
    champ(Marqueur::EmployeurSignataire, "La compagnie", "nom du signataire", "le prénom et le nom de qui signe pour la compagnie", TOUS),
    champ(Marqueur::EmployeurSignataireFonction, "La compagnie", "fonction du signataire", "la fonction de qui signe pour la compagnie", TOUS),
    champ(Marqueur::EmployeurQualiteDe, "La compagnie", "« de » ou « d' » avant la fonction", "« d' » ou « de », à écrire juste avant la fonction de qui signe (« en qualité d'administratrice »)", TOUS),
    champ(Marqueur::SalarieNomComplet, "Le salarié", "prénom et nom du salarié", "le prénom et le nom du salarié", TOUS),
    champ(Marqueur::SalarieNom, "Le salarié", "nom du salarié", "le nom du salarié", TOUS),
    champ(Marqueur::SalariePrenom, "Le salarié", "prénom du salarié", "le prénom du salarié", TOUS),
    champ(Marqueur::SalarieDateNaissance, "Le salarié", "date de naissance du salarié", "la date de naissance du salarié", TOUS),
    champ(Marqueur::SalarieLieuNaissance, "Le salarié", "lieu de naissance du salarié", "le lieu de naissance du salarié", TOUS),
    champ(Marqueur::SalarieAdresse, "Le salarié", "rue du salarié", "l'adresse du salarié (la rue)", TOUS),
    champ(Marqueur::SalarieCodePostal, "Le salarié", "code postal du salarié", "le code postal du salarié", TOUS),
    champ(Marqueur::SalarieCommune, "Le salarié", "commune du salarié", "la commune du salarié", TOUS),
    champ(Marqueur::SalarieNir, "Le salarié", "numéro de sécurité sociale du salarié", "le numéro de sécurité sociale du salarié", TOUS),
    champ(Marqueur::SalarieEmploi, "Le salarié", "emploi du salarié", "l'emploi du salarié (le métier de l'engagement)", TOUS),
    champ(Marqueur::SalarieQualiteDe, "Le salarié", "« de » ou « d' » avant l'emploi", "« d' » ou « de », à écrire juste avant l'emploi du salarié (« en qualité d'actrice »)", TOUS),
    champ(Marqueur::SalarieAccord, "Le salarié", "« e » pour une salariée", "e pour une salariée", TOUS),
    champ(Marqueur::SalarieCategorie, "Le salarié", "catégorie d'emploi", "la catégorie d'emploi du salarié (son classement dans la convention)", TOUS),
    champ(Marqueur::ContratNumero, "Le contrat", "numéro du contrat", "le numéro du contrat", TOUS),
    champ(Marqueur::ContratDebut, "Le contrat", "date d'embauche", "la date d'embauche", TOUS),
    champ(Marqueur::ContratFin, "Le contrat", "date de fin", "la date du terme", AU_TERME),
    champ(Marqueur::ContratMotif, "Le contrat", "motif du contrat", "le motif du contrat à durée déterminée", AU_TERME),
    champ(Marqueur::ContratPersonneRemplacee, "Le contrat", "personne remplacée", "le nom et la qualification de la personne remplacée, pour un remplacement ; vide sinon", CDD),
    champ(Marqueur::ContratDatesTravail, "Le contrat", "dates de travail", "les dates de travail, et le lieu de chacune", CDDU),
    champ(Marqueur::ContratLieu, "Le contrat", "lieu de travail", "le lieu de travail", TOUS),
    champ(Marqueur::ContratDatePaiement, "Le contrat", "date du paiement", "la date du paiement", TOUS),
    champ(Marqueur::ContratPaiement, "Le contrat", "mode de paiement", "la périodicité et le mode de paiement", PERMANENTS),
    champ(Marqueur::ContratDureeTravail, "Le contrat", "durée du travail", "la durée du travail (et, à temps partiel, sa répartition)", PERMANENTS),
    champ(Marqueur::ContratPeriodeEssai, "Le contrat", "période d'essai", "la durée de la période d'essai, ou « aucune »", TOUS),
    champ(Marqueur::ContratClausesParticulieres, "Le contrat", "clauses particulières", "les clauses particulières que l'engagement dit ; vide sinon", TOUS),
    champ(Marqueur::RemunerationDetail, "La rémunération", "détail de la rémunération", "la rémunération et ses composantes", TOUS),
    champ(Marqueur::RemunerationHorsBrut, "La rémunération", "versé en plus du brut", "ce qui est versé en plus du brut (défraiements) ; vide sans eux", TOUS),
    champ(Marqueur::RemunerationBrut, "La rémunération", "brut du premier mois", "le brut du (premier) mois", TOUS),
    champ(Marqueur::RemunerationNetEstime, "La rémunération", "net estimé du premier mois", "le net à payer estimé du (premier) mois", TOUS),
    champ(Marqueur::RemunerationPeriode, "La rémunération", "mois payé", "« le mois de … » quand le contrat se poursuit après le mois ; vide sinon", CDDU),
    champ(Marqueur::RemunerationCachets, "La rémunération", "nombre de cachets", "le nombre de cachets", CDDU),
    champ(Marqueur::RemunerationTauxCachet, "La rémunération", "montant du cachet", "le taux du cachet, quand le contrat paie des cachets", CDDU),
    champ(Marqueur::SpectacleTitre, "Le spectacle", "titre du spectacle", "le titre du spectacle", CDDU),
    champ(Marqueur::SpectacleNumeroObjet, "Le spectacle", "numéro d'objet", "le numéro d'objet France Travail du spectacle ; vide sans numéro", CDDU),
    champ(Marqueur::SpectaclePremiere, "Le spectacle", "date de la première", "la date de la première représentation prévue du spectacle, quand le contrat n'a que des répétitions et que le spectacle n'a pas encore été joué ; vide sinon", CDDU),
    champ(Marqueur::OrganismesRetraite, "Les organismes", "caisse de retraite complémentaire", "le nom et l'adresse de la caisse de retraite complémentaire", TOUS),
    champ(Marqueur::OrganismesPrevoyance, "Les organismes", "organisme de prévoyance", "le nom et l'adresse de l'organisme de prévoyance, ou « aucun »", TOUS),
    champ(Marqueur::MentionsFormation, "Ce que dit la loi", "droit à la formation", "le droit à la formation (un renvoi au code du travail)", TOUS),
    champ(Marqueur::MentionsConges, "Ce que dit la loi", "congés payés", "les congés payés", TOUS),
    champ(Marqueur::MentionsRupture, "Ce que dit la loi", "fin du contrat", "comment le contrat prend fin", TOUS),
    champ(Marqueur::MentionsProtectionSociale, "Ce que dit la loi", "protection sociale", "les régimes obligatoires et la protection sociale complémentaire", TOUS),
];

/// Ce que l'avenant ajoute aux champs du contrat, et ce que chacun imprime : les siens, et ceux de chaque modification
/// (le bloc MODIFICATION: se repete pour chacune).
pub const CHAMPS_DE_L_AVENANT: [ChampCitable; 10] = [
    champ(Marqueur::AvenantNumero, "L'avenant", "numéro de l'avenant", "le numéro de l'avenant (1, 2… par contrat)", TOUS),
    champ(Marqueur::AvenantDateContrat, "L'avenant", "date du contrat modifié", "le jour où le contrat modifié a été signé", TOUS),
    champ(Marqueur::AvenantReference, "L'avenant", "référence du contrat modifié", "le contrat modifié : « n° … du … », ou « commencé le … » s'il a été signé ailleurs", TOUS),
    champ(Marqueur::AvenantEffet, "L'avenant", "date d'effet de l'avenant", "la date d'effet de l'avenant", TOUS),
    champ(Marqueur::AvenantDate, "L'avenant", "date de l'avenant", "le jour où l'avenant est établi", TOUS),
    champ(Marqueur::ModificationNumero, "Ce qui change", "numéro de l'article modifié", "le numéro de l'article modifié", TOUS),
    champ(Marqueur::ModificationArticle, "Ce qui change", "titre de l'article modifié", "le titre de l'article modifié", TOUS),
    champ(Marqueur::ModificationAvant, "Ce qui change", "texte d'avant", "un alinéa du contrat signé, tel qu'il s'y lit", TOUS),
    champ(Marqueur::ModificationApres, "Ce qui change", "texte à jour", "le même alinéa, à jour", TOUS),
    champ(Marqueur::ModificationPhrase, "Ce qui change", "ce qui change", "ce qui change en clair, quand aucun article cité ne le dit", TOUS),
];

/// Les champs qu'un modele de cette nature peut citer ; un avenant (`avenant`), les memes et les siens.
pub fn champs_des_modeles(nat: &Nature, avenant: bool) -> Vec<ChampDeModele> {
    CHAMPS
        .iter()
        .filter(|c| c.natures.contains(&nat.cle))
        .chain(CHAMPS_DE_L_AVENANT.iter().filter(|_| avenant))
        .map(|c| ChampDeModele { marqueur: c.cle.to_string(), condition: c.cle.nom(), groupe: c.groupe, nom: c.nom, quoi: c.quoi })
        .collect()
}

/// Un champ qu'un modele peut citer : son marqueur, son nom tel qu'une condition d'alinea l'ecrit (`[si nom]`,
/// `fabrique_pdf::modele::condition`), ce dont il parle, son nom court et ce qu'il imprime.
#[derive(Debug, Clone)]
pub struct ChampDeModele {
    pub marqueur: String,
    pub condition: &'static str,
    pub groupe: &'static str,
    pub nom: &'static str,
    pub quoi: &'static str,
}

/// LE TITRE QUE PORTE UN CONTRAT OU UN AVENANT QUE PUPPETPAIE FABRIQUE : celui du modele de base de sa nature (`TITRE:`
/// du fichier livre que nomme `contrat_ecrit` de `contrats-base.json`), que le PDF garde dans ses proprietes
/// (`fabrique_pdf::modele::texte_brut` : le titre du fichier). Un modele special le garde aussi : il ne s'ecrit que
/// paragraphe par paragraphe (`routes::modeles_contrat`). Chaque marqueur y tient la place d'un texte non vide (le
/// numero d'un avenant) ; le reste se lit tel quel, sans son gras.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitreDeContrat {
    /// Les textes fixes du titre, un de plus que ses marqueurs : ce qui precede le premier, ce qui separe deux marqueurs,
    /// ce qui suit le dernier.
    textes: Vec<String>,
}

impl TitreDeContrat {
    fn du_modele(titre: &str) -> TitreDeContrat {
        let mut textes = Vec::new();
        let (mut i, mut depuis) = (0, 0);
        while let Some(k) = titre[i..].find("{{") {
            let a = i + k;
            match fabrique_pdf::modele::marqueur_en(titre, a) {
                Some((_, fin)) => {
                    textes.push(titre[depuis..a].replace("**", ""));
                    (i, depuis) = (fin, fin);
                }
                None => i = a + 2,
            }
        }
        textes.push(titre[depuis..].replace("**", ""));
        TitreDeContrat { textes }
    }

    /// Le titre `titre` d'un PDF est-il celui-ci, chaque marqueur tenu par un texte non vide ?
    pub fn est(&self, titre: &str) -> bool {
        let Some((premier, suite)) = self.textes.split_first() else { return false };
        let Some(mut reste) = titre.strip_prefix(premier.as_str()) else { return false };
        for (n, t) in suite.iter().enumerate() {
            let dernier = n + 1 == suite.len();
            // Le marqueur tient au moins un caractere : le texte qui le suit se cherche apres lui.
            let Some(c) = reste.chars().next() else { return false };
            let apres = &reste[c.len_utf8()..];
            let trouve = if dernier { apres.ends_with(t.as_str()).then(|| apres.len() - t.len()) } else { apres.find(t.as_str()) };
            let Some(p) = trouve else { return false };
            reste = &apres[p + t.len()..];
        }
        reste.is_empty()
    }
}

/// Les titres des contrats et des avenants que PuppetPaie fabrique : ceux des modeles de base de chaque nature qui a un
/// contrat ecrit. Un modele livre qui ne se lit pas, ou sans titre, se refuse : c'est un defaut du logiciel.
pub fn titres_des_contrats() -> R<Vec<TitreDeContrat>> {
    let mut titres: Vec<TitreDeContrat> = Vec::new();
    for nat in natures::natures()?.iter() {
        for nom in [nat.modele_contrat(), nat.modele_avenant()].into_iter().flatten() {
            let chemin = disque::fichiers::dossier_du_code().join("modeles").join(&nom);
            let lu = ModeleLu::du_fichier(&chemin)?.decoupe(&nom.to_string())?;
            let titre = lu.titre.ok_or_else(|| erreur(Classe::Illisible, format!(socle::du_logiciel!("Le modèle livré {} n'a pas de titre (TITRE:)."), nom)))?;
            let t = TitreDeContrat::du_modele(&titre);
            if !titres.contains(&t) {
                titres.push(t);
            }
        }
    }
    Ok(titres)
}
