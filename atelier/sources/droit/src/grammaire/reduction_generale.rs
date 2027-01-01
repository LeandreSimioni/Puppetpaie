//! LA REDUCTION GENERALE QUE LES TEXTES DISENT : sa formule, ses valeurs, le SMIC qu'elle retient.

use super::formule_ecrite::{FormuleEcrite, NomDeValeur, ValeurDeFormule};
use super::mesures::notion;
use super::seuils::Effet;
use super::{Calculs, Lecteur, Lu, MotCalcule, MotDeLaPaie, Qui, Regle};
use crate::forme_bareme::reduction::AssietteDuFnal;
use crate::mots::{NomDeCotisation, NomDeNotion, RedactionDeLaReduction};
use crate::source::{Fondement, Source};
use socle::conditions::CaisseDesConges;
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Coefficient, Montant, NonNul, Smic, Taux};

/// LES VALEURS QUI FONT LE PLUS HAUT COEFFICIENT (T, ou Tmin et Tdelta), et la phrase qui les dit.
#[derive(Debug, Clone)]
pub struct ValeursDeLaReduction {
    nommees: Vec<(NomDeNotion, Coefficient)>,
    source: Fondement,
}

impl ValeursDeLaReduction {
    fn ensemble(&self) -> Coefficient {
        self.nommees.iter().map(|(_, v)| *v).sum()
    }
}

/// CE QUI CHANGE pour un salarie dont une caisse paie les conges.
#[derive(Debug, Clone)]
struct PourUneCaisse {
    formule: FormuleEcrite,
    lettres: [(char, Coefficient); 2],
}

/// QUI RECOUVRE L'ASSURANCE CHOMAGE : l'Urssaf, ou France Travail, par exception.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecouvrementDuChomage {
    ParLUrssaf,
    ParFranceTravail,
}

/// LA REDUCTION A COMPTER D'UN JOUR.
#[derive(Debug, Clone)]
pub struct ReductionDeLaLoi {
    a_compter_du: Jour,
    formule: FormuleEcrite,
    /// Celles de chaque taux de la contribution au logement.
    valeurs: Vec<(AssietteDuFnal, ValeursDeLaReduction)>,
    puissance: Option<Coefficient>,
    /// Tant de fois le SMIC : a ce salaire, plus de reduction.
    plafond: Option<Coefficient>,
    pub smic_au: Jour,
    caisse: PourUneCaisse,
    pub taux_de_la_retraite: Taux,
    textes: RedactionDeLaReduction,
}

impl socle::valeur_de_texte::Regle for ReductionDeLaLoi {}

impl ReductionDeLaLoi {
    fn valeurs(&self, fnal: AssietteDuFnal) -> R<&ValeursDeLaReduction> {
        self.valeurs.iter().find(|(f, _)| *f == fnal).map(|(_, v)| v).ok_or_else(|| socle::fichiers::absent("les valeurs de la réduction générale"))
    }

    fn coefficient_maximal(&self, fnal: AssietteDuFnal) -> R<Coefficient> {
        Ok(self.valeurs(fnal)?.ensemble())
    }

    /// Ce que sa formule donne, et le plus qu'elle peut donner.
    fn de_la_formule(&self, valeurs: &ValeursDeLaReduction, smic: Smic, remuneration: NonNul<Montant>, caisse: CaisseDesConges) -> R<(Coefficient, Coefficient)> {
        let des_lettres = |lettre: char| self.caisse.lettres.iter().find(|(l, _)| caisse.vraie() && *l == lettre).map(|(_, v)| *v);
        let valeur = |nom: &NomDeValeur| match nom {
            NomDeValeur::Lettre(l) => des_lettres(*l).map(ValeurDeFormule::Nombre),
            NomDeValeur::Dite(dite) if *dite == [Lu::Mot(MotDeLaPaie::Remuneration), Lu::Regle(Regle::Annuel), notion("brut")] => Some(ValeurDeFormule::Argent(remuneration.grandeur())),
            NomDeValeur::Dite(dite) if *dite == [notion("smic_d_un_an")] => Some(ValeurDeFormule::Argent(smic.montant())),
            NomDeValeur::Dite(dite) if *dite == [notion("valeur_p")] => self.puissance.map(ValeurDeFormule::Nombre),
            NomDeValeur::Dite(dite) => match &dite[..] {
                [Lu::Notion(n)] => valeurs.nommees.iter().find(|(nomme, _)| nomme == n).map(|(_, v)| ValeurDeFormule::Nombre(*v)),
                _ => None,
            },
        };
        let formule = if caisse.vraie() { &self.caisse.formule } else { &self.formule };
        match (formule.vaut(&valeur), des_lettres('b')) {
            (Some(ValeurDeFormule::Nombre(dit)), majore) => Ok((dit, majore.into_iter().fold(valeurs.ensemble(), |plus_haut, b| plus_haut * b))),
            _ => Err(socle::refus!("La formule de la réduction générale ne se calcule pas pour ce salaire.")),
        }
    }

    /// Le coefficient d'une remuneration, pour le SMIC des memes heures ; l'arrondi reste a faire.
    pub fn coefficient(&self, fnal: AssietteDuFnal, smic: Smic, remuneration: NonNul<Montant>, caisse: CaisseDesConges) -> R<Coefficient> {
        if self.plafond.is_some_and(|fois| remuneration.grandeur() >= smic.montant() * fois) {
            return Ok(Coefficient::ZERO);
        }
        let (dit, plus_haut) = self.de_la_formule(self.valeurs(fnal)?, smic, remuneration, caisse)?;
        Ok(dit.max(Coefficient::ZERO).min(plus_haut))
    }

    pub fn sources(&self, fnal: AssietteDuFnal, caisse: CaisseDesConges) -> R<Option<Fondement>> {
        let t = &self.textes;
        let dits = t.formule.iter().chain([&self.valeurs(fnal)?.source]).chain(&t.puissance).chain(&t.plafond).chain(&t.smic);
        Ok(Fondement::reunis(dits.chain(t.caisse.iter().filter(|_| caisse.vraie())).collect()))
    }

    /// Ce que l'Urssaf, l'assurance chomage et la retraite en recoivent : chaque recouvrement au rapport de la somme de ses taux, la
    /// retraite le reste.
    pub fn parts(&self, fnal: AssietteDuFnal, montant: Montant, chomage: Taux, recouvre: RecouvrementDuChomage) -> R<[Montant; 3]> {
        let maximum = self.coefficient_maximal(fnal)?.en_taux();
        let par_point = NonNul::de(maximum).map(|tous| montant.par(tous)).ok_or_else(|| socle::fichiers::absent("le coefficient le plus haut de la réduction générale"))?;
        let du = |taux: Taux| (par_point * taux).au_centime();
        let part_du_chomage = du(chomage);
        let urssaf = match recouvre {
            RecouvrementDuChomage::ParFranceTravail => du(maximum - chomage - self.taux_de_la_retraite),
            RecouvrementDuChomage::ParLUrssaf => du(maximum - self.taux_de_la_retraite) - part_du_chomage,
        };
        Ok([urssaf, part_du_chomage, montant - urssaf - part_du_chomage])
    }

    fn en_phrases(&self) -> Vec<String> {
        use socle::texte::virgule;
        let depuis = format!("à compter du {}", self.a_compter_du.jj_mm_aaaa());
        let nommee = |(nom, v): &(NomDeNotion, Coefficient)| format!("{} = {}", nom.as_str(), virgule(*v));
        let une = |(fnal, v): &(AssietteDuFnal, ValeursDeLaReduction)| format!("[réduction générale] {}, contribution au logement {} : {}", depuis, fnal.nom(), v.nommees.iter().map(nommee).collect::<Vec<_>>().join(", "));
        let plafond = self.plafond.map(|p| format!(", nulle à {} fois le SMIC", virgule(p)));
        let puissance = self.puissance.map(|p| format!(", P = {}", virgule(p)));
        let autres = format!(
            "[réduction générale] {}, SMIC du {}{} ; congés payés par une caisse, b = {} ; retraite complémentaire, {} %",
            depuis, self.smic_au.jj_mm_aaaa(), [puissance, plafond].into_iter().flatten().collect::<String>(), virgule(self.caisse.lettres[1].1), virgule(self.taux_de_la_retraite)
        );
        self.valeurs.iter().map(une).chain([autres]).collect()
    }
}

impl Calculs {
    pub fn reduction_de_la_loi(&self, jour: Jour) -> R<&ReductionDeLaLoi> {
        self.reductions_de_la_loi.iter().rfind(|r| r.a_compter_du <= jour).ok_or_else(|| socle::fichiers::absent("la réduction générale de ce jour"))
    }

    /// Les jours ou elle change.
    pub fn jours_de_la_reduction(&self) -> impl Iterator<Item = Jour> + '_ {
        self.reductions_de_la_loi.iter().map(|r| r.a_compter_du)
    }

    pub fn formules_de_la_reduction(&self) -> Vec<String> {
        self.reductions_de_la_loi.iter().flat_map(ReductionDeLaLoi::en_phrases).collect()
    }
}

impl Lecteur<'_> {
    /// Chaque redaction ne dit que ce qu'elle change de celle d'avant.
    pub(super) fn reductions_de_la_loi(&self) -> R<Vec<ReductionDeLaLoi>> {
        let mut lues: Vec<ReductionDeLaLoi> = Vec::new();
        for redaction in self.mots.reduction_de_la_loi.iter() {
            let entiere = match lues.last() {
                Some(avant) => redaction.par_dessus(&avant.textes),
                None => redaction.clone(),
            };
            let lue = self.reduction_de_la_loi(entiere)?;
            if lues.last().is_some_and(|avant| avant.a_compter_du >= lue.a_compter_du) {
                return Err(socle::refus!("Les rédactions de la réduction générale ne se suivent pas ({}).", lue.a_compter_du.jj_mm_aaaa()));
            }
            lues.push(lue);
        }
        Ok(lues)
    }

    fn reduction_de_la_loi(&self, textes: RedactionDeLaReduction) -> R<ReductionDeLaLoi> {
        fn la<'t>(t: &'t Option<Fondement>, quoi: &str) -> R<&'t Fondement> {
            t.as_ref().ok_or_else(|| socle::fichiers::absent(quoi))
        }
        let a_compter_du = self.jour_de_la_redaction(&textes.a_compter_du)?;
        let [formule] = self.sources_de::<1>(la(&textes.formule, "la formule de la réduction générale")?)?;
        let plafond = textes.plafond.as_ref().map(|t| self.plafond_de_la_reduction(t)).transpose()?;
        let smic_au = self.smic_retenu(la(&textes.smic, "le SMIC de la réduction générale")?, formule)?;
        if plafond.is_some_and(|(_, au)| au != smic_au) {
            return Err(self.faute(formule, "son SMIC n'est pas celui du salaire où la réduction s'arrête"));
        }
        let lue = ReductionDeLaLoi {
            a_compter_du,
            formule: self.formule_du_coefficient(formule)?,
            valeurs: self.valeurs_de_la_reduction(la(&textes.valeurs, "les valeurs de la réduction générale")?, la(&textes.logement, "les taux de la contribution au logement")?, a_compter_du)?,
            puissance: textes.puissance.as_ref().map(|t| self.puissance(t, formule)).transpose()?,
            plafond: plafond.map(|(fois, _)| fois),
            smic_au,
            caisse: self.pour_une_caisse(la(&textes.caisse, "la réduction générale d'un salarié dont une caisse paie les congés")?)?,
            taux_de_la_retraite: self.taux_de_la_retraite(la(&textes.retraite, "le taux de la retraite complémentaire")?, a_compter_du)?,
            textes: textes.clone(),
        };
        self.partage_de_la_reduction(la(&textes.partage, "le partage de la réduction générale")?)?;
        // Au SMIC, la formule donne le plus haut coefficient.
        let egales = |(a, b): (Coefficient, Coefficient)| a.a_decimales(10) == b.a_decimales(10);
        for (_, v) in &lue.valeurs {
            let un_euro = Smic::dit(Montant::UN_EURO);
            for caisse in [false, true] {
                if !lue.de_la_formule(v, un_euro, NonNul::une(), CaisseDesConges::si(caisse)).map(egales)? {
                    return Err(self.faute(formule, "au SMIC, elle ne donne pas la valeur maximale du coefficient"));
                }
            }
        }
        Ok(lue)
    }

    /// « ces dispositions entrent en vigueur le ... », « s'appliquent ... a compter du ... ».
    fn jour_de_la_redaction(&self, t: &Fondement) -> R<Jour> {
        let [s] = self.sources_de::<1>(t)?;
        let lus = self.lire(s)?;
        let jours = |lus: &[Lu]| lus.iter().filter_map(|l| if let Lu::Jour(j) = l { Some(*j) } else { None }).collect::<Vec<_>>();
        let i = lus.iter().position(|l| *l == Lu::Regle(Regle::Effet(Effet::Assujetti))).ok_or_else(|| self.faute(s, "elle ne dit pas à quoi elle s'applique"))?;
        match (&jours(&lus[i..])[..], &jours(&lus[..i])[..]) {
            ([jour], _) | ([], [jour]) => Ok(*jour),
            _ => Err(self.faute(s, "elle ne dit pas à compter de quel jour elle s'applique")),
        }
    }

    fn formule_du_coefficient(&self, s: &Source) -> R<FormuleEcrite> {
        match self.formule_ecrite(s)? {
            (calcule, formule) if calcule == [notion("coefficient")] => Ok(formule),
            _ => Err(self.faute(s, "sa formule n'est pas celle du coefficient")),
        }
    }

    /// « fixe a trois fois le montant du SMIC applicable au 1er janvier 2026 ».
    fn plafond_de_la_reduction(&self, t: &Fondement) -> R<(Coefficient, Jour)> {
        let [s] = self.sources_de::<1>(t)?;
        match &self.lire(s)?[..] {
            [Lu::Article(_), Lu::Nombre(n), Lu::Regle(Regle::Fois), Lu::Regle(Regle::LeSmic), Lu::SmicDu(jour)] => Ok((*n, *jour)),
            _ => Err(self.faute(s, "elle ne dit pas à combien de fois le SMIC la réduction générale s'arrête")),
        }
    }

    /// Ce qu'une phrase dit apres la formule, quand c'est la formule qui l'introduit (« Coefficient = […] Où : - la valeur P est … »).
    fn apres_la_formule(&self, s: &Source, formule: &Source) -> R<Vec<Lu>> {
        let lus = self.lire(s)?;
        Ok(match lus.strip_prefix(&self.lire(formule)?[..]) {
            Some(suite) => suite.to_vec(),
            None => lus,
        })
    }

    fn smic_retenu(&self, t: &Fondement, formule: &Source) -> R<Jour> {
        let [s] = self.sources_de::<1>(t)?;
        let lus = self.apres_la_formule(s, formule)?;
        let du_code = |l: &Lu| matches!(l, Lu::PrevuPar(_));
        match &lus[..] {
            // « le "salaire minimum calcule pour un an" correspond au montant annuel brut applicable au ... ».
            [Lu::Regle(Regle::SousReserve), nom, Lu::Regle(Regle::Annuel), brut, Lu::SmicDu(jour), Lu::Regle(Regle::LeSmic), code]
            | [nom, Lu::Regle(Regle::Annuel), brut, Lu::SmicDu(jour), Lu::Regle(Regle::LeSmic), code]
                if *nom == notion("smic_d_un_an") && *brut == notion("brut") && du_code(code) =>
            {
                Ok(*jour)
            }
            // « le montant annuel du SMIC est egal a 1 820 fois le SMIC applicable au ... ou a la somme de douze fractions ».
            [Lu::Regle(Regle::Annuel), Lu::Regle(Regle::LeSmic), Lu::Nombre(_), Lu::Regle(Regle::Fois), Lu::Regle(Regle::LeSmic), code, Lu::SmicDu(jour), Lu::Regle(Regle::Ou), ..] if du_code(code) => Ok(*jour),
            _ => Err(self.faute(s, "elle ne dit pas le SMIC que la réduction générale retient")),
        }
    }

    fn puissance(&self, t: &Fondement, formule: &Source) -> R<Coefficient> {
        let [s] = self.sources_de::<1>(t)?;
        match &self.apres_la_formule(s, formule)?[..] {
            [nom, Lu::Nombre(p)] if *nom == notion("valeur_p") => Ok(*p),
            _ => Err(self.faute(s, "elle ne dit pas la valeur P")),
        }
    }

    /// « les valeurs a et b sont respectivement fixees a 1 et a 100/90 ».
    fn pour_une_caisse(&self, t: &Fondement) -> R<PourUneCaisse> {
        let [formule, valeurs] = self.sources_de::<2>(t)?;
        let lus = self.lire(valeurs)?;
        let [Lu::Article(_), a_qui @ .., ab, respectivement, Lu::Nombre(a), Lu::Regle(Regle::Et), Lu::Fraction(b)] = &lus[..] else {
            return Err(self.faute(valeurs, "elle ne dit pas les valeurs a et b"));
        };
        let et = || Lu::Regle(Regle::Et);
        let attendus = [notion("professions"), notion("paiement"), notion("conge"), et(), notion("conge"), notion("mutualise"), Lu::Qui(Qui::Employeur), notion("affiliation"), notion("caisse_de_conges")];
        if *ab != notion("valeurs_a_et_b") || *respectivement != notion("respectivement") || *a_qui != attendus {
            return Err(self.faute(valeurs, "elle ne parle pas des salariés dont une caisse paie les congés"));
        }
        Ok(PourUneCaisse { formule: self.formule_du_coefficient(formule)?, lettres: [('a', *a), ('b', b.de(Coefficient::UN))] })
    }

    /// Une rangee de la table du BOSS : le taux, son premier jour, et son dernier quand il est passe.
    fn taux_de_la_retraite(&self, t: &Fondement, le: Jour) -> R<Taux> {
        let [s] = self.sources_de::<1>(t)?;
        let lus = self.lire(s)?;
        let faute = || self.faute(s, "elle ne dit pas le taux de la retraite complémentaire ce jour-là");
        let [retraite, Lu::Article(_), Lu::Regle(Regle::Ou), loi, Lu::Nombre(taux), Lu::Jour(debut), fin @ ..] = &lus[..] else { return Err(faute()) };
        let finit_apres = match fin {
            [] => true,
            [Lu::Jour(fin)] => le <= *fin,
            _ => return Err(faute()),
        };
        let la_retraite = Lu::Calcule(MotCalcule::Cotisation(NomDeCotisation::du_moteur("retraite_complementaire")));
        if *retraite != la_retraite || *loi != notion("loi") || *debut > le || !finit_apres {
            return Err(faute());
        }
        Ok(Taux::UN_POUR_CENT * *taux)
    }

    /// « un coefficient egal au rapport entre la somme des taux … et la valeur T » ; « pour la part complementaire ».
    fn partage_de_la_reduction(&self, t: &Fondement) -> R<()> {
        let [recouvrement, retraite] = self.sources_de::<2>(t)?;
        let sans_renvoi = |s: &Source| -> R<Vec<Lu>> { Ok(self.lire(s)?.into_iter().filter(|l| !matches!(l, Lu::Regle(Regle::Et) | Lu::Article(_) | Lu::PrevuPar(_))).collect()) };
        let imputee = [notion("reduction"), notion("impute"), Lu::Qui(Qui::Employeur)];
        let rapport = [notion("appliquer"), notion("coefficient"), notion("rapport")];
        let en_entier = |maximum: &[Lu]| {
            let de_l_urssaf = [&imputee[..], &rapport, &[notion("somme_des_taux")], maximum].concat();
            let du_chomage = [&[Lu::Qui(Qui::Employeur)][..], &imputee, &[notion("institutions")], &rapport, &[notion("valeur_t")]].concat();
            [de_l_urssaf, du_chomage].concat()
        };
        let lus = sans_renvoi(recouvrement)?;
        if lus != en_entier(&[notion("valeur_t")]) && lus != en_entier(&[Lu::Regle(Regle::Maximale), notion("coefficient")]) {
            return Err(self.faute(recouvrement, "elle ne dit pas la part des organismes de recouvrement, et celle de l'assurance chômage"));
        }
        match sans_renvoi(retraite)? == [&imputee[..], &[notion("institutions"), notion("part_complementaire")]].concat() {
            true => Ok(()),
            false => Err(self.faute(retraite, "elle ne dit pas que la retraite reçoit le reste")),
        }
    }

    fn valeurs_de_la_reduction(&self, t: &Fondement, logement: &Fondement, a_compter_du: Jour) -> R<Vec<(AssietteDuFnal, ValeursDeLaReduction)>> {
        let textes = self.rediges(t)?;
        let [s] = textes.dits[..] else { return Err(socle::fichiers::absent("le texte des valeurs de la réduction générale")) };
        let logement = self.sources_de::<2>(logement)?;
        let mut dites = Vec::new();
        for (numero, article, v) in self.valeurs_dites(s)? {
            let taux = logement.iter().find(|l| super::est_de_l_article(l, &article) && l.citation.contains(&format!("{}° ", socle::texte::virgule(numero))));
            let taux = taux.ok_or_else(|| self.faute(s, "elle nomme un taux de la contribution au logement qu'aucun texte ne dit"))?;
            dites.push((self.assiette_du_fnal(taux)?, v));
        }
        for (remplacement, jour, [par, effet]) in &textes.remplaces {
            if !super::est_de_l_article(s, &remplacement.article) || *jour != a_compter_du {
                return Err(self.faute(par, "elle ne remplace rien de l'article qui dit ces valeurs, ou pas ce jour-là"));
            }
            for (avant, apres) in &remplacement.valeurs {
                let mut change = false;
                for (_, v) in dites.iter_mut().flat_map(|(_, v)| &mut v.nommees).filter(|(_, v)| Lu::Nombre(*v) == *avant) {
                    if let Lu::Nombre(n) = apres {
                        (*v, change) = (*n, true);
                    }
                }
                if !change {
                    return Err(self.faute(par, "aucun texte ne dit la valeur qu'elle remplace"));
                }
            }
            for (_, v) in &mut dites {
                v.source = Fondement::de(vec![s.clone(), (*par).clone(), (*effet).clone()].into());
            }
        }
        Ok(dites)
    }

    /// « 1° … dans la limite du plafond » ; « 2° Pour les autres employeurs ».
    fn assiette_du_fnal(&self, s: &Source) -> R<AssietteDuFnal> {
        match &self.lire(s)?[..] {
            [Lu::Taux(_), Lu::Mot(MotDeLaPaie::Remuneration), Lu::Regle(Regle::Et), Lu::Regle(Regle::DansLaLimiteDe), Lu::Mot(MotDeLaPaie::Plafond), ..] => Ok(AssietteDuFnal::Plafonnee),
            [Lu::Regle(Regle::LesAutres), Lu::Qui(Qui::Employeur), Lu::Taux(_), Lu::Mot(MotDeLaPaie::Remuneration)] => Ok(AssietteDuFnal::Deplafonnee),
            _ => Err(self.faute(s, "elle ne dit pas sur quoi la contribution au logement se calcule")),
        }
    }

    /// « Tmin = … ; Tdelta = … », ou « T … fixee a … », pour chacun des taux de la contribution au logement.
    fn valeurs_dites(&self, s: &Source) -> R<Vec<(Coefficient, String, ValeursDeLaReduction)>> {
        let autres = [Lu::Mot(MotDeLaPaie::Remuneration), notion("du"), Lu::Regle(Regle::Effet(Effet::Assujetti)), Lu::Regle(Regle::Et), Lu::Qui(Qui::Employeur)];
        let lus: Vec<Lu> = self.lire(s)?.into_iter().filter(|l| !autres.contains(l)).collect();
        let valeurs = |nommees: &[(&Lu, Coefficient)]| {
            let nommees = nommees.iter().map(|(nom, v)| if let Lu::Notion(n) = nom { Some((n.clone(), *v)) } else { None }).collect::<Option<_>>();
            nommees.map(|nommees| ValeursDeLaReduction { nommees, source: Fondement::de(vec![s.clone()].into()) })
        };
        let dites = match &lus[..] {
            [t, Lu::Regle(Regle::Maximale), coefficient, Lu::Article(_), Lu::Nombre(a), Lu::DeLAlinea(du_a), Lu::Article(de_a), Lu::Nombre(b), Lu::DeLAlinea(du_b), Lu::Article(de_b)]
                if *t == notion("valeur_t") && *coefficient == notion("coefficient") && de_a == de_b =>
            {
                [(*du_a, de_a, valeurs(&[(t, *a)])), (*du_b, de_b, valeurs(&[(t, *b)]))]
            }
            [Lu::Article(_), Lu::DeLAlinea(un), Lu::Article(de_un), min_un, Lu::Nombre(tmin_un), delta_un, Lu::Nombre(tdelta_un), Lu::DeLAlinea(deux), Lu::Article(de_deux), min_deux, Lu::Nombre(tmin_deux), delta_deux, Lu::Nombre(tdelta_deux)]
                if de_un == de_deux && [min_un, min_deux].into_iter().all(|m| *m == notion("tmin")) && [delta_un, delta_deux].into_iter().all(|m| *m == notion("tdelta")) =>
            {
                [(*un, de_un, valeurs(&[(min_un, *tmin_un), (delta_un, *tdelta_un)])), (*deux, de_deux, valeurs(&[(min_deux, *tmin_deux), (delta_deux, *tdelta_deux)]))]
            }
            _ => return Err(self.faute(s, "un de ses mots n'est pas à sa place")),
        };
        dites.into_iter().map(|(numero, article, v)| v.map(|v| (numero, article.clone(), v)).ok_or_else(|| self.faute(s, "une de ses valeurs n'a pas de nom"))).collect()
    }
}
