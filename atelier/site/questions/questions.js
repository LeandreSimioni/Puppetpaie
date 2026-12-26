// La page des questions : la recherche dans la page, et la boîte « Poser une question », qui l'envoie au serveur de
// l'éditeur (POST /question). Les réponses sont dans la page : sans script, elle se lit.
(function(){
  "use strict";
  const un = (id) => document.getElementById(id);
  const simple = (s) => s.toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/[’\u00a0]/g, " ");
  const questions = [...document.querySelectorAll("#liste > details")].map((d) => ({ d, texte: simple(d.textContent + " " + d.dataset.mots) }));

  un("recherche").hidden = false;
  un("chercher").addEventListener("input", (e) => {
    const mots = simple(e.target.value).split(/[^a-z0-9,]+/).filter(Boolean);
    let n = 0;
    for (const { d, texte } of questions) {
      d.hidden = !mots.every((m) => texte.includes(m));
      if (!d.hidden) n++;
    }
    un("compte").textContent = !mots.length ? "" : n === 0 ? "Aucune question n’en parle encore : posez-la plus bas."
      : n === 1 ? "1 question" : n + " questions";
  });

  // Une adresse qui nomme une question (/questions/#nuitee) l'ouvre.
  const ouvrir = () => { const d = un(location.hash.slice(1)); if (d && d.tagName === "DETAILS") { d.open = true; d.scrollIntoView(); } };
  addEventListener("hashchange", ouvrir);
  ouvrir();

  un("poser").hidden = false;
  un("poser").addEventListener("submit", async (e) => {
    e.preventDefault();
    const dire = (s) => { un("issue").textContent = s; };
    const texte = un("question").value.trim();
    if (!texte) { dire("Écrivez d’abord votre question."); un("question").focus(); return; }
    un("envoyer").disabled = true;
    dire("Envoi…");
    try {
      const r = await fetch("https://filet.puppetpaie.fr/question", { method: "POST", credentials: "omit",
        headers: { "Content-Type": "application/json" }, body: JSON.stringify({ texte, site: un("site").value }) });
      const lu = await r.json();
      if (!r.ok) { dire(lu.erreur); un("envoyer").disabled = false; return; }
      un("question").value = "";
      dire("Merci, votre question est partie. La réponse paraîtra sur cette page.");
    } catch (_) {
      dire("La question n’est pas partie : vérifiez votre connexion, puis réessayez.");
      un("envoyer").disabled = false;
    }
  });
})();
