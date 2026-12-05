// Les conventions prises en charge, sur l'accueil : ce que la route `conventions-prises` rend (conventions-prises.js),
// dessiné ; au survol d'une convention prise, la phrase de la route (le jour où son texte est à jour). Sans script, la
// section reste cachée : elle ne dit rien plutôt qu'une liste que personne ne tient.
(() => {
  const rendu = window.conventionsPrises;
  const section = document.getElementById('conventions');
  if (!rendu || !section) return;
  const morceau = (classe, texte) => {
    const s = document.createElement('span');
    s.className = classe;
    s.textContent = texte;
    return s;
  };
  section.querySelector('h2').textContent = rendu.titre;
  const liste = section.querySelector('ul');
  for (const c of rendu.conventions) {
    const li = document.createElement('li');
    if (c.prise) li.className = 'prise';
    const coche = morceau('case', c.prise ? '☑' : '☐');
    coche.setAttribute('aria-label', c.prise ? 'prise en charge' : 'pas encore');
    const nom = morceau('nom', c.nom);
    if (c.phrase) nom.title = c.phrase;
    li.append(coche, morceau('idcc', c.idcc), nom);
    liste.append(li);
  }
  section.hidden = false;
})();
