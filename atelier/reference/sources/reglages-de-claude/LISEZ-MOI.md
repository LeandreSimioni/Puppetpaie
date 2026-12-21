# Les réglages de l'appli Claude : où elle lit les serveurs d'outils d'un poste (relevé du 12/12/2026)

Où le bouton « Installer pour Claude » (Configuration › Mots de passe) écrit le serveur d'outils de PuppetPaie
(`puppetpaie.exe mcp`) : `routes/src/claude.rs`, `fichier_des_reglages` et `installer`.

| fichier | d'où | relevé |
|---|---|---|
| `modelcontextprotocol-connect-local-servers-20261212.md` | https://modelcontextprotocol.io/docs/develop/connect-local-servers.md | 12/12/2026, par `curl -L`, tel que servi |

## Ce qu'on en lit

- **Où**, l. 78-80 : « **macOS**: `~/Library/Application Support/Claude/claude_desktop_config.json` », « **Windows**:
  `%APPDATA%\Claude\claude_desktop_config.json` », « **Linux**: `~/.config/Claude/claude_desktop_config.json` ». Le
  dossier de configuration du système se lit comme pour la clé du poste (`../dossiers-de-configuration/`) : `APPDATA`
  sous Windows, `XDG_CONFIG_HOME` (sinon `~/.config`) ailleurs que sous macOS.
- **La forme**, l. 86-100 : un objet `mcpServers`, et sous lui un serveur par nom, avec sa commande (`command`) et ses
  arguments (`args`). La page dit aussi que les chemins doivent être absolus (l. 182) : le moteur écrit le chemin du
  programme qui tourne (`std::env::current_exe`).
- **Ce qui ne s'y dit pas** : les autres clés du fichier sont celles de l'appli Claude ; le moteur les garde telles
  quelles et ne réécrit que l'entrée `puppetpaie`.
- **Relancer**, l. 144 : « After saving the configuration file, completely quit Claude Desktop and restart it. The
  application needs to restart to load the new configuration and start the MCP server. »

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `modelcontextprotocol-connect-local-servers-20261212.md` : `8d7736dcffe7de4f83d375db9871f673525bced1c12c14cbdd791da618f6fc5a`
