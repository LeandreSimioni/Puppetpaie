# Code du travail -- extrait de l'entrepot LEGI (17/12/2026, le CDD a objet defini)

| | |
|---|---|
| source | base LEGI de la DILA, open data (`https://echanges.dila.gouv.fr/OPENDATA/LEGI/`), par l'entrepot local `atelier/reference/sources/legi-entrepot/` (`articles.jsonl.gz`, mis a jour le 2026-12-12, voir `etat.json`) |
| texte | Code du travail (`LEGITEXT000006072050`) |
| comment | **lu dans l'entrepot, PAS ecrit par `moteur-atelier releve-codes moissonner`** : ces articles sont dans `atelier/sources/atelier/src/releve/codes/textes.rs` (domaine `cdd_objet_defini` ; L1242-2 deja releve, `../code-du-travail/xml/L1242-2.xml`), mais le binaire de l'atelier du depot date d'avant ce domaine et ne les suit pas. Chaque article est la version `en_vigueur` de l'entrepot (`<ETAT>` VIGUEUR, `<DATE_FIN>` 2999-01-01), texte de la balise `BLOC_TEXTUEL/CONTENU`, mise en forme retiree, un alinea par ligne. Le prochain `moissonner`, avec le binaire refait, les ecrit dans `../code-du-travail/xml/`. |

---

### L1242-2 (`LEGIARTI000037312980`, en vigueur depuis le 2018-08-12, <ETAT> VIGUEUR, <DATE_FIN> 2999-01-01)

> Sous réserve des dispositions de l'article L. 1242-3, un contrat de travail à durée déterminée ne peut être conclu que pour l'exécution d'une tâche précise et temporaire, et seulement dans les cas suivants :
> 1° Remplacement d'un salarié en cas :
> a) D'absence ;
> b) De passage provisoire à temps partiel, conclu par avenant à son contrat de travail ou par échange écrit entre ce salarié et son employeur ;
> c) De suspension de son contrat de travail ;
> d) De départ définitif précédant la suppression de son poste de travail après consultation du comité social et économique, s'il existe ;
> e) D'attente de l'entrée en service effective du salarié recruté par contrat à durée indéterminée appelé à le remplacer ;
> 2° Accroissement temporaire de l'activité de l'entreprise ;
> 3° Emplois à caractère saisonnier, dont les tâches sont appelées à se répéter chaque année selon une périodicité à peu près fixe, en fonction du rythme des saisons ou des modes de vie collectifs ou emplois pour lesquels, dans certains secteurs d'activité définis par décret ou par convention ou accord collectif de travail étendu, il est d'usage constant de ne pas recourir au contrat de travail à durée indéterminée en raison de la nature de l'activité exercée et du caractère par nature temporaire de ces emplois. Lorsque la durée du contrat de travail est inférieure à un mois, un seul bulletin de paie est émis par l'employeur ;
> 4° Remplacement d'un chef d'entreprise artisanale, industrielle ou commerciale, d'une personne exerçant une profession libérale, de son conjoint participant effectivement à l'activité de l'entreprise à titre professionnel et habituel ou d'un associé non salarié d'une société civile professionnelle, d'une société civile de moyens d'une société d'exercice libéral ou de toute autre personne morale exerçant une profession libérale ;
> 5° Remplacement du chef d'une exploitation agricole ou d'une entreprise mentionnée aux 1° à 4° de l'article L. 722-1 du code rural et de la pêche maritime, d'un aide familial, d'un associé d'exploitation, ou de leur conjoint mentionné à l'article L. 722-10 du même code dès lors qu'il participe effectivement à l'activité de l'exploitation agricole ou de l'entreprise ;
> 6° Recrutement d'ingénieurs et de cadres, au sens des conventions collectives, en vue de la réalisation d'un objet défini lorsqu'un accord de branche étendu ou, à défaut, un accord d'entreprise le prévoit et qu'il définit :
> a) Les nécessités économiques auxquelles ces contrats sont susceptibles d'apporter une réponse adaptée ;
> b) Les conditions dans lesquelles les salariés sous contrat à durée déterminée à objet défini bénéficient de garanties relatives à l'aide au reclassement, à la validation des acquis de l'expérience, à la priorité de réembauche et à l'accès à la formation professionnelle continue et peuvent, au cours du délai de prévenance, mobiliser les moyens disponibles pour organiser la suite de leur parcours professionnel ;
> c) Les conditions dans lesquelles les salariés sous contrat à durée déterminée à objet défini ont priorité d'accès aux emplois en contrat à durée indéterminée dans l'entreprise.

### L1242-7 (`LEGIARTI000033024651`, en vigueur depuis le 2016-08-10, <ETAT> VIGUEUR, <DATE_FIN> 2999-01-01)

> Le contrat de travail à durée déterminée comporte un terme fixé avec précision dès sa conclusion.
> Toutefois, le contrat peut ne pas comporter de terme précis lorsqu'il est conclu dans l'un des cas suivants :
> 1° Remplacement d'un salarié absent ;
> 2° Remplacement d'un salarié dont le contrat de travail est suspendu ;
> 3° Dans l'attente de l'entrée en service effective d'un salarié recruté par contrat à durée indéterminée ;
> 4° Emplois à caractère saisonnier définis au 3° de l'article L. 1242-2 ou pour lesquels, dans certains secteurs d'activité définis par décret ou par voie de convention ou d'accord collectif étendu, il est d'usage constant de ne pas recourir au contrat de travail à durée indéterminée en raison de la nature de l'activité exercée et du caractère par nature temporaire de ces emplois ;
> 5° Remplacement de l'une des personnes mentionnées aux 4° et 5° de l'article L. 1242-2 ;
> 6° Recrutement d'ingénieurs et de cadres en vue de la réalisation d'un objet défini, prévu au 6° de l'article L. 1242-2.
> Le contrat de travail à durée déterminée est alors conclu pour une durée minimale. Il a pour terme la fin de l'absence de la personne remplacée ou la réalisation de l'objet pour lequel il a été conclu.

### L1242-8-1 (`LEGIARTI000035643961`, en vigueur depuis le 2017-09-24, <ETAT> VIGUEUR, <DATE_FIN> 2999-01-01)

> A défaut de stipulation dans la convention ou l'accord de branche conclu en application de l'article L. 1242-8, la durée totale du contrat de travail à durée déterminée ne peut excéder dix-huit mois compte tenu, le cas échéant, du ou des renouvellements intervenant dans les conditions prévues à l'article L. 1243-13 ou, lorsqu'il s'applique, à l'article L. 1243-13-1.
> Cette durée est réduite à neuf mois lorsque le contrat est conclu dans l'attente de l'entrée en service effective d'un salarié recruté par contrat à durée indéterminée ou lorsque son objet consiste en la réalisation des travaux urgents nécessités par des mesures de sécurité.
> Elle est également de vingt-quatre mois :
> 1° Lorsque le contrat est exécuté à l'étranger ;
> 2° Lorsque le contrat est conclu dans le cadre du départ définitif d'un salarié précédant la suppression de son poste de travail ;
> 3° Lorsque survient dans l'entreprise, qu'il s'agisse de celle de l'entrepreneur principal ou de celle d'un sous-traitant, une commande exceptionnelle à l'exportation dont l'importance nécessite la mise en œuvre de moyens quantitativement ou qualitativement exorbitants de ceux que l'entreprise utilise ordinairement. Dans ce cas, la durée initiale du contrat ne peut être inférieure à six mois et l'employeur doit procéder, préalablement aux recrutements envisagés, à la consultation du comité social et économique, s'il existe.
> Les dispositions du présent article ne sont pas applicables au contrat de travail à durée déterminée conclu en application du 6° de l'article L. 1242-2 et de l'article L. 1242-3.

### L1242-8-2 (`LEGIARTI000035639344`, en vigueur depuis le 2017-09-24, <ETAT> VIGUEUR, <DATE_FIN> 2999-01-01)

> Le contrat de travail à durée déterminée mentionné au 6° de l'article L. 1242-2 est conclu pour une durée minimale de dix-huit mois et une durée maximale de trente-six mois. Il ne peut pas être renouvelé.

### L1242-12-1 (`LEGIARTI000029929010`, en vigueur depuis le 2014-12-22, <ETAT> VIGUEUR, <DATE_FIN> 2999-01-01)

> Lorsque le contrat de travail à durée déterminée est conclu en application du 6° de l'article L. 1242-2, il comporte également :
> 1° La mention " contrat à durée déterminée à objet défini " ;
> 2° L'intitulé et les références de l'accord collectif qui institue ce contrat ;
> 3° Une clause descriptive du projet et la mention de sa durée prévisible ;
> 4° La définition des tâches pour lesquelles le contrat est conclu ;
> 5° L'évènement ou le résultat objectif déterminant la fin de la relation contractuelle ;
> 6° Le délai de prévenance de l'arrivée au terme du contrat et, le cas échéant, de la proposition de poursuite de la relation de travail en contrat à durée indéterminée ;
> 7° Une clause mentionnant la possibilité de rupture à la date anniversaire de la conclusion du contrat, par l'une ou l'autre partie, pour un motif réel et sérieux et le droit pour le salarié, lorsque cette rupture est à l'initiative de l'employeur, à une indemnité égale à 10 % de la rémunération totale brute du salarié.
