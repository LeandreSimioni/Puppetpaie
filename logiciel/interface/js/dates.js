/* Les dates en francais : les tables des mois, et tout ce qui ecrit un mois ou un jour. */
"use strict";

/* LES TABLES DES MOIS. Deux, et pas une : elles ne disent pas la meme chose.
   MOIS_FR, le nom entier (« juillet 2021 », le titre de la case du mois).
   MOIS_ABR, l'abreviation (« +1 nov. » du planning, la grille des mois, le
   calendrier des exports). Le mois d'une carte fermee, la route le dit
   (`quand`). */
const MOIS_FR = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet",
                 "août", "septembre", "octobre", "novembre", "décembre"];
const MOIS_ABR = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août",
                  "sept.", "oct.", "nov.", "déc."];

/* Les jours de la semaine, en tête des calendriers (le planning d'un bloc),
   du lundi au dimanche. */
const JOURS_SEMAINE = ["L", "M", "M", "J", "V", "S", "D"];

/* LE JOUR QU'ON EST, CELUI DU MOTEUR. La page préremplissait
   des dates avec l'horloge du navigateur ; le jour vient du moteur (règle 2) —
   au banc d'essai, il a son temps simulé. L'ouverture le dit (`aujourdhui`,
   route `demarrage`, `js/demarrage.js`). AAAA-MM-JJ ; vide tant qu'il n'est pas arrivé. */
let AUJOURDHUI = "";

/** Le jour du moteur, AAAA-MM-JJ. */
function aujourdhuiIso() { return AUJOURDHUI; }
/** L'année du moteur (un nombre), ou null avant l'ouverture. */
function anneeDuJour() { return AUJOURDHUI ? +AUJOURDHUI.slice(0, 4) : null; }


const moisEnTexte = (a, m) => `${a}-${String(m).padStart(2, "0")}`;
function moisLu(v) {
  if (!v) return null;
  const [a, m] = v.split("-").map(Number);
  return a && m ? [a, m] : null;
}

function moisPrecedent(mois) {
  const an = +mois.slice(0, 4), mo = +mois.slice(5, 7);
  return mo === 1 ? `${an - 1}-12` : `${an}-${String(mo - 1).padStart(2, "0")}`;
}

function moisSuivant(mois) {
  const an = +mois.slice(0, 4), mo = +mois.slice(5, 7);
  return mo === 12 ? `${an + 1}-01` : `${an}-${String(mo + 1).padStart(2, "0")}`;
}

/* « juillet 2021 » et non « 2021-07 » : on lit une phrase, pas un tri. */
function moisEnClair(iso) {
  if (iso.length !== 7) return iso;
  return `${MOIS_FR[Number(iso.slice(5, 7)) - 1]} ${iso.slice(0, 4)}`;
}

/* Le mois déclaré, EN GROS : son nom en clair. */
function moisEnGros(mois) {
  return `<div class="mois-gros">
    <span class="clair">${echapper(moisEnClair(mois))}</span>
  </div>`;
}

/* JJ/MM/AAAA, la date telle qu'on la lit en France. Un texte qui n'est pas une date ISO revient tel quel ;
   pour un horodatage, on passe ses dix premiers caractères. */
function jjmmaaaa(iso) {
  if (iso.length !== 10) return iso;
  return `${iso.slice(8, 10)}/${iso.slice(5, 7)}/${iso.slice(0, 4)}`;
}

/** Les jours d'un mois, en clair et au plus court : « 6 », « 21–23 »,
 *  « 5–6, 9, 12–13 ». Des jours qui se suivent font une plage. Seul le
 *  bouton d'un calendrier où l'on coche les dit ainsi, au fil des clics
 *  (`joursDits`) ; une carte fermée a les siens de sa route
 *  (`socle::ecran::QuandDeLaCarte`). */
function joursEnClair(isos) {
  const j = [...new Set(isos)].sort().map((x) => parseInt(x.slice(8, 10), 10));
  if (!j.length) return "";
  const plages = [];
  j.forEach((v) => {
    const p = plages[plages.length - 1];
    if (p && v === p[1] + 1) p[1] = v; else plages.push([v, v]);
  });
  return plages.map(([a, b]) => (a === b ? String(a) : `${a}–${b}`)).join(", ");
}

function jourDe(x) {
  return typeof x === "object" ? x.jour : x;
}

