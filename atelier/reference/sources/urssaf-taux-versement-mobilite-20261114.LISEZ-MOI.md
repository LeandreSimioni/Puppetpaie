# Taux du versement mobilité (déposés par Léandre le 14/11/2026)

- **D'où** : deux fichiers de l'Urssaf, téléchargés par Léandre et déposés tels que servis.
  - `urssaf-taux-versement-mobilite-20261114.csv` (« tauxTransport », 14/11/2026) : par commune (code INSEE), le taux de
    l'autorité organisatrice (« Taux AOT »), celui du syndicat mixte, la date d'effet et les codes postaux.
  - `urssaf-taux-vmrr-20260101.xlsx` (« tauxVMRR », au 01/01/2026) : les communes concernées par le versement mobilité
    régional et rural.
- **Où le moteur s'en sert** : nulle part : le moteur lit la table déposée le 11/12/2026
  (`versement-mobilite/urssaf-table-taux-vm-vma-vmrr-20261211.csv`, sa copie livrée, `droit::mobilite`).
