//! Les etats du personnel et du controle : la liste des contrats, le registre
//! unique du personnel (L1221-13, D1221-23), le fichier du personnel, le journal des declarations.
//!
//! Le registre et le fichier du personnel SONT des fichiers du personnel : ils portent le NIR, la date de
//! naissance et l'adresse, et l'avertissement le dit.

use droit::fiche::Lue as _;
use std::collections::BTreeSet;

use droit::contexte::Contexte;
use droit::detail;
use socle::echec::Classe;
use socle::date::Jour;
use socle::mois::Mois;
use crate::etats_paie::{finir, titre_spectacle, Demande, Lecture, Periode};
use crate::plan_comptable::EtatDExport;
use socle::grandeurs::Brut;
use crate::tableaux_export::{au_rang, jj, qui, refus, section_du_mois, sections_de, colonne as C, Ligne, RangDansLEtat, Section, SourcesDeLEtat, Tableau, R};

// ============================================================ 13. les contrats

/// Un contrat par mois de paie, vu des etats du personnel.
struct ContratMois {
    mois: Mois,
    cle: droit::contexte::IdSalarie,
    fiche: droit::fiche::ChampsSalarie,
    salarie: String,
    /// Le numero du contrat, quand il est ecrit (un mois produit l'a fige).
    contrat: Option<engagement::numeros::NumeroContrat>,
    libelle_nature: String,
    /// Une convention de stage : le registre l'inscrit dans sa partie des stagiaires.
    stage: bool,
    emploi: Option<String>,
    spectacle: Option<String>,
    objet: Option<droit::fiche::NumeroObjetSpectacle>,
    debut: Jour,
    /// La fin du contrat, sinon son dernier jour travaille.
    fin: Option<Jour>,
    brut: Option<Brut>,
}

/// Chaque contrat de la periode, une ligne par mois de paie, lu dans les paies du mois (`Lecture::paies` : la paie
/// ecrite d'un engagement valide, ou celle que l'import a lue). Un contrat se date par sa periode : l'ecart que la DSN
/// d'un mois porte d'un mois d'avant (`engagement::etats::EcartDeclare`) n'en fait pas un contrat de ce mois-la.
fn contrats_de(p: &Periode, lecture: &mut Lecture) -> R<Vec<ContratMois>> {
    let mut out = Vec::new();
    for m in p.mois.clone() {
        for paie in lecture.paies(m)?.iter().filter(|p| p.ecart().is_none()) {
            let e = paie.engagement();
            let s = paie.salarie();
            let nat = e.nat().map_err(|x| x.reclasser(Classe::Refuse))?;
            let emploi = e.emploi.ecrit.emploi.clone().filter(|x| !x.is_empty()).or_else(|| s.emploi.en_texte());
            out.push(ContratMois {
                mois: m,
                cle: s.id.clone(),
                fiche: s.champs.clone(),
                salarie: qui(s)?,
                contrat: e.numero.clone(),
                libelle_nature: nat.libelle.clone(),
                stage: nat.stage(),
                emploi,
                spectacle: titre_spectacle(paie),
                objet: paie.spectacle().and_then(|s| s.numero_objet.dite()).cloned(),
                debut: e.contrat().debut(),
                fin: e.contrat().fin().or(e.dates_travail.last().copied()),
                brut: paie.brut().map(Brut::au_centime),
            });
        }
    }
    Ok(out)
}

/// La liste des contrats.
pub fn liste_des_contrats(ctx: &Contexte, d: &Demande) -> R<Tableau> {
    let p = Periode::de(ctx, d, true)?;
    let mut avert = Vec::new();
    let mut lecture = Lecture::nouvelle(ctx, &d.departs, &d.porteurs);
    let contrats = contrats_de(&p, &mut lecture)?;
    let mut lignes = Vec::new();
    for c in &contrats {
        let mut l = Ligne::nouvelle();
        l.m(C::Mois, c.mois).t(C::Cle, c.cle.to_string()).t(C::Salarie, c.salarie.clone()).ot(C::Contrat, c.contrat.clone()).t(C::Nature, c.libelle_nature.clone());
        l.ot(C::Emploi, c.emploi.clone()).ot(C::Spectacle, c.spectacle.clone()).ot(C::Objet, c.objet.as_ref().map(|o| o.to_string())).t(C::Debut, c.debut.jj_mm_aaaa()).ot(C::Fin, c.fin.map(|j| j.jj_mm_aaaa()));
        l.de_la_paie_ou_rien(c.brut);
        lignes.push(l);
    }
    if contrats.iter().any(|c| c.contrat.is_none()) {
        avert.push("Contrat sans numéro : son mois n'a pas été produit, aucun numéro n'est figé. Rien n'est inventé.".to_string());
    }
    avert.extend(lecture.avertissements());
    let mut t = Tableau::nouveau(EtatDExport::Contrats, "Liste des contrats", p.libelle.clone());
    t.mois = p.mois.clone();
    t.avertissements = avert;
    t.sections = sections_de(lignes, |l| l.mois(C::Mois), section_du_mois, Some(&|l| vec![au_rang(&l.texte(C::Salarie)), l.texte(C::Debut), l.texte(C::Contrat)]))?;
    t.colonnes = vec![
        C::Mois.titree("Mois de paie"),
        C::Contrat.colonne(),
        C::Salarie.colonne(),
        C::Nature.colonne(),
        C::Emploi.colonne(),
        C::Spectacle.colonne(),
        C::Objet.colonne(),
        C::Debut.colonne(),
        C::Fin.colonne(),
        C::DeLaNotion(socle::grandeurs::Notion::Brut).titree("Brut du mois"),
    ];
    t.sources = SourcesDeLEtat::de(detail!("Les paies des engagements validés ; celles des engagements importés, telles que l'import les a lues."));
    finir(ctx, &mut t, Some(&p), "contrats", d.format,d.ecrire)?;
    Ok(t)
}

// ================================================ 14. le registre du personnel

/// `NATIONALITES`.
fn nationalite(code: droit::fiche::CodeNationalite) -> &'static str {
    match code {
        droit::fiche::CodeNationalite::Francaise => "française",
        droit::fiche::CodeNationalite::UnionEuropeenne => "Union européenne",
        droit::fiche::CodeNationalite::HorsUnionEuropeenne => "EEE ou assimilé, hors Union européenne",
        droit::fiche::CodeNationalite::Inconnue => "hors Union européenne et EEE",
    }
}

/// Le premier chiffre du NIR (1 homme, 2 femme) ; un NIR provisoire ne le dit pas.
fn sexe(nir: Option<&droit::fiche::Nir>) -> Option<&'static str> {
    match nir?.sexe()? {
        droit::fiche::Sexe::Masculin => Some("M"),
        droit::fiche::Sexe::Feminin => Some("F"),
    }
}

/// LES VOLONTAIRES EN SERVICE CIVIQUE de la periode : « Les nom et prénoms des stagiaires et des personnes volontaires en
/// service civique […] sont inscrits dans l'ordre d'arrivée, dans une partie spécifique du registre unique du personnel »
/// (C. trav. L. 1221-13, `atelier/reference/sources/code-du-travail/xml/L1221-13.xml`).
fn services_civiques(ctx: &Contexte, p: &Periode, avert: &mut Vec<String>) -> Vec<Ligne> {
    let (Some(du), Some(au)) = (p.mois.iter().min(), p.mois.iter().max()) else { return Vec::new() };
    let mut la: Vec<_> = ctx.entreprise.services_civiques().filter(|s| s.present(du.premier_jour(), au.dernier_jour())).collect();
    la.sort_by_key(|s| s.debut);
    if ctx.entreprise.services_civiques().any(|s| s.debut.is_none()) {
        avert.push("Un service civique n'a pas sa date de début (Configuration › Employeur) : le registre ne l'inscrit pas.".to_string());
    }
    la.into_iter()
        .map(|s| {
            let mut l = Ligne::nouvelle();
            l.ot(C::Nom, s.nom.portee()).ot(C::Prenom, s.prenom.portee()).t(C::ContratType, "Service civique");
            l.ot(C::Entree, s.debut.map(|j| j.jj_mm_aaaa())).ot(C::Sortie, s.fin.map(|j| j.jj_mm_aaaa()));
            l
        })
        .collect()
}

/// Une ligne par embauche, dans l'ordre des embauches, avec les mentions
/// obligatoires. Un intermittent est embauche a chaque contrat : chaque CDDU est une entree et une sortie.
pub fn registre_du_personnel(ctx: &Contexte, d: &Demande) -> R<Tableau> {
    let p = Periode::de(ctx, d, true)?;
    let mut avert = Vec::new();
    let mut vus: BTreeSet<(droit::contexte::IdSalarie, Option<engagement::numeros::NumeroContrat>, Jour, Option<Jour>)> = BTreeSet::new();
    let mut a_preciser: BTreeSet<String> = BTreeSet::new();
    // (stagiaire, entree, nom, contrat) : l'ordre des embauches, puis les stagiaires dans l'ordre de leur arrivee (« dans une
    // partie spécifique du registre unique du personnel », C. trav. L. 1221-13).
    let mut rangees: Vec<((bool, Jour, Option<String>, Option<engagement::numeros::NumeroContrat>), Ligne)> = Vec::new();
    let mut lecture = Lecture::nouvelle(ctx, &d.departs, &d.porteurs);
    for c in contrats_de(&p, &mut lecture)? {
        // Un contrat qui deborde du mois apparait une fois par mois de paie : c'est UNE embauche.
        if !vus.insert((c.cle.clone(), c.contrat.clone(), c.debut, c.fin)) {
            continue;
        }
        let f = &c.fiche;
        let nom = f.nom_affichage.remplie().or(f.nom.remplie()).map(str::to_string);
        let mut l = Ligne::nouvelle();
        l.ot(C::Nom, nom.clone()).ot(C::Prenom, f.prenom_affichage.remplie().or(f.prenom.remplie()));
        // La codification relue comme la DSN la declare (`droit::nationalite`) : un ancien 03 sans pays ne se lit pas « EEE ».
        let categorie = match droit::nationalite::codification_ue(&f.nationalite()) {
            Ok(code) => code.map(nationalite),
            Err(pourquoi) => {
                a_preciser.insert(format!("{} : {}", c.salarie, pourquoi.phrase));
                Some("à préciser dans la fiche")
            }
        };
        // LE PAYS, quand la fiche le porte : le registre dit la nationalite (C. trav.,
        // art. D1221-23, 1°), la categorie DSN la suit entre parentheses ; sans pays, la categorie seule. Un pays hors de
        // la liste du logiciel se dit par son code.
        let pays = match f.pays_nationalite.remplie() {
            Some(code) => match socle::pays::du_code(code).map_err(|m| m.reclasser(Classe::Illisible))? {
                Some(p) => Some(p.nom),
                None => Some(code.to_string()),
            },
            None => f.pays_nationalite_hors_liste.remplie().map(str::to_string),
        };
        l.ot(
            C::Nationalite,
            match (pays, categorie) {
                (Some(pays), Some(cat)) => Some(format!("{} ({})", pays, cat)),
                (Some(pays), None) => Some(pays),
                (None, cat) => cat.map(str::to_string),
            },
        );
        l.ot(C::Naissance, f.date_naissance.dite().map(|j| jj(&j.iso()))).ot(C::Sexe, sexe(f.nir.dite()));
        l.ot(C::Emploi, c.emploi.clone()).ot(C::Qualification, f.statut.dite().map(|s| s.to_string())).t(C::ContratType, c.libelle_nature.clone()).ot(C::Contrat, c.contrat.clone());
        l.t(C::Entree, c.debut.jj_mm_aaaa()).ot(C::Sortie, c.fin.map(|j| j.jj_mm_aaaa()));
        rangees.push(((c.stage, c.debut, nom.as_deref().map(au_rang), c.contrat.clone()), l));
    }
    rangees.sort_by(|a, b| a.0.cmp(&b.0));
    let (stagiaires, embauches): (Vec<_>, Vec<_>) = rangees.into_iter().partition(|((stage, ..), _)| *stage);
    let (stagiaires, embauches): (Vec<Ligne>, Vec<Ligne>) = (stagiaires.into_iter().map(|(_, l)| l).collect(), embauches.into_iter().map(|(_, l)| l).collect());
    let numerotees = |r: Vec<Ligne>| -> Vec<Ligne> {
        r.into_iter()
            .enumerate()
            .map(|(i, mut l)| {
                l.rang(C::Ordre, RangDansLEtat::de_l_indice(i));
                l
            })
            .collect()
    };
    let mut sections = Vec::new();
    if !embauches.is_empty() || stagiaires.is_empty() {
        sections.push(Section::nouvelle("", numerotees(embauches)));
    }
    if !stagiaires.is_empty() {
        sections.push(Section::nouvelle("Stagiaires", numerotees(stagiaires)));
        avert.push("Stagiaires : le registre doit aussi porter le nom du tuteur et le lieu de présence de chacun — à compléter à la main.".to_string());
    }
    let volontaires = services_civiques(ctx, &p, &mut avert);
    if !volontaires.is_empty() {
        sections.push(Section::nouvelle("Volontaires en service civique", numerotees(volontaires)));
    }
    avert.push("La nationalité est le pays de nationalité de la fiche, suivi de la catégorie déclarée en DSN (française, Union européenne, EEE ou assimilé, reste du monde) ; une fiche sans pays n'en montre que la catégorie. Pour un salarié étranger hors UE, le registre doit aussi porter le type et le numéro du titre de travail — à compléter à la main.".to_string());
    avert.extend(a_preciser);
    avert.extend(lecture.avertissements());
    avert.push(format!(
        "Registre unique du personnel : il porte des données personnelles et se conserve {} ans après le départ de chaque salarié. Il se tient à la disposition du comité social et économique, de l'inspection du travail et des agents de la sécurité sociale.",
        socle::date::Anciennete::from(droit::grammaire::calculs()?.mesures.conservation_du_registre.pendant).ans_revolus_dits()
    ));
    let mut t = Tableau::nouveau(EtatDExport::RegistreDuPersonnel, "Registre unique du personnel", p.libelle.clone());
    t.mois = p.mois.clone();
    t.avertissements = avert;
    t.sections = sections;
    t.avec_total = false;
    t.donnees_personnelles = true;
    t.colonnes = vec![
        C::Ordre.colonne(),
        C::Nom.colonne(),
        C::Prenom.colonne(),
        C::Nationalite.colonne(),
        C::Naissance.colonne(),
        C::Sexe.colonne(),
        C::Emploi.colonne(),
        C::Qualification.colonne(),
        C::ContratType.colonne(),
        C::Contrat.colonne(),
        C::Entree.colonne(),
        C::Sortie.colonne(),
    ];
    t.sources = SourcesDeLEtat::de(detail!("Les fiches des salariés et leurs contrats.")).selon(droit::avis::Selon::from(&droit::avis::textes()?.registre_du_personnel).avec(&droit::avis::textes()?.registre_des_stagiaires));
    finir(ctx, &mut t, Some(&p), "registre-du-personnel", d.format,d.ecrire)?;
    Ok(t)
}

// ============================================= 15. le fichier du personnel

/// Chaque fiche de salarie, coordonnees comprises -- ce que le comptable
/// demande a l'ouverture du dossier. Pas de periode : ce sont les fiches d'aujourd'hui. Une case que la fiche ne dit
/// pas reste vide.
pub fn fichier_du_personnel(ctx: &Contexte, d: &Demande) -> R<Tableau> {
    let mut fiches: Vec<(String, &droit::fiche::FicheSalarie)> = ctx.salaries.iter().map(|(k, f)| (k.to_string(), f)).collect();
    fiches.sort_by(|a, b| a.0.cmp(&b.0));
    let mut lignes = Vec::new();
    for (_, f) in &fiches {
        let mut l = Ligne::nouvelle();
        l.ot(C::Code, f.code_salarie.remplie());
        l.ot(C::Nom, f.nom_affichage.remplie().or(f.nom.remplie()));
        l.ot(C::Prenom, f.prenom_affichage.remplie().or(f.prenom.remplie()));
        l.ot(C::Nir, f.nir.remplie().map(|n| [Some(n), f.nir_cle.remplie()].into_iter().flatten().collect::<Vec<_>>().join(" ")));
        l.ot(C::Naissance, f.date_naissance.dite().map(|j| jj(&j.iso())));
        l.ot(C::Lieu, f.lieu_naissance_affichage.remplie().or(f.lieu_naissance.remplie()));
        l.ot(C::Adresse, f.adresse_affichage.remplie().or(f.adresse.remplie()));
        // A l'etranger, le code de distribution tient la place du code postal.
        let code_distribution = f.residence_a_l_etranger.as_ref().and_then(|r| r.code_distribution.as_ref()).map(|c| c.to_string());
        l.ot(C::Cp, f.code_postal.remplie().map(str::to_string).or(code_distribution));
        // A l'etranger, la localite est suivie du pays.
        let commune = f.commune_affichage.remplie().or(f.commune.remplie()).map(str::to_string);
        let pays = f.residence_a_l_etranger.as_ref().map(|r| r.pays.nom()).transpose()?;
        let ville = [commune, pays].into_iter().flatten().collect::<Vec<_>>().join(", ");
        l.ot(C::Commune, Some(ville).filter(|v| !v.is_empty()));
        l.ot(C::Email, f.email.remplie());
        l.ot(C::Emploi, f.emploi_affichage.remplie().or(f.emploi.remplie()));
        l.ot(C::Statut, f.statut.dite().map(|s| s.to_string()));
        // « N'en a pas » : la case du registre reste vide, comme sans numero.
        l.ot(C::Cs, f.num_conges_spectacles.dite().and_then(droit::fiche::NumeroCongesSpectacles::numero));
        l.t(C::Actif, if f.archivee() { "archivé" } else { "oui" });
        lignes.push(l);
    }
    if lignes.is_empty() {
        return Err(socle::refus!("Aucune fiche de salarié."));
    }
    let mut t = Tableau::nouveau(EtatDExport::FichierDuPersonnel, "Fichier du personnel", "fiches au jour de l'export");
    t.avec_total = false;
    t.donnees_personnelles = true;
    t.sections = vec![Section::nouvelle("", lignes)];
    t.avertissements = vec!["Ce fichier porte le NIR, la date de naissance et l'adresse des salariés : il reste dans le dossier de la compagnie, et ne s'envoie qu'à qui en a besoin.".to_string()];
    t.colonnes = vec![
        C::Code.colonne(),
        C::Nom.colonne(),
        C::Prenom.colonne(),
        C::Nir.colonne(),
        C::Naissance.titree("Né(e) le"),
        C::Lieu.colonne(),
        C::Adresse.colonne(),
        C::Cp.colonne(),
        C::Commune.colonne(),
        C::Email.colonne(),
        C::Emploi.colonne(),
        C::Statut.colonne(),
        C::Cs.colonne(),
        C::Actif.colonne(),
    ];
    t.sources = SourcesDeLEtat::de(detail!("Les fiches de « {} ».", droit::page!(Salaries)));
    finir(ctx, &mut t, None, "fichier-du-personnel", d.format,d.ecrire)?;
    Ok(t)
}

// ===================================== 16. le journal des declarations

/// L'acte tel que le journal des declarations le dit ; une fiche de demande, par sa sorte.
fn acte_lisible(quoi: crate::Acte) -> &'static str {
    match quoi {
        crate::Acte::Dsn => "DSN",
        crate::Acte::Dpae => "DPAE",
        crate::Acte::Documents => "Documents au salarié",
        crate::Acte::ContratSignature => "Contrat envoyé à la signature",
        crate::Acte::ContratContresigne => "Contrat contresigné renvoyé",
        crate::Acte::RegularisationCasc => "Régularisation CASC-SVP",
        crate::Acte::DossierSalarie => "Dossier envoyé au salarié",
        crate::Acte::FicheDemande => quoi.nom(),
    }
}

/// Une reponse lisible, entiere ; un rapport XML se lit au journal, pas dans une case.
fn reponse(r: &str) -> String {
    let t = r.split(socle::texte::blanc).filter(|m| !m.is_empty()).collect::<Vec<_>>().join(" ");
    if t.starts_with('<') {
        return "rapport de l'organisme (XML, conservé au journal)".to_string();
    }
    t
}

/// Chaque acte qui a engage la compagnie -- DSN, DPAE, envois,
/// signatures --, avec sa date, son mode, son issue et son fichier : la piste d'audit.
/// UN ACTE DU JOURNAL DES ENVOIS, tel que le journal des declarations le montre : `moteur` le tire de chaque ligne du
/// journal (`envois::journal::Ligne`), que ce module ne lit pas.
pub struct ActeDuJournal {
    pub quand: socle::paris::InstantOuJour,
    /// Sa sorte.
    pub quoi: crate::Acte,
    /// Sa remise, s'il en a une (la signature d'un contrat, l'envoi des documents).
    pub remise: Option<crate::ModeDeRemise>,
    /// Le mois qu'il declare, s'il en declare un.
    pub mois: Option<Mois>,
    pub mode: socle::mode::Mode,
    pub accepte: bool,
    /// Le fichier parti, s'il y en a un.
    pub fichier: Option<socle::fichiers::NomDeFichier>,
    pub destinataire: String,
    pub reponse: String,
    pub origine: String,
}

pub fn journal_des_declarations(ctx: &Contexte, d: &Demande, journal: &[ActeDuJournal]) -> R<Tableau> {
    let p = Periode::de(ctx, d, false)?;
    let mut lignes = Vec::new();
    for l in journal {
        // Un acte porte le mois qu'il declare ; un acte annuel se range au mois ou il a eu lieu.
        let m = match l.mois {
            Some(m) => m,
            None => l.quand.jour().mois_civil(),
        };
        if !p.contient(m) {
            continue;
        }
        let mut x = Ligne::nouvelle();
        x.t(C::Quand, l.quand.iso().replace('T', " ").chars().take(16).collect::<String>());
        let acte = match (l.quoi, l.remise) {
            (crate::Acte::ContratSignature, Some(crate::ModeDeRemise::Imprime)) => "Contrat imprimé, à remettre en main propre",
            (quoi, _) => acte_lisible(quoi),
        };
        x.t(C::Acte, acte);
        x.m(C::Mois, m).t(C::Mode, l.mode.nom()).t(C::Issue, if l.accepte { "accepté" } else { "refusé ou échoué" });
        x.ot(C::Fichier, l.fichier.clone()).t(C::Destinataire, l.destinataire.clone()).t(C::Reponse, reponse(&l.reponse)).t(C::Origine, l.origine.clone());
        lignes.push(x);
    }
    // Rien sur la periode : l'apercu le montre, vide, et le dit ; seul le fichier, qui n'aurait rien a porter, se refuse.
    let vide = format!("Aucun acte au journal sur la période ({}).", p.libelle);
    if lignes.is_empty() && d.ecrire {
        return Err(refus(vide));
    }
    let mut t = Tableau::nouveau(EtatDExport::JournalDesDeclarations, "Journal des déclarations et envois", p.libelle.clone());
    if lignes.is_empty() {
        t.avertissements.push(vide);
    }
    t.mois = lignes.iter().filter_map(|l| l.mois(C::Mois)).collect::<BTreeSet<_>>().into_iter().collect();
    t.avec_total = false;
    t.sections = sections_de(lignes, |l| l.mois(C::Mois), section_du_mois, Some(&|l| vec![l.texte(C::Quand)]))?;
    t.colonnes = vec![
        C::Quand.colonne(),
        C::Acte.colonne(),
        C::Mois.colonne(),
        C::Mode.colonne(),
        C::Issue.colonne(),
        C::Fichier.colonne(),
        C::Destinataire.colonne(),
        C::Reponse.colonne(),
        C::Origine.colonne(),
    ];
    t.sources = SourcesDeLEtat::de(detail!("Le journal des actes : une ligne écrite après chaque acte, jamais avant."));
    finir(ctx, &mut t, Some(&p), "journal-des-declarations", d.format,d.ecrire)?;
    Ok(t)
}
