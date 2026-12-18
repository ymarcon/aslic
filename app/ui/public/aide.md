# Aide de Compta ASL

Compta ASL tient les comptes d'une association syndicale libre (ASL) : budget voté en assemblée générale, appels de charges, opérations bancaires, dettes fournisseurs, arrêtés des comptes de chaque propriétaire.

Les comptes sont de simples fichiers dans un dossier : pas de serveur, pas de compte à créer. Pour transmettre la trésorerie, il suffit de copier le dossier.

## Sommaire

- [Le dossier de l'association](#le-dossier-de-lassociation)
- [L'écran principal](#lecran-principal)
- [Propriétaires](#proprietaires)
- [Dépenses et budget](#depenses-et-budget)
- [Dettes](#dettes)
- [Opérations bancaires](#operations-bancaires)
- [Relevés bancaires](#releves-bancaires)
- [Justificatifs](#justificatifs)
- [Évolution](#evolution)
- [Documents](#documents)
- [Règles de l'association](#regles-de-lassociation)
- [Le cycle d'un exercice](#le-cycle-dun-exercice)
- [Les règles de calcul](#les-regles-de-calcul)
- [Annuler une action](#annuler-une-action)
- [Questions fréquentes](#questions-frequentes)

## Le dossier de l'association

Le bouton **Ouvrir…** (en haut à droite) demande le dossier principal de l'association : celui qui contient **un dossier par exercice**.

```
ASL/
├── 2025/
│   ├── association.toml
│   ├── exercice.json
│   ├── appels/      appels de charges (PDF)
│   ├── arretes/     arrêtés des comptes (PDF)
│   ├── releves/        relevés bancaires (PDF)
│   └── justificatifs/  factures et reçus (PDF, images)
└── 2026/
    ├── association.toml
    └── exercice.json
```

- `association.toml` : les **règles de l'exercice** : propriétaires, adresses, clé de répartition, postes de dépenses, textes des courriers. Chaque exercice garde les siennes : changer une adresse en 2026 ne modifie pas les courriers de 2025.
- `exercice.json` : les **comptes de l'exercice** : budget, date de l'AG, soldes au 1er janvier, opérations bancaires, dettes, transferts.

L'application rouvre d'elle-même le dernier dossier utilisé, sur le dernier exercice consulté.

> Conseil : placez le dossier dans un espace sauvegardé (Drive, Dropbox, clé USB…). Ce sont de petits fichiers texte.

## L'écran principal

En haut, la barre d'outils :

- **↶ Annuler** : reprend la dernière action ;
- **Documents ▾** : les PDF et l'export du classeur ;
- **Aide** : cette page ;
- **Ouvrir…** : un autre dossier d'association.

À gauche, le panneau de navigation (☰ le replie ou le déplie) :

- le **sélecteur d'exercice** (2025, 2026…) et son état (en cours ou clôturé) ;
- les pages de l'exercice : **Synthèse**, **Propriétaires**, **Budget**, **Dettes**, **Opérations bancaires** (avec le nombre d'opérations « à affecter »), **Relevés bancaires**, **Justificatifs** ;
- **Association** : les règles de l'exercice (propriétaires et adresses, répartition, courriers) ;
- **Évolution** : les graphiques sur tous les exercices.

La page **Synthèse** résume l'exercice en quatre cartes : banque au 1er janvier, banque d'après les opérations saisies, dépenses réalisées comparées au budget, dettes fournisseurs. Elle porte aussi les actions sur l'exercice : **Clôturer**, **Rouvrir**, **Préparer l'exercice suivant**.

En haut de chaque page de l'exercice, la ligne **Contrôle** vérifie que *banque − soldes des propriétaires − dettes* reste égal à sa valeur du 1er janvier. En vert, tout est cohérent. En rouge, une opération manque ou est mal saisie.

## Propriétaires

Une ligne par propriétaire :

| Colonne | Signification |
|---|---|
| Millièmes | quote-part du propriétaire, calculée par la clé de répartition |
| Solde au 1er janv. | positif : avance ; négatif : reste dû de l'exercice précédent |
| Versé | total de ses règlements dans l'exercice |
| Appel | sa part du budget voté |
| Reste à payer | appel − solde antérieur − versements |
| Quote-part réalisée | sa part des dépenses réellement réalisées |
| Solde fin d'exercice | solde au 1er janvier + versements ± transferts − quote-part réalisée |

Une ligne surlignée en orange signale un propriétaire à qui **aucune opération bancaire** n'est affectée dans l'exercice.

**Transferts entre propriétaires** : un montant passe du compte d'un propriétaire à celui d'un autre, sans passer par la banque. Exemple : à la vente d'un lot, l'acheteur reprend le solde du vendeur.

## Dépenses et budget

Une ligne par poste de dépense, regroupés par rubrique : budget et réalisé de l'exercice précédent pour référence, budget de l'exercice, réalisé, écart.

- Saisir les montants du budget, puis **Enregistrer le budget**.
- **Budget voté en AG le** : la date de l'assemblée générale qui a voté ce budget. Laisser vide tant que le budget est un projet (les appels partent alors « par anticipation »). Voir [La date de l'AG](#la-date-de-lag).

En bas, **Répartition par rubrique** montre le budget et le réalisé en deux graphiques. Un montant réalisé négatif n'est pas dessiné : il est indiqué sous les graphiques.

## Dettes

Une dette est une dépense de l'exercice **qui n'est pas encore payée** à sa clôture : facture pas encore reçue, estimation du déneigement de l'hiver en cours…

- Elle compte dans le **réalisé** de l'exercice où elle est saisie : ce sont les propriétaires de cet exercice qui la paient.
- Elle est **reportée** aux exercices suivants tant qu'elle n'est pas réglée.
- Elle est réglée depuis une [opération bancaire](#regler-une-dette) d'un exercice suivant.

Exemple : le déneigement de l'hiver 2026-2027 est estimé à 3 500 € et saisi en dette sur 2026, puisque la facture arrivera au printemps 2027.

## Opérations bancaires

La liste des mouvements du compte bancaire de l'exercice. Chaque opération doit être **affectée** :

- à un **propriétaire** : son règlement de charges ;
- à un **poste de dépense** : une dépense de l'exercice ;
- au **règlement d'une ou plusieurs dettes** reportées.

Une opération non affectée apparaît **« à affecter »**. L'exercice ne peut pas être clôturé tant qu'il en reste.

### Importer les opérations

**Importer (CSV)…** lit un fichier au format du tableau « Compta » : colonnes *Propriétaire, Date, Libellé, Dépenses, Versements, Qualification*, séparées par des virgules ou des points-virgules. Une opération déjà présente (même date, même libellé, même montant) n'est pas ajoutée une deuxième fois : on peut réimporter le même fichier sans risque. Les lignes refusées sont listées avec la raison.

On peut aussi saisir une opération à la main avec **Ajouter une opération** : la saisie se fait dans une fenêtre (date, sens, montant, libellé, affectation). **Affecter** ou ✎ ouvre la même fenêtre pour une opération existante.

### Suggestions d'affectation

Pour une opération « à affecter », l'application propose une affectation, avec sa raison :

1. une dépense proche (à 5 % près) d'une dette reportée : le règlement de cette dette ;
2. un versement dont le libellé contient le nom d'un propriétaire ;
3. un versement égal au reste à payer d'un seul propriétaire ;
4. sinon, l'opération la plus proche des exercices passés (même sens, montant à 10 % près, mots du libellé en commun).

**Accepter** applique une suggestion ; **Accepter les N suggestions** les applique toutes. Vérifiez-les : ce sont des propositions.

### Régler une dette

Dans **Affecter**, choisir la dette dans la liste. Si un seul paiement règle **plusieurs dettes** (par exemple trois hivers de déneigement payés en une fois), choisir **Plusieurs dettes…** et cocher les dettes réglées. Elles doivent être du même poste.

Le montant payé peut différer de l'estimation. La différence (*payé − estimé*) est comptée dans le réalisé de l'exercice du paiement, sur le poste de la dette. Si l'estimation était trop forte, ce montant est négatif : l'excédent revient aux propriétaires.

### Filtrer

- **Rechercher** : libellé, date, montant…
- **Affectation ▾** : une ou plusieurs affectations, ou des groupes entiers (tous les propriétaires, toutes les dépenses…). Cocher un groupe coche toutes ses affectations ; ▸ le déplie pour choisir parmi elles.
- Les cartes au-dessus de la liste donnent le nombre d'opérations affichées, le total des crédits, des débits et le solde.

## Relevés bancaires

Les relevés de compte de l'exercice (PDF), copiés dans le dossier `releves` de l'exercice.

- **Ajouter des relevés…** : choisir un ou plusieurs fichiers ; ils sont copiés (l'original reste où il est). Un nom déjà pris reçoit un numéro : « releve (2).pdf ».
- Cliquer sur un nom ouvre le fichier.
- 🗑 supprime le fichier. **↶ Annuler** ne rétablit ni un fichier ajouté ni un fichier supprimé.

Les relevés sont archivés tels quels : ils ne se rattachent pas aux opérations (pour importer les opérations, voir [Opérations bancaires](#operations-bancaires)).

## Justificatifs

Les factures et reçus de l'exercice (PDF ou images), copiés dans le dossier `justificatifs` de l'exercice.

- **Ajouter des justificatifs…** : choisir un ou plusieurs fichiers ; ils sont copiés (l'original reste où il est). Un nom déjà pris reçoit un numéro : « facture (2).pdf ».
- Colonne **Opération** : l'opération bancaire à laquelle le justificatif se rattache. Un justificatif ne se rattache qu'à **une seule** opération ; une opération peut en avoir plusieurs. Vider le choix le détache.
- Cliquer sur un nom ouvre le fichier.
- 🗑 supprime le fichier : seulement s'il n'est rattaché à aucune opération. **↶ Annuler** ne rétablit ni un fichier ajouté ni un fichier supprimé (il annule en revanche un rattachement).

On peut aussi rattacher les justificatifs depuis la fiche d'une opération (champ **Justificatifs**, bouton **Ajouter…**). Dans la liste des opérations, 📎 indique le nombre de justificatifs et permet de les ouvrir.

## Évolution

Des graphiques sur tous les exercices du dossier : budget et dépenses réalisées, trésorerie au 31 décembre (banque, soldes des propriétaires, dettes), dépenses réalisées par rubrique. Survoler une année affiche ses chiffres ; **Voir les chiffres** les donne en tableau. Une année marquée « \* » n'est pas clôturée : ses chiffres sont provisoires. Chaque graphique de rubrique a sa propre échelle, ajustée à ses montants : comparer les rubriques entre elles par les chiffres de l'axe, pas par la hauteur des courbes.

Le graphique d'une rubrique peut montrer aussi la **température moyenne de l'hiver** (ligne pointillée, échelle en °C à droite), pour comparer le déneigement au froid. Les valeurs se saisissent à la main dans un fichier `hivers.toml`, à la racine du dossier de l'association :

```
group = "Déneigement"   # la rubrique du graphique

[temperatures]          # exercice = °C de l'hiver qui commence en décembre de cet exercice
2024 = 0.4
2025 = 0.8
```

## Documents

Le menu **Documents ▾** :

- **Appels de charges (PDF)** : un courrier par propriétaire, dans `<exercice>/appels/`. Il rappelle le budget par rubrique, la quote-part, le compte du propriétaire et le montant à payer.
- **Arrêtés des comptes (PDF)** : un courrier par propriétaire, dans `<exercice>/arretes/`. Il détaille les dépenses réalisées, la quote-part réalisée et le solde de fin d'exercice.
- **Situation des propriétaires (PDF)** : un seul document pour tous, à envoyer avant l'AG : le solde de chaque propriétaire au 31 décembre, avec le total des créditeurs et des débiteurs (en rouge).
- **Exporter l'exercice (XLSX)** : un classeur avec la synthèse, les propriétaires, les dépenses, les opérations, les dettes.

Les arrêtés et la situation portent la mention **PROVISOIRE** tant que les comptes ne sont pas approuvés en AG (voir [La date de l'AG](#la-date-de-lag)).

## Règles de l'association

La section **Association** du panneau de gauche donne les règles de l'exercice affiché :

- **Propriétaires et adresses** : identifiant, nom, adresse, modèle de courrier. Un propriétaire qui figure dans les comptes de l'exercice ne peut pas être supprimé.
- **Répartition** : la clé de répartition (voir [Les millièmes](#les-milliemes)). Les millièmes sont recalculés pendant la saisie.
- **Courriers** : nom, adresse et ville de l'association, textes des courriers (voir ci-dessous).

Les trois pages modifient les mêmes règles, enregistrées ensemble avec **Enregistrer**. Quitter ces pages avec des modifications non enregistrées demande confirmation.

Les règles d'un exercice clôturé ne sont plus modifiables (le rouvrir d'abord). Une modification est refusée si elle rendait les comptes de l'exercice incohérents.

### Courriers

Les informations imprimées sur les courriers de l'exercice : nom, adresse et ville de l'association, textes de l'appel de charges et de ses variantes, modalités de paiement, signature.

Variables possibles dans les textes :

| Variable | Remplacée par |
|---|---|
| `{annee}` | l'exercice (2026) |
| `{annee_precedente}` | l'exercice précédent (2025) |
| `{date_ag}` | la date de l'AG qui a voté le budget de l'exercice |

Les variantes :

- **anticipation** : utilisée tant que le budget n'est pas voté (pas de date d'AG) ;
- **copro** (ou autre nom) : pour les propriétaires à qui ce modèle est attribué dans la page **Propriétaires et adresses**.

**Aperçu appel** et **Aperçu arrêté** produisent le courrier du premier propriétaire, pour vérifier la mise en page (les modifications en cours sont d'abord enregistrées).

## Le cycle d'un exercice

L'exercice va du 1er janvier au 31 décembre.

1. **Préparer l'exercice suivant** : crée le dossier de l'année suivante, avec une copie des règles, le budget de l'année en cours comme base, et les soldes d'ouverture.
2. **Voter le budget** en AG : saisir le budget et la date de l'AG (page Budget).
3. **Appeler les charges** : Documents → Appels de charges.
4. **Saisir ou importer les opérations bancaires** au fil de l'année, et les affecter.
5. **En fin d'année**, saisir les dettes (factures attendues, estimation du déneigement de l'hiver).
6. **Clôturer** : possible quand toutes les opérations sont affectées et que l'exercice précédent est clôturé. Les soldes de fin d'exercice deviennent les soldes d'ouverture de l'exercice suivant (créé s'il n'existe pas).
7. **Arrêtés des comptes et situation** : Documents, puis envoi aux propriétaires avant l'AG.
8. À l'AG suivante, les comptes sont approuvés et le nouveau budget voté.

**Rouvrir** un exercice clôturé permet de le corriger. L'exercice suivant doit être ouvert ; ses soldes d'ouverture sont recalculés.

### La date de l'AG

La date saisie dans *Budget voté en AG le* sert :

- dans les textes des appels (`{date_ag}`) ;
- à décider si l'appel est « par anticipation » (pas encore de date) ;
- à savoir si les comptes de l'exercice **précédent** sont approuvés : l'AG qui vote le budget 2026 approuve les comptes 2025. Tant que 2026 n'a pas de date d'AG, les arrêtés et la situation 2025 sont marqués PROVISOIRE.

## Les règles de calcul

### Les millièmes

La route est découpée en **tronçons**, chacun avec sa longueur. Chaque **lot** utilise certains tronçons et compte un ou plusieurs logements.

Le coût de chaque tronçon est réparti selon sa longueur (longueur du tronçon / longueur totale), puis à parts égales entre les logements des lots qui l'utilisent. La somme fait exactement 1 000 millièmes.

### Appel et quote-part

- **Appel** = budget voté × millièmes du propriétaire / 1 000.
- **Quote-part réalisée** = dépenses réalisées × millièmes / 1 000.

Les montants sont arrondis au centime de sorte que la somme des parts soit **exactement** égale au total : aucune ligne « arrondis » n'est nécessaire.

### Les soldes

- **Solde de fin d'exercice** = solde au 1er janvier + versements ± transferts − quote-part réalisée.
- Positif : le propriétaire a payé d'avance ; négatif : il reste redevable.
- Le solde de fin d'exercice devient le solde au 1er janvier de l'exercice suivant.

### Le réalisé

Le réalisé d'un poste = dépenses affectées à ce poste + dettes saisies dans l'exercice + écarts de règlement des dettes reportées (payé − estimé).

## Annuler une action

**↶ Annuler** (ou Ctrl+Z, ⌘Z sur Mac) reprend la dernière action qui a modifié les comptes : import, saisie ou suppression d'une opération, budget, dette, transfert, rattachement d'un justificatif, clôture, règles… Le bouton indique l'action qui sera annulée. On peut annuler plusieurs fois de suite (jusqu'à 100 actions). Les étapes sont gardées dans le dossier caché `.historique` du dossier de l'association.

## Questions fréquentes

**Le contrôle est rouge : que faire ?**
Une opération manque, est en double ou a un mauvais montant. Comparer le total des opérations avec le relevé bancaire, puis les soldes au 1er janvier avec la clôture de l'exercice précédent.

**Un propriétaire a vendu son lot en cours d'année.**
Dans *Association → Répartition*, attribuer le lot au nouveau propriétaire (dans l'exercice concerné). Puis, dans la page Propriétaires, ajouter un **transfert** du solde du vendeur vers l'acheteur si c'est ce qui a été convenu.

**Le déneigement a coûté moins que l'estimation.**
C'est normal : en réglant la dette, la différence apparaît en négatif dans le réalisé du déneigement de l'année du paiement. Elle revient aux propriétaires par leur quote-part.

**Partager l'application avec un autre trésorier.**
Lui donner l'installateur (Windows, macOS ou Linux) et une copie du dossier de l'association. Aucune autre installation n'est nécessaire.
