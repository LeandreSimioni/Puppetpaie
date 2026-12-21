# La page « Remplir ma fiche »

Le site puppetpaie.fr l'héberge sous `https://puppetpaie.fr/fiche/` : son déploiement prend ce dossier sur `main`
(sans ce fichier). Le courriel d'une demande de fiche (`fiche-demander`) y mène ; le salarié y remplit ce qui manque à
sa fiche, et la page prépare le courriel de sa réponse, qu'il envoie de sa messagerie. Elle ne garde rien et n'envoie
rien au serveur : tout ce qu'elle sait est dans le fragment du lien.

- `index.html` (le style y est : la politique du site n'admet pas de feuille à part) et `fiche.js` : la page. Elle ne
  connaît aucune question ; elle dessine le formulaire que le moteur déclare
  (`atelier/sources/documents/src/fiche_questionnaire.rs`).
- `formulaires/<empreinte>.js` : le formulaire, un fichier par forme, jamais retiré (un lien déjà envoyé nomme le
  sien). `moteur-atelier formulaire-fiche` l'écrit ; un test de structure tient que le fichier commité est celui que le
  moteur déclare.
- `communes/<deux chiffres>.js` : les communes de la base officielle des codes postaux de La Poste livrée avec le
  logiciel (`logiciel/donnees/laposte-codes-postaux.csv`), par code postal, un fichier par début de code postal. Après
  un code postal, la page charge le sien, et la commune se choisit dans sa liste ; un code postal que La Poste n'a pas
  (un CEDEX, une adresse à l'étranger) la laisse s'écrire. `moteur-atelier formulaire-fiche` les écrit avec le
  formulaire ; le même test de structure tient qu'ils sont la table livrée.
