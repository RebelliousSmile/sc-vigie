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
│   └── api.rs            ✏️ SiteView, OverviewSite : champ additif score
├── tests/api_read.rs     ✏️ champ score dans les réponses de lecture
├── app/src/              ✏️ test de désérialisation d'une réponse avec score (`app/src/stores/stores.spec.ts`)
├── docs/api-console.md   ✏️ champs, jour UTC, sortie non destinée à un client
├── README.md             ✏️ tableau des commandes, colonne de site list
└── CHANGELOG.md          ✏️ entrée en anglais sous [Unreleased]
```

## User Journey

```mermaid
flowchart TD
  A[score_current] --> B[vigie status]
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
    Site jamais évalué => score nul: 5: cargo test
```

## Tasks to do

### `1)` CLI

> `vigie status` et `vigie site list`.

- `status` : ligne de note par site (lettre, points, couverture, version, tendance, « dont N groupes dérogés », cause du plafond) suivie de la phrase de cadrage ; la même phrase dans l'aide de la commande.
- `site list` : une colonne en dernier (lettre et points), tabulée comme les autres, sans phrase.
- Lecture de `score_current` seule, jamais de recalcul, sans échec sur une base antérieure à `SCHEMA_SCORE`.

### `2)` API

> Champs additifs de `SiteView` et `OverviewSite`.

- `score` optionnel : points, lettre ou nul, couverture, catégories, version, tendance, instant du calcul. Aucun champ existant modifié.

### `3)` Documentation

> `docs/api-console.md`, `README.md`, `CHANGELOG.md`.

- Jour UTC, tendance, champ additif, mention que la sortie console n'est pas destinée à un client ; colonne de `site list` au README, dont la phrase de la ligne 25 qui dit que le runtime est la dernière colonne ; entrée de changelog en anglais.
- Exemples en `site-a`, `site-b` et IP RFC 5737.

### `4)` Console

> Test de désérialisation.

- Un test côté console avec un champ `score` dans la réponse.

## Test acceptance criteria

| Task | Acceptance criteria |
| ---- | ------------------- |
| 1 | Sortie testée sur un site sain, un site sous le seuil de couverture et un site plafonné ; `site list` garde ses colonnes actuelles ; la phrase de cadrage figure dans `status` |
| 2 | Les schémas existants passent sans changement ; `score` est nul pour un site jamais évalué |
| 3 | Les exemples n'utilisent que `site-a`, `site-b` et des IP RFC 5737 ; l'entrée du changelog est en anglais |
| 4 | Les tests de l'application console passent sur une réponse contenant `score` |
