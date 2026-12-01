---
status: todo
---

<!-- Fill or omit these sections; never add, rename, or reorder one. -->

# Instruction: Affichage et documentation

## Architecture projection

> Tree of the final files. ✅ create · ✏️ modify · ❌ delete

```txt
.
├── src/
│   ├── main.rs           ✏️ status, site list
│   └── api.rs            ✏️ SiteDetail, OverviewSite : champ additif `score`, en dernier
├── tests/
│   ├── api_read.rs       ✏️ champ score dans les réponses, et base antérieure à `SCHEMA_SCORE` (`score: null`, 200)
│   └── cli.rs            ✏️ `site list` : assertions de fin de ligne (lignes ~344-345 `"\t-"`, ~353 `"\tphp"`, ~632 `"\tstatic"`) ; tests de `status` et de `--help`
├── app/src/lib/api.ts                ✏️ type `score`, seulement si un test TS est ajouté
├── app/src-tauri/tests/contract.rs   ✏️ `Client::overview()` et `Client::site()` réussissent avec `score`
├── docs/
│   ├── api-console.md    ✏️ champs, jour UTC, paragraphe « Base de données », sortie non destinée à un client
│   ├── audit-chemin-critique.md  ✏️ colonnes de `site list` citées par rang (l. 117-122)
│   ├── hebergement.md    ✏️ ligne « 0024 non déployée » (comme 0022), retour arrière, jeton Wordfence lu par `tick` ; ligne de retour arrière (une base 0024 est refusée par l'ancien binaire) ; `protocole-agent.md:393` et `hebergement.md:177` citent `site list` sans colonne : rien à changer
│   └── score.md          ✏️ (créé en phase 1)
├── docs/failles.md       ✏️ jeton Wordfence lu aussi par `tick`
├── README.md             ✏️ lignes 9-13 (lien `docs/score.md`), 22 (`tick`), 24 (`status`), 25 (`site list`), 37 (`site remove` : l'historique de note part avec les clés)
├── tests/support/schema23.rs  réutilisé sans modification (créé en phase 2) pour `status` et `site list` sur base antérieure
└── CHANGELOG.md          ✏️ entrée en anglais sous [Unreleased]
```

## User Journey

```mermaid
flowchart TD
  A[score_current et score_history] --> B[vigie status]
  A --> C[vigie site list]
  A --> D[GET /api/v1/overview et /sites/id]
```

## Test Scope

```mermaid
---
title: Test scope
---
journey
  section Happy path
    Site sain => status montre lettre, points, couverture, version: 5: cargo test
  section Edge case - affichage
    Couverture inférieure à 50 => ni points ni lettre, couverture dite: 5: cargo test
    Points ≥ 90 avec lettre B (couverture inférieure à 100), par exemple 97 => cause du plafond indiquée: 5: cargo test
    site list tabulé => note en dernière colonne, colonnes précédentes inchangées: 5: cargo test
    Base absente ou antérieure => colonne note à n/d, la base n'est pas créée: 5: cargo test
    Couverture 40 => site list affiche - -/40, status montre les critiques ouverts: 5: cargo test
    Incident content de clé unreachable ouvert => status affiche injoignable à côté de la note: 5: cargo test
    Incident content de clé keyword ouvert => status n'affiche pas injoignable: 5: cargo test
    vigie status --help => phrase de cadrage présente: 5: cargo test
  section Edge case - API
    Réponse existante sans score => client console inchangé: 5: cargo test
    Site jamais évalué => score nul: 5: cargo test
    Base antérieure à SCHEMA_SCORE => overview et sites/id répondent 200 avec score nul: 5: cargo test
```

## Tasks to do

### `1)` CLI

> `vigie status` et `vigie site list`.

- `status` : ligne de note par site (lettre, points, couverture, version, âge du calcul, tendance, « dont N groupes dérogés », cause du plafond (libellés exacts du plan), raison de chaque catégorie non évaluée, nombre de critiques ouverts sous couverture 50, « injoignable » quand l'incident `content` de clé `unreachable` est ouvert) suivie de la phrase de cadrage ; la même phrase dans l'aide de la commande.
- `site list` : une colonne en dernier, `lettre points/couverture` (par exemple `B 100/85`), `- -/40` sous couverture 50, `n/d` seulement sans ligne `score_current`, tabulée comme les autres, sans phrase ; le runtime n'est plus la dernière colonne.
- Lecture de `score_current` et de `score_history` (tendance), jamais de recalcul, sans échec ni création de base si elle est absente ou antérieure à `SCHEMA_SCORE` ; toute erreur de lecture de la note (table absente malgré `user_version` ≥ 24) est journalisée par `log::error!` et affichée `n/d` (CLI) ou `score: null` (API), jamais propagée.

### `2)` API

> Champs additifs de `SiteDetail` et `OverviewSite`.

- `score` optionnel : points, lettre ou nul, couverture, catégories, version, tendance, instant du calcul. Aucun champ existant modifié.

### `3)` Documentation

> `docs/api-console.md`, `README.md`, `CHANGELOG.md` et les docs qui citent les colonnes de `site list`.

- Jour UTC, tendance, champ additif, paragraphe « Base de données » (base ancienne : `score` nul, 200), mention que la sortie console n'est pas destinée à un client.
- README (ligne 37 `site remove` : l'historique de note part avec les clés ; ligne 22 `tick` : « calcule la note » ; lignes 9-13 : lien vers `docs/score.md` ; ligne 24, `vigie status` : ligne de note, couverture, version, tendance, raison ; ligne 25 : le runtime n'est plus en dernière colonne), `audit-chemin-critique.md` (correction aussi d'un défaut existant, à dire au changelog ; remplacer le test de colonne par `$0 !~ /\tphp(\t|$)/`, indépendant du nombre de colonnes du binaire déjà en place, et « quatrième colonne » par une formulation sans rang ; l'ajout d'une dernière colonne ne change aucun rang), `hebergement.md` (retour arrière) ; `inventaire.md:74` ne cite pas l'ordre des colonnes : rien à changer ; entrée de changelog en anglais.
- `hebergement.md` : ligne « migration `0024.sql`, issue #66 : non déployée » comme pour 0022 ; `failles.md` et `hebergement.md` : le jeton Wordfence est désormais aussi lu par `tick` (permissions du fichier, même utilisateur `vigie`) ;  `docs/score.md` : exemples de sortie de `status` et de `site list`.
- Exemples en `site-a`, `site-b` et IP RFC 5737.

### `4)` Console

> Contrat de lecture côté Rust.

- `app/src-tauri/tests/contract.rs` : une base contenant `score_current` ; `Client::overview()` et `Client::site()` réussissent (serde sans `deny_unknown_fields`, `app/src-tauri/src/client.rs`) ; un test TS n'est ajouté que si un type `score` entre dans `app/src/lib/api.ts`.

## Test acceptance criteria

| Task | Acceptance criteria |
| ---- | ------------------- |
| 1 | La phrase de cadrage et les libellés de plafond du plan sont asserts à l'identique ; sortie testée sur un site sain, un site sous le seuil de couverture et un site plafonné ; les trois assertions de `site list` de `tests/cli.rs` sont adaptées ; la phrase de cadrage figure dans `status` et dans l'aide |
| 2 | Les schémas existants passent sans changement ; `score` est nul pour un site jamais évalué |
| 3 | Les exemples n'utilisent que `site-a`, `site-b` et des IP RFC 5737 ; l'entrée du changelog est en anglais |
| 4 | `contract.rs` passe sur une base contenant `score_current` |
