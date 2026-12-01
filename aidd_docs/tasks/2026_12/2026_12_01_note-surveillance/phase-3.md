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
    Couverture < 50 => aucune lettre, couverture dite: 5: cargo test
    Site plafonné => cause indiquée: 5: cargo test
    site list tabulé => note en dernière colonne, colonnes précédentes inchangées: 5: cargo test
  section Edge case - API
    Réponse existante sans score => client console inchangé: 5: cargo test
    Site jamais évalué => score nul: 5: cargo test
```

## Tasks to do

1. `main.rs` : dans `vigie status`, ligne de note par site (lettre, points, couverture, version, tendance, « dont N dérogations valides », phrase de cadrage dans l'aide de la commande) ; dans `vigie site list`, une colonne en dernier, tabulée comme les autres. Lecture de `score_current` seule, jamais de recalcul, et sans échec sur une base antérieure à `SCHEMA_SCORE`.
2. `api.rs` : champ additif optionnel `score` dans `SiteView` et `OverviewSite` (points, lettre ou nul, couverture, catégories, version, tendance, instant du calcul) ; aucun champ existant modifié.
3. `docs/api-console.md` (jour UTC, tendance, champ additif, note interne non destinée à un client), `README.md` (commandes, colonne de `site list`) et `CHANGELOG.md` en anglais.
4. Test de désérialisation côté console avec un champ `score` ; fixtures et exemples en `site-a`, `site-b`, IP RFC 5737.

## Test acceptance criteria

| Task | Acceptance criteria |
| ---- | ------------------- |
| 1 | Sortie testée sur un site sain, un site sous le seuil de couverture et un site plafonné ; `site list` garde ses colonnes actuelles |
| 2 | Les schémas existants passent sans changement ; `score` est nul pour un site jamais évalué |
| 3 | Les exemples n'utilisent que `site-a`, `site-b` et des IP RFC 5737 ; l'entrée du changelog est en anglais |
| 4 | Les tests de l'application console passent sur une réponse contenant `score` |
