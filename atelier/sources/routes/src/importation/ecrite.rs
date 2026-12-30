//! `importer` : ecrit ce que `importation-apercu` annonce.
//!
//! La boite aux lettres `import/` entiere, et elle seule, comme l'apercu (`importation::bulletins`). Dans l'ordre : ce
//! qui est repris (DSN, AEM, PDF dont une page au moins est reprise) est COPIE dans `historique/bulletins/`, sous le nom
//! de sa copie (`<empreinte>.<pdf|dsn|txt>` : rien de personnel ; `importation::bulletins::nom_copie`) -- rien ne s'ecrase ;
//! l'apercu est celui de ces seules copies, telles que la lecture du dossier les a lues (`importation::bulletins::
//! lire_pour_l_import`), et c'est lui qui s'ecrit ; les fiches
//! a creer (entreprise, salaries, spectacles), ecrites comme celles de l'ecran (`crate::fiches::ecrire_fiche`,
//! `forcer`) ; les ENGAGEMENTS IMPORTES (`engagement::importe`), chacun dans `engagements/AAAA-MM.json`, le fichier de son
//! mois d'entree (`engagement::importe::ecrire_tous`) : le contrat qu'une AEM ou un bulletin atteste, et ce qui a ete verse, mois par mois (la DSN
//! deposee, completee par le bulletin) ; puis l'alerte CASC-SVP (`alerte_apres_import`). Un import se rejoue sans dommage. La reponse est celle de l'apercu, completee de
//! ce qui a ete ecrit (`ecrit`, `fichiers`, `copie`) ; elle garde le compte rendu (`tri`) du dossier lu, pour l'ecran ;
//! un document accepte et pas lu part en incident, masque (`importation::incident`). Les pieces copiees restent sous
//! `historique/` : le dossier du salarie montre les pages des bulletins, l'alerte CASC-SVP relit les DSN.
//!
//! UNE PAIE, DEUX SOURCES, UNE LIGNE (les deux chemins) : une ligne de DSN qui arrive sur une ligne que des bulletins
//! ont deja completee garde ce que le bulletin a ecrit (ses montants, ses lignes) ; une ligne qu'un bulletin seul
//! declare s'efface devant la ligne de DSN du meme contrat, qu'elle complete (`rapprocher`). DEUX PIECES, LE MEME
//! CONTRAT (`meme_contrat`) : la DSN vaut sur ses dates et son activite, quel que soit l'ordre des imports ; l'AEM ou le
//! bulletin n'ajoutent que ce qu'elle tait, et la piece qui la date autrement part chez l'editeur
//! (`incident::ContratDitAutrement`).

use crate::importation::incident::ContratDitAutrement;
use droit::fiche::Lue as _;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use droit::contexte::{Contexte, IdSalarie};
use droit::fiche::NomDeFiche;
use droit::fiche::{FicheNommee, NumeroObjetSpectacle};
use engagement::importe::{ActiviteDuBulletin, CleDePaieVersee, ContratLu, ContratRelu, PaieLue, PaieVersee};
use engagement::numeros::NumeroContrat;
use socle::date::PeriodeOuverte;
use socle::fichiers::NomDeFichier;
use socle::mois::Mois;
use socle::echec::{Classe, Echec, R};
use import::attestes::BlocDImport;
use import::reponse::{Copie, EtatFiche, FicheNonEcrite, Importation};

/// LE REFUS D'UNE FICHE (`Classe::Refuse` : ce qu'elle porte ne s'ecrit pas) : il ne dit qu'elle, l'import la laisse et
/// continue. Tout autre echec (le disque, un fichier abime, un defaut du logiciel, un echec sans classe) est une panne, qui
/// arrete l'import.
fn refus_de_la_fiche(e: &Echec) -> bool {
    e.classe == Some(Classe::Refuse)
}

/// Le fichier de `config/` ou s'ecrit la fiche `nom`.
fn fichier_de(nom: NomDeFiche) -> &'static str {
    match nom {
        NomDeFiche::Entreprise => "entreprise.json",
        NomDeFiche::Salarie => "salaries.json",
        NomDeFiche::Spectacle => "spectacles.json",
    }
}

fn en_os(e: &std::io::Error, p: &Path) -> Echec {
    socle::echec::du_disque(p, e).reclasser(Classe::Disque)
}

// ------------------------------------------------------------------ l'alerte CASC-SVP

/// La DSN qu'un mois importe a deposee hors de PuppetPaie : le fichier que l'import a retenu pour ce mois (la paie
/// versee qu'une DSN declare, d'un engagement importe ; celle d'un bulletin seul nomme son PDF), sa copie sous
/// `historique/bulletins/`, ou qu'est la compagnie. `None` : un mois que l'import n'a pas retenu ; un fichier retenu
/// introuvable refuse.
pub(crate) fn dsn_importee(ctx: &Contexte, mois: Mois) -> R<Option<PathBuf>> {
    let fichiers: Vec<socle::fichiers::NomDeFichier> = engagement::importe::paies_lues(&ctx.lu)?
        .into_iter()
        .filter(|x| x.mois == mois && !x.paie.contrat.d_un_bulletin())
        .filter_map(|x| x.paie.fichier)
        .collect();
    let Some(nom) = fichiers.last() else { return Ok(None) };
    let chemin = dossier_bulletins(ctx).join(nom);
    if chemin.exists() {
        return Ok(Some(chemin));
    }
    let a_part = socle::echec::Lieu { fichier: Some(nom.clone().into()), ..Default::default() };
    Err(socle::echec::refus_avec(socle::mots!("La DSN de {} a été importée, mais son fichier n'est plus dans l'historique de la compagnie.", mois), a_part))
}

/// `lire_dsn_casc` : si la DSN deposee porte la CASC-SVP (un contrat rattache, S21.G00.70.013, a l'adhesion que la
/// DSN nomme `contrat` en bloc 15). `None` : illisible.
pub(crate) fn lire_dsn_casc(chemin: &Path, contrat: &droit::organismes::ReferenceDeContrat) -> R<Option<bool>> {
    let Some(d) = declarations::dsn_lue::lire_une_dsn(chemin)? else { return Ok(None) };
    let porte = d
        .adhesions
        .iter()
        .filter(|a| a.libelle == contrat.as_str())
        .filter_map(|a| a.reference.as_ref())
        .any(|r| d.rattachements.contains(r));
    Ok(Some(porte))
}

/// L'alerte apres l'import, lue avec ce que l'import a ecrit (`ctx`) : une compagnie de la 3090 qui arrive d'un autre
/// logiciel avec des DSN de 2025 ou apres, d'ou la CASC-SVP manque peut-etre. Elle dit ce que la regularisation de
/// toutes les annees ferait partir (`importation::casc::regularisation`, calculee sans rien ecrire) : ses mois, sa
/// periode, son total. Seules les DSN importees qui se lisent en parlent : une compagnie qui n'a importe que des
/// bulletins n'a rien a regulariser. Rien si ce n'est pas la 3090, ou s'il n'y a rien a regulariser ; une regularisation qui refuse
/// (une annee dont le taux n'est pas releve, une DSN importee dont le fichier manque, une fiche sans NIR) dit son refus,
/// qui est ce que l'export dirait.
fn alerte_apres_import(ctx: &Contexte) -> R<Option<String>> {
    let base = droit::adhesions::casc_svp_base()?;
    if ctx.entreprise.idcc.dite() != Some(&base.idcc) {
        return Ok(None);
    }
    let demande = crate::importation::casc::Demande { mois: None, annee: None, toutes_les_annees: true, jusqu_a: None, annees: Vec::new(), vire_le: Vec::new(), boite_liee: false };
    let r = match crate::importation::casc::regularisation(ctx, &demande) {
        Ok(crate::importation::casc::ARegulariser::Dossier(r)) => r,
        Ok(crate::importation::casc::ARegulariser::Rien(_)) => return Ok(None),
        Err(e) if matches!(e.classe, Some(Classe::Refuse | Classe::CaseExigee)) => return Ok(Some(format!("CASC-SVP : {}", e.phrase))),
        Err(e) => return Err(e),
    };
    Ok(Some(format!(
        "CASC-SVP : {} DSN déposée(s) ({}) ne portent peut-être pas la cotisation CASC-SVP : un logiciel qui n'était pas paramétré l'a omise. Si Audiens ne l'a pas encaissée, {} sont à régulariser : « regularisation-casc-svp », dans les Exports, fait le dossier (virements, courriels, liste nominative).",
        r.mois.len(),
        r.periode,
        socle::texte::euros(r.total)
    )))
}

// ------------------------------------------------------------------ une paie, deux sources

/// Une paie que des bulletins ont deja completee (ou ecrite).
fn porte_un_bulletin(x: &PaieLue) -> bool {
    x.paie.bulletin.is_some()
}

fn declaree_par_bulletin(x: &PaieLue) -> bool {
    x.paie.contrat.d_un_bulletin()
}

/// Complete une paie declaree par ce qu'un bulletin a ecrit d'elle (`b`), comme `importation::bulletins::completer` :
/// sur le brut, le net imposable, le net a payer et le PAS, le bulletin l'emporte ; le numero d'objet, le jour du
/// versement et l'activite du mois (heures, cachets, jours : la DSN vaut, `engagement::importe::activite_du_mois`)
/// remplissent ce qui est vide ; les colonnes du bulletin s'ajoutent.
fn completer_par(ligne: &mut PaieVersee, b: &PaieVersee) {
    fn gagne<T: Clone>(l: &mut Option<T>, b: &Option<T>) {
        if b.is_some() {
            l.clone_from(b);
        }
    }
    fn remplit<T: Clone>(l: &mut Option<T>, b: &Option<T>) {
        if l.is_none() {
            l.clone_from(b);
        }
    }
    for (l, x) in [(&mut ligne.brut, &b.brut), (&mut ligne.nets.net_imposable, &b.nets.net_imposable), (&mut ligne.net_a_payer, &b.net_a_payer), (&mut ligne.nets.pas, &b.nets.pas)] {
        gagne(l, x);
    }
    // Le brut que la compagnie a dit d'une paie que ses pieces taisaient reste a cote d'elle (`PaieVersee::brut_lu` : une
    // piece qui le dit fait foi).
    remplit(&mut ligne.brut_dit, &b.brut_dit);
    remplit(&mut ligne.base_csg_dite, &b.base_csg_dite);
    remplit(&mut ligne.base_cotisations_dite, &b.base_cotisations_dite);
    // Ce que le bulletin compte autrement que la DSN qui declare la paie, compare a ce qu'elle declare maintenant.
    if let Some(x) = b.activite_du_bulletin {
        ligne.activite_du_bulletin = ActiviteDuBulletin::qui_differe(ligne, x.mesures(), x.retenue);
    }
    remplit(&mut ligne.numero_objet, &b.numero_objet);
    remplit(&mut ligne.verse_le, &b.verse_le);
    remplit(&mut ligne.heures, &b.heures);
    gagne(&mut ligne.duree_du_travail, &b.duree_du_travail);
    gagne(&mut ligne.abattement, &b.abattement);
    remplit(&mut ligne.cachets, &b.cachets);
    remplit(&mut ligne.jours, &b.jours);
    for (l, x) in [(&mut ligne.spectacle, &b.spectacle), (&mut ligne.analytique, &b.analytique)] {
        gagne(l, x);
    }
    for (l, x) in [
        (&mut ligne.cotisations_salariales, &b.cotisations_salariales),
        (&mut ligne.cotisations_patronales, &b.cotisations_patronales),
        (&mut ligne.cout_employeur, &b.cout_employeur),
        (&mut ligne.net_social, &b.net_social),
        (&mut ligne.net_avant_impot, &b.net_avant_impot),
    ] {
        gagne(l, x);
    }
    if !b.lignes.is_empty() {
        ligne.lignes.clone_from(&b.lignes);
    }
    if !b.dates.is_empty() {
        ligne.dates.clone_from(&b.dates);
    }
    gagne(&mut ligne.cotisations, &b.cotisations);
    gagne(&mut ligne.emploi_imprime, &b.emploi_imprime);
    gagne(&mut ligne.bulletin, &b.bulletin);
}

// ------------------------------------------------------------------ le meme contrat

/// CE QU'UNE PIECE DIT D'UN CONTRAT POUR LE RECONNAITRE : ses dates, le numero du contrat, le numero d'objet, sa nature,
/// et si ses dates sont la periode de sa paie (un bulletin) ou le contrat entier (une AEM, un certificat, la DSN). Les
/// arguments de `meme_contrat`, rien d'autre : pas une notion du glossaire.
#[derive(Clone, Copy)]
pub(crate) struct Reperes<'a> {
    pub(crate) dates: Option<PeriodeOuverte>,
    pub(crate) numero: Option<&'a NumeroContrat>,
    pub(crate) objet: Option<&'a NumeroObjetSpectacle>,
    pub(crate) nature: Option<droit::natures::NatureDeContrat>,
    pub(crate) periode_de_paie: bool,
}

impl<'a> Reperes<'a> {
    /// Ceux d'une paie : les dates du contrat qu'elle paie (celle d'un bulletin seul : la periode de sa paie), le numero
    /// de contrat que la DSN declare ou que son bulletin imprime, la nature que la DSN declare.
    pub(crate) fn de_la_paie(x: &'a PaieLue) -> Reperes<'a> {
        let numero = x.paie.contrat.numero_declare().or_else(|| x.paie.bulletin.as_ref().and_then(|b| b.contrat.as_ref()));
        Reperes { dates: x.paie.periode, numero, objet: x.paie.numero_objet.as_ref(), nature: x.paie.nature, periode_de_paie: declaree_par_bulletin(x) }
    }

    /// Ceux du contrat qu'une AEM, un bulletin ou un certificat atteste, aux dates `dates`.
    fn du_contrat(c: &'a ContratLu, dates: Option<PeriodeOuverte>) -> Reperes<'a> {
        Reperes {
            dates,
            numero: c.contrat.numero_contrat.as_ref(),
            objet: c.contrat.numero_objet.as_ref(),
            nature: c.contrat.nature,
            periode_de_paie: c.contrat.atteste_par == engagement::importe::Attestation::Bulletin,
        }
    }
}

/// A quel point deux pieces disent le meme contrat, de la plus sure a la moins sure (`meme_contrat`). Le rang que
/// `meme_contrat` rend, lu par `les_plus_proches` et `engagements_importes` : pas une notion du glossaire.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Proximite {
    MemesDates,
    MemeNumero,
    MemeDebut,
    /// Les dates de la piece tiennent dans le contrat declare.
    Dedans,
}

impl Proximite {
    /// Les memes dates ou le meme numero : la piece dit le contrat lui-meme.
    fn sure(self) -> bool {
        matches!(self, Proximite::MemesDates | Proximite::MemeNumero)
    }
}

/// LE MEME CONTRAT (Léandre, 19/11/2026 : « il faut faire simple ») : deux pieces du meme salarie disent le meme contrat
/// quand elles ont les memes dates, ou portent le meme numero de contrat. Un bulletin imprime la periode de sa paie, la
/// DSN le contrat entier (S21.G00.40.001 et .010, `norme-dsn/texte/bloc-S21.G00.40.txt`) : un bulletin (`piece`, sa
/// `periode_de_paie`) est aussi du contrat que la DSN declare (`declare`) quand il commence le meme jour, ou que sa
/// periode y tient. Une AEM ou un certificat attestent le contrat entier : les memes dates ou le meme numero seulement.
/// Deux numeros d'objet, ou deux natures, differents : deux contrats (`engagement::importe::deux_contrats`, que le
/// registre des contrats attestes lit aussi). La seule regle, que lisent l'apercu (la paie que
/// complete une page de bulletin : `importation::bulletins`), `rapprocher` (la paie d'un mois) et `engagements_importes`
/// (l'engagement) ; la plus sure l'emporte (`les_plus_proches`). Que l'apercu et l'ecriture lisent la meme fait qu'un
/// import rejoue ne trouve rien.
pub(crate) fn meme_contrat(piece: Reperes, declare: Reperes) -> Option<Proximite> {
    if engagement::importe::deux_contrats(piece.objet, piece.nature, declare.objet, declare.nature) {
        return None;
    }
    let dates = piece.dates.zip(declare.dates);
    if dates.is_some_and(|(a, d)| a == d) {
        return Some(Proximite::MemesDates);
    }
    if piece.numero.is_some() && piece.numero == declare.numero {
        return Some(Proximite::MemeNumero);
    }
    if !piece.periode_de_paie {
        return None;
    }
    let (a, d) = dates?;
    if a.debut() == d.debut() {
        Some(Proximite::MemeDebut)
    } else if tient_dans(a, d) {
        Some(Proximite::Dedans)
    } else {
        None
    }
}

/// LA PAIE DECLAREE QU'UNE PAIE DE BULLETIN DU MOIS `mois` COMPLETE, parmi celles du meme contrat (`proches`, avec leur
/// mois et leur proximite) : celle d'un autre mois seulement aux memes dates ; plusieurs, celles du meme mois, puis les
/// plus sures. Une seule : c'est elle ; plusieurs, ou aucune apres ce tri, la page ne se rattache a rien. Le seul tri,
/// que lisent l'apercu et `rapprocher`.
pub(crate) fn les_plus_proches<K>(mut proches: Vec<(Proximite, Mois, K)>, mois: Mois) -> Vec<K> {
    proches.retain(|(p, m, _)| *m == mois || *p == Proximite::MemesDates);
    if proches.len() > 1 {
        proches.retain(|(_, m, _)| *m == mois);
    }
    let la_plus_sure = proches.iter().map(|(p, _, _)| *p).min();
    proches.into_iter().filter(|(p, _, _)| Some(*p) == la_plus_sure).map(|(_, _, k)| k).collect()
}

/// Les dates `a` tiennent-elles dans le contrat `d` ? Une piece dont la periode tient dans le contrat que la DSN declare
/// ne contredit rien.
pub(crate) fn tient_dans(a: PeriodeOuverte, d: PeriodeOuverte) -> bool {
    d.contient(&a.debut())
        && match (a.fin(), d.fin()) {
            (_, None) => true,
            (Some(fa), Some(fd)) => fa <= fd,
            (None, Some(_)) => false,
        }
}

/// LE CONTRAT D'UN PERMANENT : sa nature, payee au mois, est dite, ou reste a dire (`import::nature`). Ses dates ne se
/// comparent pas a la periode d'une piece : le bulletin d'un mois d'entree paie le mois entier.
pub(crate) fn permanent(nature: Option<droit::natures::NatureDeContrat>) -> R<bool> {
    Ok(match nature {
        Some(n) => n.proprietes()?.mensuelle(),
        None => true,
    })
}

/// Une piece (`piece`) qui dit autrement que la DSN les dates du meme contrat (`incident::ContratDitAutrement`), dite
/// une fois.
fn dire_autrement(piece: engagement::importe::Attestation, dits: &mut Vec<ContratDitAutrement>) {
    let d = ContratDitAutrement { piece };
    if !dits.contains(&d) {
        dits.push(d);
    }
}

// ------------------------------------------------------------------ une paie, un mois

/// Une paie qu'un bulletin seul declare (`CleDePaieVersee::Bulletin`, `Copie`) s'efface devant la paie declaree du meme
/// salarie et du meme contrat (`meme_contrat`), qu'elle complete : une seule paie du mois. Plusieurs : celle du meme
/// mois, puis la plus sure ; s'il en reste plusieurs, rien ne se rapproche. Rend le nombre de paies de bulletin laissees
/// a cote de plusieurs paies declarees.
fn rapprocher(par_cle: &mut BTreeMap<(socle::mois::Mois, Option<IdSalarie>, CleDePaieVersee), PaieLue>) -> usize {
    let de_bulletin: Vec<(socle::mois::Mois, Option<IdSalarie>, CleDePaieVersee)> = par_cle.iter().filter(|(_, x)| declaree_par_bulletin(x)).map(|(k, _)| k.clone()).collect();
    let mut ambigues = 0usize;
    for kb in de_bulletin {
        let b = par_cle[&kb].clone();
        // Une paie dont la fiche est encore a creer ne se rapproche de rien.
        if b.salarie.is_none() {
            continue;
        }
        let proches: Vec<(Proximite, Mois, (socle::mois::Mois, Option<IdSalarie>, CleDePaieVersee))> = par_cle
            .iter()
            .filter(|(_, x)| !declaree_par_bulletin(x) && x.salarie == b.salarie)
            .filter_map(|(k, x)| meme_contrat(Reperes::de_la_paie(&b), Reperes::de_la_paie(x)).map(|p| (p, k.0, k.clone())))
            .collect();
        match les_plus_proches(proches, kb.0).as_slice() {
            [] => {}
            [kd] => {
                if let Some(d) = par_cle.get_mut(kd) {
                    if !porte_un_bulletin(d) {
                        completer_par(&mut d.paie, &b.paie);
                    }
                }
                par_cle.remove(&kb);
            }
            _ => ambigues += 1,
        }
    }
    ambigues
}


/// LES ENGAGEMENTS IMPORTES, tires des contrats attestes (`contrats`, une AEM ou un bulletin chacun) et des paies
/// versees (`paies`, une par mois et par contrat). Un engagement, c'est un salarie, un debut et une fin : le contrat
/// atteste qui les porte, et ses paies, une par mois. Quand une AEM ou un bulletin et la DSN disent le meme contrat
/// (`meme_contrat`), un seul engagement, aux dates que la DSN declare : elle vaut ; ce que la piece en disait autrement
/// est rendu (`ContratDitAutrement`). Une paie qu'aucun contrat atteste ne porte fait son engagement avec celles des
/// memes salarie, debut, fin et numero de contrat. Les mois du contrat d'un permanent font un seul engagement (plus bas).
/// Son numero est celui que la DSN deposee a declare (S21.G00.40.009), sinon celui que le bulletin imprime ; jamais un
/// numero tire.
fn engagements_importes(
    contrats: Vec<ContratLu>, paies: Vec<PaieLue>, aujourdhui: socle::date::Jour,
) -> R<(Vec<engagement::importe::Neuf>, Vec<ContratDitAutrement>)> {
    use engagement::importe::{Neuf, Pieces};
    let mut dits: Vec<ContratDitAutrement> = Vec::new();
    // Un salarie, et les dates de son engagement (une fin absente : il court encore ; aucune quand ses pieces ne disent
    // pas son debut).
    struct Groupe {
        salarie: Option<IdSalarie>,
        periode: Option<PeriodeOuverte>,
        contrat: Option<ContratLu>,
        paies: Vec<PaieLue>,
    }
    // Le contrat d'un permanent (`permanent`), sa nature lue une fois.
    let mut permanents: HashSet<droit::natures::NatureDeContrat> = HashSet::new();
    for c in &contrats {
        if let Some(n) = c.contrat.nature {
            if permanent(Some(n))? {
                permanents.insert(n);
            }
        }
    }
    let permanent = |c: &ContratLu| c.contrat.nature.is_none_or(|n| permanents.contains(&n));
    let mut groupes: Vec<Groupe> = Vec::new();
    for c in contrats {
        groupes.push(Groupe { salarie: c.salarie.clone(), periode: c.periode, contrat: Some(c), paies: Vec::new() });
    }
    // LES CONTRATS ATTESTES QU'UNE PAIE DECLAREE DIT ELLE-MEME (`Proximite::sure`) : une autre ne les prend pas par une
    // ressemblance plus faible.
    let pris: HashSet<usize> = (0..groupes.len())
        .filter(|&i| {
            let g = &groupes[i];
            g.contrat.as_ref().filter(|c| !permanent(c)).is_some_and(|c| {
                paies.iter().filter(|p| !declaree_par_bulletin(p) && p.salarie == g.salarie).any(|p| {
                    meme_contrat(Reperes::du_contrat(c, g.periode), Reperes::de_la_paie(p)).is_some_and(Proximite::sure)
                })
            })
        })
        .collect();
    for p in paies {
        let (s, dates, o) = (p.salarie.clone(), p.paie.periode, p.paie.numero_objet.clone());
        // Le numero du bulletin qui l'a declaree, et s'il atteste un contrat aux memes dates.
        let son_numero = match &p.paie.contrat {
            CleDePaieVersee::Bulletin(n) => Some(n.as_str()),
            CleDePaieVersee::Dsn(_) | CleDePaieVersee::Copie { .. } => None,
        };
        let le_sien_existe = son_numero.is_some()
            && groupes.iter().any(|g| g.salarie == s && g.periode == dates && g.contrat.as_ref().is_some_and(|c| c.contrat.numero_bulletin.as_deref() == son_numero));
        // LE CONTRAT ATTESTE QUI EST LE MEME (`meme_contrat`, le plus sur) que celui que la DSN declare ; par une
        // ressemblance faible, seulement celui qu'aucune autre paie declaree ne dit (`pris`) et qui ne porte encore que
        // des paies de ce contrat. Une paie de bulletin, et le contrat d'un permanent (son chemin est plus bas), aux memes
        // dates seulement.
        let proches: Vec<(Proximite, usize)> = (0..groupes.len())
            .filter_map(|i| {
                let g = &groupes[i];
                let c = g.contrat.as_ref().filter(|_| g.salarie == s)?;
                if permanent(c) {
                    return (g.periode == dates).then_some((Proximite::MemesDates, i));
                }
                // Le bulletin qui imprime son numero paie le contrat que le bulletin du meme numero atteste, s'il y en a
                // un, sinon un contrat aux memes dates qu'aucun autre numero n'atteste : deux numeros, deux paies, meme
                // aux memes dates.
                if declaree_par_bulletin(&p) {
                    let numero = c.contrat.numero_bulletin.as_deref();
                    let sien = match (son_numero, le_sien_existe) {
                        (Some(n), true) => numero == Some(n),
                        (Some(n), false) => numero.is_none_or(|m| m == n),
                        (None, _) => true,
                    };
                    return (g.periode == dates && sien).then_some((Proximite::MemesDates, i));
                }
                let libre_pour_elle =
                    || !pris.contains(&i) && g.paies.iter().filter(|y| !declaree_par_bulletin(y)).all(|y| y.paie.contrat == p.paie.contrat);
                meme_contrat(Reperes::du_contrat(c, g.periode), Reperes::de_la_paie(&p)).filter(|x| x.sure() || libre_pour_elle()).map(|x| (x, i))
            })
            .collect();
        let la_plus_sure = proches.iter().map(|(x, _)| *x).min();
        let mut candidats: Vec<usize> = proches.iter().filter(|(x, _)| Some(*x) == la_plus_sure).map(|(_, i)| *i).collect();
        // LE MOIS D'UN CONTRAT DE PERMANENT : la paie va au contrat de permanent du salarie qui couvre ce qu'elle paie.
        // Une paie de bulletin paie sa periode ; une paie declaree porte le contrat entier (S21.G00.40.001 et .010,
        // `norme-dsn/texte/bloc-S21.G00.40.txt`) et paie ce qu'il a de son mois. Le contrat de permanent que des bulletins
        // deja repris attestent commence au premier d'entre eux, que la DSN ajoutee ensuite peut preceder : c'est le mois
        // paye qu'il couvre, comme les bulletins de ce contrat lus avec elle (plus haut, le contrat a cheval).
        // Une paie declaree qui porte un numero d'objet est celle d'un contrat d'usage (regle 6 : le numero d'objet n'existe
        // que sur les natures 02 et 10) ; celle dont la DSN declare le contrat d'usage aussi (`PaieVersee::nature`) : elle
        // ne va pas au contrat d'un permanent, meme si elle paie un de ses mois.
        let d_usage_declaree = !declaree_par_bulletin(&p) && (o.is_some() || p.paie.nature.is_some());
        if candidats.is_empty() && !d_usage_declaree {
            let payee: Option<PeriodeOuverte> = if declaree_par_bulletin(&p) {
                dates
            } else {
                dates.and_then(|d| d.croise(&socle::date::Periode::du_mois(p.mois))).map(PeriodeOuverte::from)
            };
            // Le contrat couvre la paie : il commence au plus tard avec elle, et finit au plus tot avec elle ou ne finit pas.
            let couvre = |contrat: Option<PeriodeOuverte>| match (contrat, payee) {
                (None, _) => true,
                (Some(_), None) => false,
                (Some(c), Some(x)) => {
                    c.contient(&x.debut())
                        && match c.fermee() {
                            None => true,
                            Some(cf) => x.fermee().is_some_and(|xf| cf.croise(&xf) == Some(xf)),
                        }
                }
            };
            candidats = (0..groupes.len())
                .filter(|&i| {
                    let g = &groupes[i];
                    g.salarie == s && g.contrat.as_ref().is_some_and(permanent) && couvre(g.periode)
                })
                .collect();
        }
        let atteste = match candidats.as_slice() {
            [i] => Some(*i),
            [] => None,
            plusieurs => {
                let meme_objet = |c: &ContratLu| match (&c.contrat.numero_objet, &o) {
                    (Some(a), Some(b)) => a.meme(b),
                    (a, b) => a.is_none() && b.is_none(),
                };
                let memes: Vec<usize> = plusieurs.iter().copied().filter(|&i| groupes[i].contrat.as_ref().is_some_and(meme_objet)).collect();
                (memes.len() == 1).then(|| memes[0])
            }
        };
        let libre = |g: &Groupe| !g.paies.iter().any(|x| x.mois == p.mois);
        let i = match atteste.filter(|&i| libre(&groupes[i])) {
            Some(i) => i,
            None => match (0..groupes.len()).find(|&i| {
                let g = &groupes[i];
                g.contrat.is_none() && g.salarie == s && g.periode == dates && g.paies.first().map(|x| &x.paie.contrat) == Some(&p.paie.contrat) && libre(g)
            }) {
                Some(i) => i,
                None => {
                    groupes.push(Groupe { salarie: s, periode: dates, contrat: None, paies: Vec::new() });
                    groupes.len() - 1
                }
            },
        };
        // LA DSN VAUT : le meme contrat prend les dates qu'elle declare ; ce que la piece en disait autrement part chez
        // l'editeur (`incident::ContratDitAutrement`), rien ne se demande.
        if let Some(c) = groupes[i].contrat.as_ref().filter(|c| !declaree_par_bulletin(&p) && !permanent(c)) {
            if groupes[i].periode.zip(dates).is_some_and(|(a, d)| !tient_dans(a, d)) {
                dire_autrement(c.contrat.atteste_par, &mut dits);
            }
            groupes[i].periode = dates;
        }
        groupes[i].paies.push(p);
    }
    // UN CONTRAT SUR PLUSIEURS MOIS, UN ENGAGEMENT : le bulletin de chaque mois en atteste la periode ; celui qu'aucune
    // paie n'a rejoint et qui est le meme contrat (`meme_contrat`) que celui d'un seul engagement que la DSN declare s'y
    // fond, et ce qui reste du contrat est le contrat entier (`au_contrat_entier`).
    let mut k = 0;
    while k < groupes.len() {
        let g = &groupes[k];
        let bulletin = |c: &&ContratLu| c.contrat.atteste_par == engagement::importe::Attestation::Bulletin;
        let seul = g.contrat.as_ref().filter(|c| g.paies.is_empty() && !permanent(c)).filter(bulletin).and_then(|c| {
            let siens: Vec<usize> = (0..groupes.len())
                .filter(|&j| j != k && groupes[j].salarie == g.salarie)
                .filter(|&j| {
                    groupes[j].paies.iter().find(|x| !declaree_par_bulletin(x)).is_some_and(|x| meme_contrat(Reperes::du_contrat(c, g.periode), Reperes::de_la_paie(x)).is_some())
                })
                .collect();
            (siens.len() == 1).then(|| siens[0])
        });
        let Some(j) = seul else {
            k += 1;
            continue;
        };
        let fondu = groupes.remove(k);
        let j = if j > k { j - 1 } else { j };
        if fondu.periode.zip(groupes[j].periode).is_some_and(|(a, d)| !tient_dans(a, d)) {
            dire_autrement(engagement::importe::Attestation::Bulletin, &mut dits);
        }
        let h = &mut groupes[j];
        if h.contrat.is_none() {
            h.contrat = fondu.contrat;
        }
        if let Some(c) = h.contrat.as_mut() {
            au_contrat_entier(&mut c.contrat);
        }
    }
    // UNE AEM OU UN CERTIFICAT QUE LA DSN DIT AUTREMENT : aux dates qui ne sont pas celles d'un contrat declare, il reste
    // un engagement a part ; quand ses dates commencent avec un contrat declare du salarie, ou y tiennent, la sorte part
    // chez l'editeur (Léandre, 19/11/2026 : « a priori, ça n'existe pas ; on avisera »).
    for g in groupes.iter().filter(|g| g.paies.is_empty()) {
        let Some(c) = g.contrat.as_ref().filter(|c| !permanent(c) && c.contrat.atteste_par != engagement::importe::Attestation::Bulletin) else { continue };
        let comme_un_bulletin = Reperes { periode_de_paie: true, ..Reperes::du_contrat(c, g.periode) };
        let ressemble = groupes
            .iter()
            .filter(|h| h.salarie == g.salarie)
            .flat_map(|h| h.paies.iter().filter(|x| !declaree_par_bulletin(x)))
            .any(|x| meme_contrat(comme_un_bulletin, Reperes::de_la_paie(x)).is_some());
        if ressemble {
            dire_autrement(c.contrat.atteste_par, &mut dits);
        }
    }
    // UN CONTRAT DE PERMANENT, UN ENGAGEMENT : les bulletins d'un permanent attestent chacun le mois qu'ils paient, tous
    // du meme contrat, et la DSN le declare chaque mois sous le meme numero (S21.G00.40.009, reporte a l'identique d'une
    // DSN a la suivante : `norme-dsn/texte/chapitre-2-principes-de-constitution.txt`, § 2.1.2). Les mois du contrat d'un
    // permanent (et les paies declarees de ces mois qu'aucun contrat ne porte) font un engagement par numero ; deux
    // numeros, deux contrats, comme la DSN les a declares. Un mois sans numero lu va au contrat declare a partir de lui,
    // sinon au dernier (le numero du contrat en cours ce mois-la).
    let mois_de = |g: &Groupe| -> Vec<Mois> { g.paies.iter().map(|p| p.mois).collect() };
    let mois_du_debut = |g: &Groupe| g.periode.map(|o| o.debut().mois_civil());
    let du_permanent: HashSet<(Option<IdSalarie>, Mois)> = groupes
        .iter()
        .filter(|g| g.contrat.as_ref().is_some_and(permanent))
        .flat_map(|g| mois_de(g).into_iter().chain(mois_du_debut(g)).map(|m| (g.salarie.clone(), m)).collect::<Vec<_>>())
        .collect();
    let (mut a_fondre, mut autres): (Vec<Groupe>, Vec<Groupe>) = groupes.into_iter().partition(|g| match &g.contrat {
        Some(c) => permanent(c),
        None => !g.paies.is_empty() && mois_de(g).into_iter().all(|m| du_permanent.contains(&(g.salarie.clone(), m))),
    });
    // Le premier mois d'un groupe : celui de sa premiere paie, sinon celui de son debut.
    let premier_mois = |g: &Groupe| mois_de(g).into_iter().min().or_else(|| mois_du_debut(g));
    a_fondre.sort_by_key(|g| (g.salarie.clone(), premier_mois(g)));
    let declare = |g: &Groupe| g.paies.iter().find_map(|p| p.paie.contrat.numero_declare().cloned());
    let imprime = |g: &Groupe| g.contrat.as_ref().and_then(|c| c.contrat.numero_contrat.clone());
    // Le numero que la DSN a declare ; sinon celui que le bulletin imprime.
    let numero_de = |g: &Groupe| -> Option<NumeroContrat> { declare(g).or_else(|| imprime(g)) };
    // (salarie, numero, ses groupes)
    let mut paquets: Vec<(Option<IdSalarie>, Option<NumeroContrat>, Vec<Groupe>)> = Vec::new();
    let (mut numerotes, mut muets): (Vec<(NumeroContrat, Groupe)>, Vec<Groupe>) = (Vec::new(), Vec::new());
    for g in a_fondre {
        match numero_de(&g) {
            Some(n) => numerotes.push((n, g)),
            None => muets.push(g),
        }
    }
    for (n, g) in numerotes {
        match paquets.iter_mut().find(|(s, x, _)| *s == g.salarie && x.as_ref() == Some(&n)) {
            Some(p) => p.2.push(g),
            None => paquets.push((g.salarie.clone(), Some(n), vec![g])),
        }
    }
    for g in muets {
        let m = premier_mois(&g);
        let siens: Vec<usize> = (0..paquets.len()).filter(|&k| paquets[k].0 == g.salarie).collect();
        let a_partir = siens.iter().copied().filter(|&k| paquets[k].2.iter().map(premier_mois).min().is_some_and(|x| x >= m)).min_by_key(|&k| paquets[k].2.iter().map(premier_mois).min());
        match a_partir.or_else(|| siens.last().copied()) {
            Some(k) => paquets[k].2.push(g),
            None => paquets.push((g.salarie.clone(), None, vec![g])),
        }
    }
    for (salarie, _, mut gs) in paquets {
        gs.sort_by_key(premier_mois);
        let paies: Vec<PaieLue> = gs.iter().flat_map(|g| g.paies.iter().cloned()).collect();
        let declarees: Vec<&PaieLue> = paies.iter().filter(|p| !declaree_par_bulletin(p)).collect();
        // Son debut est celui que la DSN declare, sinon le plus tot de ses groupes.
        let premiere = declarees.iter().find_map(|p| p.paie.periode).or_else(|| gs.iter().filter_map(|g| g.periode).min());
        // Sa fin est celle que la DSN declare ; un bulletin ne paie que son mois, il ne dit pas quand le contrat finit.
        let fin = declarees.last().and_then(|p| p.paie.periode).and_then(|o| o.fin());
        let periode = match (premiere, fin) {
            (Some(o), Some(f)) => Some(o.sans_fin().fermee_au(f)?.into()),
            (Some(o), None) => Some(o.sans_fin()),
            (None, _) => None,
        };
        // Le contrat entier : ce qu'un bulletin atteste de son seul mois reste a la paie de ce mois.
        let mut contrat = gs.iter().rev().find_map(|g| g.contrat.clone());
        if let Some(c) = contrat.as_mut().filter(|_| gs.len() > 1) {
            au_contrat_entier(&mut c.contrat);
        }
        autres.push(Groupe { salarie, periode, contrat, paies });
    }
    let mut out: Vec<Neuf> = autres
        .into_iter()
        .map(|g| -> R<Neuf> {
            let dates = g.contrat.iter().filter_map(|c| c.contrat.importe_le).chain(g.paies.iter().filter_map(|p| p.paie.importe_le));
            // Le jour ou ses pieces ont ete reprises ; des pieces que rien ne date sont reprises par cet import, aujourd'hui.
            let le = match dates.min() {
                Some(l) => l,
                None => aujourdhui,
            };
            let numero = numero_de(&g);
            let paies = g.paies.iter().map(|p| (p.mois.clone(), p.paie.clone())).collect();
            let pieces = Pieces { le, contrat: g.contrat.map(|c| c.contrat), paies };
            let carte = engagement::saisie::Carte {
                // Les lignes que l'ecriture garde portent la fiche de leur NIR (`ecrire` : `par_nir`) ; une ligne sans elle
                // ne fait pas d'engagement.
                salarie: Some(g.salarie.clone().ok_or_else(|| ::engagement::carte::manque(::engagement::saisie::Champ::Salarie))?),
                debut: g.periode.map(|o| o.debut()),
                fin: g.periode.and_then(|o| o.fin()),
                numero,
                ..Default::default()
            };
            Ok(Neuf { carte, pieces })
        })
        .collect::<R<_>>()?;
    out.sort_by(|a, b| {
        let k = |e: &Neuf| ((e.carte.debut.clone(), e.carte.fin.clone()), e.carte.salarie.clone());
        k(a).cmp(&k(b))
    });
    Ok((out, dits))
}

/// LE CONTRAT ENTIER, que plusieurs pieces d'un mois chacune attestent : ce que chacune compte de son seul mois (ses
/// compteurs, son brut) et sa page restent a la paie de ce mois.
fn au_contrat_entier(a: &mut engagement::importe::ContratAtteste) {
    (a.fichier, a.page, a.numero_bulletin) = (None, None, None);
    (a.heures, a.cachets, a.jours, a.brut) = (None, None, None, None);
}

// ------------------------------------------------------------------ l'ecriture

/// Ce qu'une ecriture a fait.
struct Ecrit {
    fichiers: Vec<PathBuf>,
    contrats_aem: usize,
    contrats_bulletins: usize,
    contrats_certificats: usize,
    contrats_aem_pdf: usize,
    /// LES CONTRATS QUE L'HISTORIQUE GAGNE, comptes comme `importation-etat` les compte (les engagements importes qui
    /// portent un contrat atteste, `engagement::importe::contrats_lus`, apres l'ecriture moins avant) : une piece et la
    /// DSN qui disent le meme contrat font un seul engagement (`engagements_importes`), et les blocs ci-dessus comptent
    /// chacune.
    contrats: usize,
    paies: usize,
    restent_a_creer: usize,
    /// Les fiches existantes completees.
    completees: usize,
    avertissements: Vec<String>,
    /// Les paies declarees que cet import apporte : (mois, salarie, numero declare).
    arrivees: HashSet<(Mois, IdSalarie, NumeroContrat)>,
}

impl Ecrit {
    fn rien(&self) -> bool {
        self.restent_a_creer == 0 && self.completees == 0 && self.contrats_aem == 0 && self.contrats_bulletins == 0 && self.contrats_certificats == 0 && self.contrats_aem_pdf == 0 && self.paies == 0
    }
}

/// Ecrit ce que l'apercu `imp` annonce : les fiches (et leur place dans `reponse`), puis les engagements importes
/// (`engagements_importes` : les contrats des AEM et des bulletins, les paies versees).
fn ecrire(ctx: &Contexte, imp: &mut crate::import::Apercu, note: &str, matricules: &crate::importation::matricules::Matricules) -> R<Ecrit> {
    // LES MATRICULES QUE LA DSN QUI ARRIVE DECLARE, en une fois, avant les fiches neuves : celle que la DSN cree avec le
    // matricule qu'une fiche cede le trouve libre (`importation::matricules`). Les fiches s'ecrivent face a ce qui est
    // alors sur le disque ; chaque fiche neuve recoit le matricule que `prevoir` lui a decide.
    let d_office = matricules.poser(&mut imp.a_creer, &mut imp.a_completer)?;
    let relu;
    let ctx = if matricules.ecrit() {
        matricules.ecrire(ctx, note)?;
        relu = mur::relu(ctx)?.au(&ctx.lue_au)?;
        &relu
    } else {
        ctx
    };
    let aujourdhui = ctx.date;
    let reponse = &mut imp.reponse;
    // Les fiches, comme celles de l'ecran (`forcer` : une fiche importee avec des anomalies est ecrite quand meme).
    let mut ecrits: BTreeSet<PathBuf> = BTreeSet::new();
    let mut restent_a_creer = 0usize;
    for (a, d_office) in imp.a_creer.iter().zip(d_office) {
        let emplacement = match (a.donnees.nom(), a.rang) {
            (NomDeFiche::Entreprise, _) => reponse.entreprise.as_mut(),
            (NomDeFiche::Salarie, Some(i)) => reponse.salaries.get_mut(i),
            (NomDeFiche::Spectacle, Some(i)) => reponse.spectacles.get_mut(i),
            (NomDeFiche::Salarie | NomDeFiche::Spectacle, None) => None,
        };
        // UNE FICHE DE SALARIE QUI REFUSE DE S'ECRIRE RESTE DE COTE, ELLE SEULE (« Ce qui ne rentre pas fait un incident, et
        // on avise ») : sans elle, ses pieces ne se rattachent a rien (`a_ecrire` : `par_nir`), et le reste de l'import se
        // fait. Seul le refus ordinaire de cette fiche la met de cote ; une panne (le disque, un fichier abime, un defaut du
        // logiciel) arrete l'import, comme le refus d'une fiche dont le reste depend (l'employeur, un spectacle).
        let (fiche, anomalies, emplacement) = match (crate::importation::fiches::ecrire_fiche(ctx, &a.donnees, &a.fautes, note, d_office), emplacement) {
            (Ok((fiche, anomalies)), emplacement) => (fiche, anomalies, emplacement),
            (Err(e), Some(emplacement)) if a.donnees.nom() == NomDeFiche::Salarie && refus_de_la_fiche(&e) => {
                emplacement.mettre_de_cote(FicheNonEcrite::PasCreee(e.phrase.to_string()));
                continue;
            }
            (Err(e), _) => return Err(e),
        };
        let Some(emplacement) = emplacement else {
            restent_a_creer += 1;
            continue;
        };
        emplacement.fiche = fiche;
        emplacement.etat = EtatFiche::Creee;
        emplacement.anomalies = anomalies;
        ecrits.insert(ctx.racine.join(socle::fichiers::CONFIG).join(fichier_de(a.donnees.nom())));
    }
    // Les fiches qui existent : ce qui y est vide ou « A COMPLETER » (`import::completer`), rien d'autre.
    let mut completees = 0usize;
    for a in &imp.a_completer {
        let emplacement = match &a.fiche {
            FicheNommee::Entreprise => reponse.entreprise.as_mut(),
            FicheNommee::Salarie(_) => reponse.salaries.iter_mut().find(|e| e.fiche.nommee() == Some(&a.fiche)),
            FicheNommee::Spectacle(_) => reponse.spectacles.iter_mut().find(|e| e.fiche.nommee() == Some(&a.fiche)),
        };
        // UNE FICHE QUI EXISTE ET REFUSE CE QUE L'IMPORT Y AJOUTE reste telle qu'elle est, elle seule, et le dit ; ses
        // pieces s'y rattachent comme avant (comme ci-dessus, une panne arrete l'import).
        let (faits, emplacement) = match (crate::importation::fiches::completer_fiche(ctx, &a.fiche, &a.champs), emplacement) {
            (Ok(f), emplacement) => (f, emplacement),
            (Err(e), Some(emplacement)) if refus_de_la_fiche(&e) => {
                emplacement.garder_telle_quelle(FicheNonEcrite::PasCompletee(e.phrase.to_string()));
                continue;
            }
            (Err(e), _) => return Err(e),
        };
        if !faits.est_dite() {
            continue;
        }
        if let Some(e) = emplacement {
            e.etat = EtatFiche::Completee;
            e.completer.retain(|c| faits.valeur_ecrite(c.champ).is_some());
        }
        ecrits.insert(ctx.racine.join(socle::fichiers::CONFIG).join(fichier_de(a.fiche.nom())));
        completees += 1;
    }
    crate::fiches::dater_licences_suivantes(ctx, &imp.licences, Some(note))?;
    let mut fichiers: Vec<PathBuf> = ecrits.into_iter().collect();
    let mut avertissements: Vec<String> = Vec::new();

    // Les engagements importes, avec les fiches telles qu'elles sont MAINTENANT.
    let frais = mur::contexte(&ctx.racine, None)?;
    let par_nir = fiches_par_nir(&frais);
    let le = aujourdhui;
    let AEcrire { importes_avant_vide, engagements, contrats_avant, comptes, mut par_cle, avant } = a_ecrire(ctx, imp, &|n| Ok(par_nir.get(n).cloned()), le)?;
    let compte = |bloc: BlocDImport| -> usize { comptes.iter().filter(|(b, _)| **b == bloc).map(|(_, n)| *n).sum() };
    let (contrats_aem, contrats_bulletins, contrats_certificats, contrats_aem_pdf) =
        (compte(BlocDImport::Declarations), compte(BlocDImport::Bulletins), compte(BlocDImport::Certificats), compte(BlocDImport::AemPdf));
    // LES PAIES QU'UNE DSN DECLARE ET QUE CET IMPORT APPORTE : celles d'une DSN qui arrive (`nature::la_dsn_fait_foi`) ;
    // l'import rejoue sur le meme dossier n'en apporte aucune.
    let arrivees: HashSet<(Mois, IdSalarie, NumeroContrat)> =
        par_cle.keys().filter(|k| !avant.contains_key(*k)).filter_map(|(m, s, c)| Some((*m, s.clone()?, c.numero_declare()?.clone()))).collect();
    let ambigues = rapprocher(&mut par_cle);
    if ambigues > 0 {
        avertissements.push(format!(
            "{} du même contrat que plusieurs paies déclarées en DSN : aucune n'est rapprochée, les engagements importés restent côte à côte, à regarder.",
            socle::ecran::compte(ambigues, "paie lue sur un bulletin seul est", "paies lues sur un bulletin seul sont")
        ));
    }
    let mut neuves = avant.keys().filter(|k| !par_cle.contains_key(*k)).count();
    for (k, v) in &par_cle {
        if avant.get(k).map(PaieLue::sans_date_d_import) != Some(v.sans_date_d_import()) {
            neuves += 1;
        }
    }
    // Un contrat de l'historique que le registre change (un certificat relu) s'ecrit aussi.
    let mut contrats = 0;
    if contrats_aem + contrats_bulletins + contrats_certificats + contrats_aem_pdf + neuves > 0 || !imp.contrats_changes.is_empty() || importes_avant_vide {
        let (importes, dits) = engagements_importes(engagements, par_cle.into_values().collect(), le)?;
        crate::importation::incident::noter_les_contrats_dits_autrement(ctx, &dits);
        contrats = contrats_gagnes(&importes, contrats_avant);
        for p in engagement::importe::ecrire_tous(&ctx.lu, importes, &ctx.aujourdhui)? {
            fichiers.push(p);
        }
    }
    Ok(Ecrit { fichiers, contrats_aem, contrats_bulletins, contrats_certificats, contrats_aem_pdf, contrats, paies: neuves, restent_a_creer, completees, avertissements, arrivees })
}

/// Le salarie de chaque fiche de `ctx`, par son NIR.
fn fiches_par_nir(ctx: &Contexte) -> HashMap<droit::fiche::Nir, IdSalarie> {
    let mut par_nir: HashMap<droit::fiche::Nir, IdSalarie> = HashMap::new();
    for (cle, s) in &ctx.salaries {
        if let Some(n) = s.nir.dite() {
            par_nir.insert(n.clone(), cle.clone());
        }
    }
    par_nir
}

/// LES CONTRATS QUE L'HISTORIQUE GAGNE, comptes comme `importation-etat` les compte : les engagements importes qui
/// portent un contrat atteste (ceux que `engagement::importe::contrats_lus` relira), moins ceux d'avant.
fn contrats_gagnes(importes: &[engagement::importe::Neuf], contrats_avant: usize) -> usize {
    importes.iter().filter(|e| e.pieces.contrat.is_some()).count().saturating_sub(contrats_avant)
}

/// CE QUE L'APERCU `imp` FERAIT DE L'HISTORIQUE IMPORTE, sans rien ecrire : les contrats attestes et les paies versees,
/// face a ce que l'import a deja ecrit, chaque piece rattachee a sa fiche par son NIR (`fiche_de`). L'ecriture
/// (`ecrire`) et l'apercu (`contrats_a_l_apercu`) le lisent tous deux : l'apercu dit ce que l'ecriture fera.
struct AEcrire {
    /// Rien n'est encore importe.
    importes_avant_vide: bool,
    engagements: Vec<ContratLu>,
    contrats_avant: usize,
    /// Les contrats retenus, comptes par bloc du compte rendu.
    comptes: HashMap<BlocDImport, usize>,
    /// Les paies, par leur cle, apres l'apercu ; et avant.
    par_cle: BTreeMap<(socle::mois::Mois, Option<IdSalarie>, CleDePaieVersee), PaieLue>,
    avant: BTreeMap<(socle::mois::Mois, Option<IdSalarie>, CleDePaieVersee), PaieLue>,
}

fn a_ecrire(ctx: &Contexte, imp: &crate::import::Apercu, fiche_de: &dyn Fn(&droit::fiche::Nir) -> R<Option<IdSalarie>>, le: socle::date::Jour) -> R<AEcrire> {
    // CE QUE L'IMPORT A DEJA ECRIT, relu de ses engagements importes : les contrats attestes, les paies versees.
    let importes_avant_vide = engagement::importe::tous(&ctx.lu)?.is_empty();
    let mut engagements: Vec<ContratLu> = engagement::importe::contrats_lus(&ctx.lu)?.into_iter().map(ContratRelu::a_l_apercu).collect();
    let contrats_avant = engagements.len();
    // LES CONTRATS QUE L'IMPORT RETIENT (`import::attestes` en a decide), rattaches par NIR a la fiche, comptes par bloc
    // du compte rendu.
    // Ce que le registre change aux contrats de l'historique : reduit, ou retire.
    for (avant, apres) in &imp.contrats_changes {
        if let Some(i) = engagements.iter().position(|e| e == avant) {
            match apres {
                Some(l) => engagements[i] = l.clone(),
                None => {
                    engagements.remove(i);
                }
            }
        }
    }
    let mut comptes: HashMap<BlocDImport, usize> = HashMap::new();
    for (nir, ligne, bloc) in &imp.contrats_attestes {
        let Some(cle) = fiche_de(nir)? else { continue };
        let mut e = ligne.clone();
        e.salarie = Some(cle);
        e.contrat.importe_le = Some(le);
        engagements.push(e);
        *comptes.entry(*bloc).or_default() += 1;
    }

    // LES PAIES : on remplace ligne a ligne par la cle (mois, salarie, contrat). Une ligne de DSN qui arrive sur une ligne
    // completee par un bulletin garde ce que le bulletin a ecrit ; une paie de bulletin seul s'efface devant la paie
    // declaree qu'elle complete (`rapprocher`).
    let mut par_cle: BTreeMap<(socle::mois::Mois, Option<IdSalarie>, CleDePaieVersee), PaieLue> = BTreeMap::new();
    for x in crate::import::paies_historique(ctx)? {
        let x = x.a_l_apercu();
        par_cle.insert(x.cle(), x);
    }
    let avant = par_cle.clone();
    for x in &imp.paies {
        let Some(cle) = x.paie.nir.as_ref().map(fiche_de).transpose()?.flatten() else { continue };
        let mut x = x.clone();
        x.salarie = Some(cle);
        x.paie.importe_le = Some(le);
        let k = x.cle();
        if let Some(a) = par_cle.get(&k).filter(|a| porte_un_bulletin(a) && !porte_un_bulletin(&x)) {
            completer_par(&mut x.paie, &a.paie.clone());
        }
        // Ce que la compagnie a dit d'une paie (ce que ses pieces taisaient) n'est pas une piece : la paie relue le garde, et
        // une piece qui le dit maintenant fait foi (`PaieVersee::chiffres`).
        if let Some(a) = par_cle.get(&k) {
            x.paie.brut_dit = x.paie.brut_dit.or(a.paie.brut_dit);
            x.paie.base_csg_dite = x.paie.base_csg_dite.or(a.paie.base_csg_dite);
            x.paie.base_cotisations_dite = x.paie.base_cotisations_dite.or(a.paie.base_cotisations_dite);
        }
        par_cle.insert(k, x);
    }
    Ok(AEcrire { importes_avant_vide, engagements, contrats_avant, comptes, par_cle, avant })
}

/// LES CONTRATS QUE L'HISTORIQUE GAGNERAIT, a l'apercu : ce que l'ecriture compterait (`ecrire`, `contrats_gagnes`), les
/// fiches a creer rattachees par leur NIR comme elles le seront. Rien ne s'ecrit.
pub(crate) fn contrats_a_l_apercu(ctx: &Contexte, imp: &crate::import::Apercu) -> R<usize> {
    let par_nir = fiches_par_nir(ctx);
    // LES FICHES QUE L'ECRITURE CREERA : celles de `a_creer`, toutes ecrites (`ecrire`). Un NIR qui n'a ni fiche ni fiche
    // a creer ne rattache rien, a l'apercu comme a l'ecriture (une fiche se complete par son NIR, `a_completer` : elle
    // n'en gagne jamais un).
    let a_creer: HashSet<&droit::fiche::Nir> = imp.a_creer.iter().filter_map(crate::import::ACreer::nir).collect();
    // Une fiche que l'import creerait n'a pas encore de cle : son NIR la tient, le temps de compter.
    let fiche_de = |n: &droit::fiche::Nir| -> R<Option<IdSalarie>> {
        match par_nir.get(n) {
            Some(cle) => Ok(Some(cle.clone())),
            None if a_creer.contains(n) => IdSalarie::lire(&n.to_string()).map(Some),
            None => Ok(None),
        }
    };
    let AEcrire { engagements, contrats_avant, mut par_cle, .. } = a_ecrire(ctx, imp, &fiche_de, ctx.date)?;
    rapprocher(&mut par_cle);
    let (importes, _) = engagements_importes(engagements, par_cle.into_values().collect(), ctx.date)?;
    Ok(contrats_gagnes(&importes, contrats_avant))
}

// ------------------------------------------------------------------ la route

/// LES MOIS IMPORTES SONT DECLARES S'ILS L'ONT ETE : les depots DSN que les retours deja releves attestent
/// entrent au journal avec l'historique, pour qu'un mois tenu avant ne se dise pas « en retard »
/// (`reprise_journal::reprendre_les_depots`). Rend le nombre de depots repris.
fn depots_attestes_au_journal(ctx: &Contexte) -> R<usize> {
    let qui = compagnie::INTERFACE.to_string();
    compagnie::incidents::noter_ceux_des_retours(&ctx.racine, envois::reprise_journal::reprendre_les_depots(ctx, &qui))
}


/// LES ECARTS DE CALCUL PARTENT A CHAQUE IMPORT (`import::ecarts`), lus avec les fiches telles que l'import les a
/// ecrites ; rien ne s'en dit a l'ecran.
fn rapporter_les_ecarts(frais: &Contexte) -> R<usize> {
    import::ecarts::rapporter(frais)
}
fn avertissement_differents(differents: &[String], ou: &str) -> String {
    format!(
        "{} de {} : même nom qu'un fichier déjà copié, autre contenu ; la copie est gardée telle quelle, à comparer à la main ({}).",
        socle::ecran::compte(differents.len(), "fichier", "fichiers"),
        ou,
        differents.iter().take(5).cloned().collect::<Vec<_>>().join(", ")
    )
}

/// L'EFFECTIF QUE LES PIECES REPRISES DISENT, ecrit dans `config/effectifs.json` : celui de chaque annee que leurs paies
/// donnent (`engagement::effectif_repris`).
pub(crate) fn poser_l_effectif_repris(ctx: &Contexte) -> R<()> {
    let repris = engagement::effectif_repris::effectifs_repris(ctx)?;
    envois::releve_retours::poser_les_repris(&ctx.racine, ctx.effectifs_ecrits()?, &repris, ctx.aujourdhui)
}

/// Ou l'import du dossier copie ce qu'il reprend.
fn dossier_bulletins(ctx: &Contexte) -> PathBuf {
    import::mois::dossier_des_bulletins(&ctx.racine)
}

/// La copie de ce que le dossier lu reprend, dans `historique/bulletins/`, sous le nom de sa copie. RIEN NE S'ECRASE :
/// un fichier deja copie et identique est laisse ; un autre contenu sous le meme nom est laisse aussi, et SIGNALE (il
/// n'est pas repris). Rend le compte, et les noms des copies faites ou deja la.
fn copier_repris(ctx: &Contexte, lu: &crate::importation::bulletins::DossierLu) -> R<(Copie, Vec<NomDeFichier>)> {
    let dossier = dossier_bulletins(ctx);
    let (mut differents, mut noms): (Vec<String>, Vec<NomDeFichier>) = (Vec::new(), Vec::new());
    for (i, nom) in &lu.copies {
        let source = &lu.tri.fichiers[*i].disque;
        let cible = dossier.join(nom);
        if cible.exists() {
            let a = disque::fichiers::octets(source).map_err(|e| en_os(&e, source))?;
            let b = disque::fichiers::octets(&cible).map_err(|e| en_os(&e, &cible))?;
            if a == b {
                noms.push(nom.clone());
            } else {
                differents.push(nom.to_string());
            }
            continue;
        }
        std::fs::create_dir_all(&dossier).map_err(|e| en_os(&e, &dossier))?;
        std::fs::copy(source, &cible).map_err(|e| en_os(&e, source))?;
        noms.push(nom.clone());
    }
    Ok((Copie { differents, dossier }, noms))
}

/// `importer` : la boite aux lettres `import/` de la compagnie -- la copie de ce qui est repris, l'apercu des seules
/// copies, l'ecriture. `choisie` : l'entreprise des pieces que la compagnie dit etre, quand les pieces en portent
/// plusieurs et que rien d'autre ne le dit (`import::la_compagnie_dite`, controlee sur le dossier lu avant d'ecrire) ;
/// elle fait la reference de l'import, et la fiche Employeur s'ecrit avec le reste, par l'import.
pub(crate) fn importer(ctx: &Contexte, choisie: Option<&crate::import::EntrepriseChoisie>) -> R<Importation> {
    let aujourdhui = ctx.date;
    let dossier = crate::import::boite_d_import(ctx)?;
    // CE QUI EST PARTI D'ICI, que le journal dit, lu une fois pour le geste : il garde les matricules et les valeurs des
    // contrats qu'il a declares. Les depots que l'import reprend au journal (`depots_attestes_au_journal`) n'y changent
    // rien : leurs lignes ne portent aucune version d'engagement (`envois::reprise_journal`), et rien n'est parti d'eux
    // pour un engagement (`envois::journal::departs_des_lignes`).
    let departs = envois::journal::lu(&ctx.racine)?.departs;
    // 1. Le dossier tel qu'il est : son compte rendu (pour l'ecran), et la copie de ce qu'il reprend. 2. D'ABORD LA
    // COPIE, ENSUITE L'APERCU : celui des seules pieces copiees dans `historique/bulletins/`, telles que leurs copies les
    // donnent ; c'est lui qui s'ecrit.
    let ((tri, copie), mut imp) = crate::importation::bulletins::lire_pour_l_import(ctx, &dossier, choisie, |lu| {
        crate::import::la_compagnie_dite(ctx, lu.reference.as_ref(), &lu.a_dire, choisie)?;
        let (copie, noms) = copier_repris(ctx, &lu)?;
        crate::importation::incident::noter_les_non_lus(ctx, &lu)?;
        let ou = copie.dossier.clone();
        Ok(((lu.ap.reponse.tri, copie), ou, noms))
    })?;

    // Le compte rendu est celui du dossier lu (`tri`) : ses chemins, ses fichiers non repris (l'apercu des copies ne les voit pas).
    if !copie.differents.is_empty() {
        imp.reponse.avertissements.push(avertissement_differents(&copie.differents, "ce dossier"));
    }
    imp.reponse.tri = tri;
    let note = format!("Repris par l'import le {}", aujourdhui.jj_mm_aaaa());
    // Ce que l'import fera des matricules se decide sur ce qui s'ecrit : l'apercu des copies, pas le dossier depose
    // (une piece que la copie ecarte n'y est plus).
    let matricules = crate::importation::matricules::prevoir(ctx, &imp, &departs)?;
    let e = ecrire(ctx, &mut imp, &note, &matricules)?;
    let mut reponse = imp.reponse;
    reponse.avertissements.extend(e.avertissements.iter().cloned());
    // CE QUE L'IMPORT N'A PAS ECRIT D'UNE FICHE, a l'apercu (`bulletins::ecarter_les_sans_nom`) ou a l'ecriture :
    // l'editeur le recoit.
    let non_ecrites: Vec<FicheNonEcrite> =
        reponse.entreprise.iter().chain(&reponse.salaries).chain(&reponse.spectacles).filter_map(|f| f.non_ecrite.clone()).collect();
    crate::importation::incident::noter_les_fiches_non_ecrites(ctx, &non_ecrites)?;
    let de_cote = reponse.salaries.iter().filter(|f| f.etat == EtatFiche::DeCote).count();
    reponse.contrats_nouveaux = e.contrats_aem;
    reponse.contrats_gagnes = e.contrats;
    reponse.bulletins.contrats_nouveaux = e.contrats_bulletins;
    if let Some(c) = reponse.certificats.as_mut() {
        c.contrats_nouveaux = e.contrats_certificats;
    }
    if let Some(c) = reponse.aem_pdf.as_mut() {
        c.contrats_nouveaux = e.contrats_aem_pdf;
    }
    reponse.rien_a_faire = e.rien() && non_ecrites.is_empty();
    reponse.ecrit = true;
    reponse.fichiers = e.fichiers;
    // Les depots DSN que les retours deja releves attestent entrent au journal.
    depots_attestes_au_journal(ctx)?;
    // Ce que les DSN reprises disent de la configuration hors de la fiche (le taux AT/MP, les organismes), lu avec les
    // fiches telles que l'import les a ecrites.
    let frais = mur::relu(ctx)?;
    // LES RUBRIQUES DES PAIES REPRISES SE CLASSENT tout de suite (`engagement::proposees::RubriquesDesPaies::classer`),
    // sans attendre une DSN d'ici ; s'il ne se refait pas, l'import reste fait et le dit.
    if let Err(e) = engagement::proposees::RubriquesDesPaies::classer(&frais.lu) {
        reponse.avertissements.push(format!("Le classement des rubriques ne s'est pas refait : {}", e.phrase));
    }
    // L'EFFECTIF QUE LES PIECES REPRISES DISENT s'ecrit tout de suite, sous ce qu'un 118 ou la compagnie a ecrit
    // (`envois::releve_retours::poser_les_repris`) : chaque paie le lit, et la comparaison des paies reprises aussi.
    if let Err(e) = poser_l_effectif_repris(&frais) {
        reponse.avertissements.push(format!("L'effectif des paies reprises ne s'est pas écrit : {}", e.phrase));
    }
    let mut faits = crate::importation::parametrage::parametrer(&frais);
    // La nature des contrats repris des permanents, quand leur DSN reprise la dit.
    faits.extend(crate::importation::nature::dire_depuis_les_dsn(&ctx.lu, &ctx.date)?);
    reponse.parametrage = faits;
    // Ce qu'une DSN qui arrive declare d'un contrat de permanent autrement que sa carte : elle fait foi, tant que rien
    // n'est parti d'ici.
    reponse.dsn_fait_foi = crate::importation::nature::la_dsn_fait_foi(&ctx.lu, &e.arrivees, &departs)?;
    let compte = |s: import::reponse::SortDeLaValeur| reponse.dsn_fait_foi.iter().filter(|v| v.sort == s).count();
    let matricules_dits = matricules.dire(true);
    let remplacees = match compte(import::reponse::SortDeLaValeur::Remplacee) {
        0 => String::new(),
        1 => " La DSN reprise fait foi : une valeur d'un contrat repris est remplacée par ce qu'elle déclare.".to_string(),
        n => format!(" La DSN reprise fait foi : {} valeurs de contrats repris sont remplacées par ce qu'elle déclare.", n),
    };
    let gardees = match compte(import::reponse::SortDeLaValeur::DejaDeclaree) {
        0 => String::new(),
        1 => " Une valeur que la DSN reprise déclare autrement est gardée : l'engagement est déjà validé ou déclaré d'ici.".to_string(),
        n => format!(" {} valeurs que la DSN reprise déclare autrement sont gardées : leurs engagements sont déjà validés ou déclarés d'ici.", n),
    };
    let remplacees = remplacees + &gardees + &matricules_dits;
    // Les matricules (`importation::matricules`), tels que l'import les a poses.
    matricules.montrer(&mut reponse, &imp.a_creer);
    // Ce que l'ecran dit de l'import fait, et sa couleur : l'ecriture a eu lieu, c'est fait (ce qui reste a dire a ses
    // propres lignes : la nature des contrats repris, « Pour demarrer »).
    let ecrite = |f: &import::reponse::FicheImportee| matches!(f.etat, EtatFiche::Creee | EtatFiche::Completee);
    let de = |l: &[import::reponse::FicheImportee]| l.iter().filter(|f| ecrite(f)).count();
    // Les fiches ecrites, par sorte : l'entreprise, les salaries, les spectacles.
    let mut fiches: Vec<String> = Vec::new();
    if reponse.entreprise.as_ref().is_some_and(ecrite) {
        fiches.push("l'employeur".into());
    }
    if de(&reponse.salaries) > 0 {
        fiches.push(socle::ecran::compte(de(&reponse.salaries), "salarié", "salariés"));
    }
    if de(&reponse.spectacles) > 0 {
        fiches.push(socle::ecran::compte(de(&reponse.spectacles), "spectacle", "spectacles"));
    }
    // UN SPECTACLE SANS TITRE (`completer::A_COMPLETER`) : les bulletins en proposent un a valider
    // (la note `titre_propose`), ou les pieces ne portent que son numero d'objet ; le contrat imprime le titre, la phrase
    // le dit. Lu dans les fiches telles que l'import les a ecrites.
    let (mut proposes, mut sans_titre) = (0, 0);
    let frais = mur::relu(ctx)?;
    {
        for sp in frais.spectacles.values().filter(|sp| !sp.archivee()) {
            if sp.titre.portee().is_some_and(|t| t.trim().eq_ignore_ascii_case(import::proposee::A_COMPLETER)) {
                if sp.titre_propose.as_deref().is_some_and(|t| !t.is_empty()) {
                    proposes += 1;
                } else {
                    sans_titre += 1;
                }
            }
        }
    }
    let spectacles = |n: usize| socle::ecran::compte(n, "spectacle", "spectacles");
    let titres = match (proposes, sans_titre) {
        (0, 0) => String::new(),
        (p, 0) => format!(" Titre à valider pour {}, proposé d'après les bulletins (Pour démarrer).", spectacles(p)),
        (0, s) => format!(" Titre à dire pour {} : les pièces ne portent que le numéro d'objet (Pour démarrer).", spectacles(s)),
        (p, s) => format!(" Titre à dire pour {}, dont {} d'après les bulletins (Pour démarrer).", spectacles(p + s), socle::ecran::compte(p, "proposé", "proposés")),
    };
    // LES SALARIES CREES ARCHIVES (`import::derniere_piece`) : aucune piece ne les porte dans les vingt-quatre derniers mois.
    let archives = reponse.salaries.iter().filter(|f| f.etat == EtatFiche::Creee && f.donnees.salarie().is_some_and(|s| s.actif == Some(false))).count();
    let archives = match archives {
        0 => String::new(),
        1 => " Un salarié créé est archivé : aucune pièce ne le paie depuis plus d'un an.".to_string(),
        n => format!(" {} salariés créés sont archivés : aucune pièce ne les paie depuis plus d'un an.", n),
    };
    // LES INDIVIDUS MIS DE COTE (`importation::identite`) : rien d'eux n'est repris, la phrase le dit, et chacun sa
    // question.
    let en_question = reponse.dire_les_identites();
    let de_cote = match de_cote {
        0 => String::new(),
        1 => " Un salarié reste de côté, avec ses pièces : elles restent dans le dossier d'import.".to_string(),
        n => format!(" {} salariés restent de côté, avec leurs pièces : elles restent dans le dossier d'import.", n),
    };
    reponse.dire();
    let b = &reponse.bulletins;
    let repris = match reponse.rien_a_faire {
        true => crate::ouverture::phrases::IMPORT_RIEN.to_string(),
        false => format!(
            "Repris : {}, {} ; fiches écrites : {}",
            socle::ecran::compte(e.contrats, "contrat", "contrats"),
            socle::ecran::compte(b.paies_nouvelles + b.paies_completees, "bulletin", "bulletins"),
            if fiches.is_empty() { "aucune".to_string() } else { fiches.join(", ") }
        ),
    };
    reponse.phrase = socle::phrase!(
        "{}.{}{}{}{}{}",
        repris,
        de_cote,
        archives,
        titres,
        en_question,
        remplacees
    );
    reponse.fait();
    rapporter_les_ecarts(&frais)?;
    // L'alerte CASC-SVP lit les engagements et les fiches que l'import vient d'ecrire, comme la regularisation ; en
    // dernier, pour que son erreur ne saute aucune etape de l'import.
    if let Some(alerte) = alerte_apres_import(&frais)? {
        reponse.avertissements.push(alerte);
    }
    Ok(reponse)
}
