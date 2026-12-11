# PuppetPaie pour un agent

PuppetPaie est un logiciel de paie libre pour le spectacle vivant : bulletins, DPAE, DSN, contrats, Congés Spectacles.
Ce plugin le donne à un agent (Claude, ou tout client du protocole MCP) : chaque route du logiciel devient un outil,
avec la même réponse et les mêmes refus que dans la fenêtre. L'agent lit, calcule, prépare un mois ; la personne voit
ce qui se fait dans la fenêtre de PuppetPaie, qui s'ouvre d'elle-même.

## L'installer

Dans Claude Code :

```
/plugin marketplace add https://puppetpaie.fr/claude/marketplace.json
/plugin install puppetpaie@puppetpaie
```

## Ce qu'il faut

- PuppetPaie installé sur l'ordinateur (https://puppetpaie.fr), dans une version qui porte le serveur d'outils.
- Trois réglages, demandés à l'installation du plugin :
  - **Programme PuppetPaie** : `puppetpaie.exe`, dans le dossier `logiciel` de l'installation ;
  - **Dossier de la compagnie** : le dossier de la compagnie dans l'installation ;
  - **Clé d'un agent**, facultative : la clé posée dans PuppetPaie, Configuration › Mots de passe › Clé d'un agent.

## Les actes réels

Un acte réel (déposer une DSN ou une DPAE, envoyer, faire signer) part chez un organisme ou un salarié. Sans clé, le
mot de passe du logiciel se tape par la personne, dans la fenêtre de PuppetPaie : jamais dans la conversation. Avec la
clé, l'acte part sans lui ; les autorisations du plugin, outil par outil, disent alors si l'agent demande avant d'agir.

## Les serveurs joints

Ceux du logiciel, et seulement eux : net-entreprises et l'Urssaf (les déclarations et leurs retours), Google (la
sauvegarde sur le Drive de la compagnie, si elle la lie), GitHub (les mises à jour), filet.puppetpaie.fr (les
signalements), et la boîte courriel que la compagnie pose (l'envoi des documents).

Licence : EUPL 1.2.
