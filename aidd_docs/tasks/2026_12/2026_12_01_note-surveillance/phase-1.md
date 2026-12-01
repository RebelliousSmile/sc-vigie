---
status: todo
---

<!-- Fill or omit these sections; never add, rename, or reorder one. -->

# Instruction: Formule et module `score`

## Architecture projection

> Tree of the final files. ✅ create · ✏️ modify · ❌ delete

```txt
.
├── docs/
│   ├── score.md          ✅ formule, table de rattachement, plafonds, barème, lettres, couverture, rétention, phrase de cadrage, jour UTC
│   └── decisions.md      ✏️ une ligne par valeur figée (poids, barème, seuils, plafonds, rétention, version 1)
└── src/
    ├── lib.rs            ✏️ pub mod score
    └── score/mod.rs      ✅ module pur : Category, category_of, Input, Score, compute
```

## User Journey

```mermaid
flowchart TD
  A[constats ouverts + état évalué par catégorie] --> B[rattachement par contrôle]
  B --> C[note par catégorie]
  C --> D[moyenne des évaluées, moins la déduction des non évaluées]
  D --> E[plafonds, couverture, lettre]
  E --> F[Score]
```

## Test Scope

```mermaid
---
title: Test scope
---
journey
  section Happy path
    Site sain, cinq catégories évaluées => 100, A, couverture 100: 5: cargo test
    Un avertissement de transport => 89, B: 5: cargo test
  section Edge case - plafonds
    1 critique + 4 avertissements + 33 informations en exposition => 64, D: 5: cargo test
    Dérive d'intégrité seule => 79, C ; critique content ou custom => sans effet: 5: cargo test
    Constat critique + contrôle en erreur => plafond conservé: 5: cargo test
  section Edge case - couverture
    Site sain sans agent => 100 points, lettre B, couverture 85: 5: cargo test
    Couverture 40 => ni points ni lettre: 5: cargo test
    Aucune catégorie évaluée, un constat d'information => ni points ni lettre: 5: cargo test
  section Edge case - propriétés
    Permutation des constats => même note: 5: cargo test
    Monotonie : un constat de plus ne relève ni points ni lettre, y compris dans une catégorie non évaluée: 5: cargo test
```

## Tasks to do

### `1)` Figer la formule

> Valeurs du plan dans `decisions.md`, formule dans `docs/score.md`.

- Figer poids, barème, seuils, lettres, plafonds, rétention (400 jours) et version 1.
- Écrire dans `docs/score.md` : jour UTC, tendance entre deux points `day` de même version, couverture = somme des poids évalués, plafond B sans agent ni inventaire (couverture 85, 75 ou 60), double effet de `inventaire-perime-*`, racine introuvable plafonnée à D, site injoignable (autres contrôles externes sautés, note vide au bout de 24 h), retrait d'un contrôle de la configuration, seuil de 24 h de l'agent, phrase de cadrage (« mesure ce que Vigie observe, ne garantit pas que le site est sûr »), points affichés avec la cause du plafond.

### `2)` Module `score`

> Pur : ni horloge, ni base, ni flottant.

- `Category` (cinq) et `category_of(Control) -> Option<Category>`, `match` exhaustif ; `None` pour les sept contrôles hors note.
- Entrée : constats ouverts (`Control`, clé, gravité) et, par catégorie, `evaluated: bool`. Sortie : `SiteScore { points: Option<u8>, letter: Option<Letter>, coverage: u8, categories, caps, version }`. Calculs en `u32`, soustraction saturante, conversion en `u8` à la fin.
- Points = max(0, `moy` des évaluées − déduction), déduction = (Σ `p × poids`) ÷ 100 sur les catégories non évaluées ; sous couverture 50, `points` et `letter` sont vides.

### `3)` Tests

- Cohérence : le `match` de `category_of` n'a aucun joker (une variante ajoutée ne compile plus) ; un test énumère le classement attendu pour attraper une variante rangée dans la mauvaise catégorie.
- Golden (valeurs du plan), permutation, grille de monotonie : évaluations fixes, 0 à n constats par gravité et par catégorie, catégories non évaluées comprises ; une baisse de gravité d'un incident existant n'entre pas dans la grille.

## Test acceptance criteria

| Task | Acceptance criteria |
| ---- | ------------------- |
| 1 | `docs/score.md` contient la table des 17 contrôles, le barème, les poids, les lettres, les plafonds, la couverture, la rétention et la phrase de cadrage ; `decisions.md` reprend chaque valeur |
| 2 | Aucun `f32` ni `f64` dans le module ; `score::compute` et `score/mod.rs` ne dépendent pas de `Store` (l'import de `Control` est admis) ; `ack`, `snooze` et constats `_veilleur` n'existent pas dans l'entrée |
| 3 | Les six valeurs de référence du plan sortent exactement, le plafond `agent:integrity` est distingué de `agent:root` et `agent:must-contain` (critiques, plafond D), le cas de perte d'évaluation (91 A puis 92 B, couverture 75) est figé, et la déduction des catégories non évaluées est testée à la main ; la permutation n'a aucun effet ; la grille de monotonie passe, dont le cas « catégorie non évaluée plus une information » et deux cas de régression de la relecture, composants évalués puis non évalués (évaluées : transport 1 critique + 1 avertissement, exposition 1 critique ; non évaluées : intégrité 1 critique + 1 avertissement, en-têtes 1 critique + 1 avertissement + 1 information ; une information ajoutée en composants : évalués, la note de composants baisse de 3 ; non évalués, la déduction reste à 14 et les points ne montent pas) ; la grille est énumérée (32 états d'évaluation × une catégorie × 0, 1, 2 et 5 constats par gravité × un pas d'ajout) et complétée par un tirage à graine fixe d'au moins 100 000 états ; constat critique avec contrôle en erreur : plafond conservé |
