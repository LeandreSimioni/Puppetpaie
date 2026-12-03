# CCN 3090, annexe IV (spectacles en tournée), titre III, articles 3.2 et 3.3

Relevés le 02/12/2026 dans l'entrepôt KALI du dépôt (`../kali-entrepot/`, base KALI de la DILA, open data,
`https://echanges.dila.gouv.fr/OPENDATA/KALI/`) par `moteur-atelier releve-conventions article atelier/reference/sources
3090 3.2`, puis `3.3` : seuls les articles de l'annexe IV (KALITEXT000028157816) sont gardés.
`kali-3090-annexe-iv-titre-iii-20261202.md` en est la transcription telle que la commande la rend.

| article | ce qu'on en lit | où ça sert |
|---|---|---|
| titre III (son intitulé) | « Dispositions relatives au personnel technique engagé en CDI ou en CDD et personnel administratif » | à qui la majoration s'applique : tout salarié qui n'est pas artiste (`droit::clauses::amplitude_journaliere`) |
| 3.3.1 (KALIARTI000028157846) | « Pour une amplitude de travail supérieure à 10 heures, les heures effectuées au-delà de 8 heures seront majorées de 25 % » | `amplitude_journaliere` de `clauses-conventionnelles-base.json` (3090) ; la case du jour « Amplitude de plus de 10 heures » d'une ligne d'heures (`routes::mois`) ; la ligne de la majoration que le moteur pose (`engagement::amplitude`, rubrique `majoration_amplitude`) |
| 3.2.5 (KALIARTI000028157839) | « La semaine civile s'écoule du lundi matin à 0 heure au dimanche soir 24 heures. La journée de travail s'écoule de 0 heure à 24 heures » | les heures d'un jour se somment sur toutes les lignes d'heures de la carte (`engagement::amplitude`) ; les heures supplémentaires se comptent par semaine civile (`socle::date::Periode::semaine_civile`, `engagement::heures_en_plus::de_la_semaine`) |
| 3.2.9 (KALIARTI000028157839) | « Les heures supplémentaires sont payées au taux majoré de 25 % de la 36e à la 43e heure et au taux de 50 % à compter de la 44e heure » | `heures_supplementaires_de_la_semaine` de `clauses-conventionnelles-base.json` (3090, annexe 4), aux seuil et taux de la loi qu'il reprend (`permanents-base.json`, `heures_en_plus.heures_supplementaires`) ; la majoration des heures supplémentaires d'un technicien dont les heures sont ses lignes (`engagement::heures_en_plus::de_la_semaine`, rubrique `majoration_heures_supplementaires`) |
| 3.3.1, fin de la première phrase (KALIARTI000028157846) | « sachant que ces majorations seront déduites des éventuelles majorations pour heures supplémentaires hebdomadaires » | la majoration d'amplitude de la semaine se déduit de celle de ses heures supplémentaires, dans sa limite (`engagement::heures_en_plus::de_la_semaine`, rubrique `majoration_amplitude_deduite`) |
| 3.2.6, 3.2.7 (KALIARTI000028157839) | la durée de travail effectif (10 h, 12 h) n'est pas l'amplitude (15 h au plus) ; 20 minutes de pause par 6 heures, une heure pour le repas (45 minutes en journée continue) | l'amplitude ne se déduit pas toujours des heures du jour : elle se dit jour par jour (`engagement::ligne::CaseCochee::Amplitude`) ; mais la pause de 20 minutes (`pause` de `amplitude_journaliere`, annexe 4, `droit::clauses::PauseDuJour`) fait qu'au-delà de 9 h 40 de travail le jour passe forcément 10 h : la paie le compte coché (`droit::clauses::AmplitudeJournaliere::passe_forcement`, `engagement::amplitude::jours_au_dela`) |

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `kali-3090-annexe-iv-titre-iii-20261202.md` : `8113676a301489300ef9f308fdf0406a31291dd3cd38875ccbca042b9ca12f55`
