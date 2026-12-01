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
│   └── cli.rs            ✏️ `site list` : assertions de fin de ligne (`ends_with("\t-")`, `"\tphp"`) ; tests de `status`
├── app/src-tauri/tests/contract.rs   ✏️ `Client::overview()` et `Client::site()` réussissent avec `score`
├── docs/protocole-agent.md           ✏️ exemple de sortie de `site list` (ligne 393)
├── docs/api-console.md   ✏️ champs, jour UTC, sortie non destinée à un client
├── README.md             ✏️ tableau des commandes, colonne de site list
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
    Couverture < 50 => ni points ni lettre, couverture dite: 5: cargo test
    Points ≥ 90 avec lettre B (couverture < 100), par exemple 97 => cause du plafond indiquée: 5: cargo test
    site list tabulé => note en dernière colonne, colonnes précédentes inchangées: 5: cargo test
  section Edge case - API
    Réponse existante sans score => client console inchangé: 5: cargo test
    Base antérieure à SCHEMA_SCORE => overview et sites/id répondent 200 avec score nul: 5: cargo test
    Site jamais évalué => score nul: 5: cargo test
```

## Tasks to do

### `1)` CLI

> `vigie status` et `vigie site list`.

- `status` : ligne de note par site (lettre, points, couverture, version, tendance, « dont N groupes dérogés », cause du plafond) suivie de la phrase de cadrage ; la même phrase dans l'aide de la commande.
- `site list` : une colonne en dernier (lettre et points), tabulée comme les autres, sans phrase.
- Lecture de `score_current` et de `score_history` (tendance), jamais de recalcul, sans échec sur une base antérieure à `SCHEMA_SCORE`.

### `2)` API

> Champs additifs de `SiteView` et `OverviewSite`.

- `score` optionnel (`SiteDetail`, `OverviewSite`) : points, lettre ou nul, couverture, catégories, version, tendance, instant du calcul. Aucun champ existant modifié.

### `3)` Documentation

> `docs/api-console.md`, `README.md`, `CHANGELOG.md`.

- Jour UTC, tendance, champ additif, paragraphe « Base de données » (base ancienne : `score` nul, 200), mention que la sortie console n'est pas destinée à un client ; colonne de `site list` au README, dont la phrase de la ligne 25 qui dit que le runtime est la dernière colonne ; entrée de changelog en anglais.
- Exemples en `site-a`, `site-b` et IP RFC 5737.

### `4)` Console

> Test de désérialisation.

- `app/src-tauri/tests/contract.rs` : une base contenant `score_current` ; `Client::overview()` et `Client::site()` réussissent (serde sans `deny_unknown_fields`, `app/src-tauri/src/client.rs`) ; le test TS n'est ajouté que si un type `score` entre dans `app/src/lib/api.ts`.

## Test acceptance criteria

| Task | Acceptance criteria |
| ---- | ------------------- |
| 1 | Sortie testée sur un site sain, un site sous le seuil de couverture et un site plafonné ; `site list` garde ses colonnes actuelles ; la phrase de cadrage figure dans `status` |
| 2 | Les schémas existants passent sans changement ; `score` est nul pour un site jamais évalué |
| 3 | Les exemples n'utilisent que `site-a`, `site-b` et des IP RFC 5737 ; l'entrée du changelog est en anglais |
| 4 | `contract.rs` passe sur une base contenant `score_current` ; `tests/cli.rs` passe avec la note en dernière colonne de `site list` |
