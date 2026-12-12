# PuppetPaie pour un agent

PuppetPaie est un logiciel de paie libre pour le spectacle vivant : bulletins, DPAE, DSN, contrats, Congés Spectacles.
Ce plugin donne à un agent (Claude, ou tout client du protocole MCP) la fenêtre de PuppetPaie, la même que la vôtre :
il la regarde, y clique et y remplit les cases. Ce qu'il fait, vous le voyez ; ce que vous faites, il le voit. La
fenêtre s'ouvre d'elle-même si elle ne l'est pas.

## L'installer

Dans Claude Code :

```
/plugin marketplace add https://puppetpaie.fr/claude/marketplace.json
/plugin install puppetpaie@puppetpaie
```

## Ce qu'il faut

- PuppetPaie installé sur l'ordinateur (https://puppetpaie.fr), dans une version qui porte le serveur d'outils.
- Un réglage, demandé à l'installation du plugin : **Programme PuppetPaie**, `puppetpaie.exe`, dans le dossier
  `logiciel` de l'installation.

## Les actes réels

Un acte réel (déposer une DSN ou une DPAE, envoyer, faire signer) part chez un organisme ou un salarié. Le mot de passe
du logiciel se tape par la personne, dans la fenêtre : jamais dans la conversation, et l'agent ne le tape pas. Dans
Configuration › Mots de passe, la case « Le demander à chaque acte réel » peut se décocher, avec ce mot de passe : les
actes réels partent alors sans lui, que ce soit vous ou l'agent qui clique.

## Les serveurs joints

Ceux du logiciel, et seulement eux : net-entreprises et l'Urssaf (les déclarations et leurs retours), Google (la
sauvegarde sur le Drive de la compagnie, si elle la lie), GitHub (les mises à jour), filet.puppetpaie.fr (les
signalements), et la boîte courriel que la compagnie pose (l'envoi des documents).

Licence : EUPL 1.2.
