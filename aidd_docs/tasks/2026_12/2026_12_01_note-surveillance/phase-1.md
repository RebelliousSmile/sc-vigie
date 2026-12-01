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
│   ├── score.md          ✅ formule, table de rattachement, plafonds, barème, lettres, rétention, phrase de cadrage, jour UTC
│   └── decisions.md      ✏️ une ligne par valeur figée (poids, barème, seuils, plafonds, rétention, version 1)
└── src/
    ├── lib.rs            ✏️ pub mod score
    └── score.rs          ✅ module pur : Category, category_of, Evidence, Score, compute
```

## User Journey

```mermaid
flowchart TD
  A[constats ouverts + état évalué par catégorie] --> B[rattachement par contrôle]
  B --> C[note par catégorie]
  C --> D[moyenne pondérée entière]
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
    Un avertissement ouvert => points ≤ 89, lettre B: 5: cargo test
  section Edge case - plafonds
    Un critique => ≤ 64 ; agent:integrity ouvert => ≤ 79 ; critique content ou custom => sans effet: 5: cargo test
    Constat critique + contrôle en erreur => plafond conservé: 5: cargo test
  section Edge case - couverture
    Catégorie non évaluée sans constat => exclue, lettre ≤ B ; couverture < 50 => aucune lettre: 5: cargo test
    Aucune catégorie évaluée ni constat => points vides, sans panique: 5: cargo test
  section Edge case - propriétés
    Permutation des constats => même note: 5: cargo test
    Monotonie à évaluations fixes : un constat de plus ne relève ni points ni lettre: 5: cargo test
```

## Tasks to do

1. Figer dans `docs/decisions.md` et décrire dans `docs/score.md` les valeurs du plan (poids, barème, seuils, lettres, plafonds, rétention 400 jours, version 1) ; y écrire que le jour est UTC, que la tendance exige la même version de formule, qu'un site sans agent plafonne à B, et la phrase de cadrage (« mesure ce que Vigie observe, ne garantit pas que le site est sûr »).
2. `src/score.rs`, sans horloge, base ni flottant :
   - `Category` (cinq) et `category_of(check) -> Option<Category>` par `match` sans joker ; `None` pour les sept contrôles hors note.
   - Entrée : constats ouverts (contrôle, clé, gravité) et, par catégorie, `evaluated: bool`. Sortie : `Score { points: Option<u8>, letter: Option<Letter>, coverage: Option<u8>, categories, version }`.
   - Une catégorie entre dans la moyenne si évaluée ou porteuse d'un constat ouvert ; la couverture ne compte que les évaluées.
3. Test de cohérence : chaque nom de `capability::Control::ALL` est classé, en note ou hors note, et un nom inconnu de `category_of` échoue ; les noms viennent du registre, jamais d'une liste recopiée.

## Test acceptance criteria

| Task | Acceptance criteria |
| ---- | ------------------- |
| 1 | `docs/score.md` contient la table des 17 contrôles, le barème, les poids, les lettres, les plafonds, la rétention et la phrase de cadrage ; `decisions.md` reprend chaque valeur |
| 2 | Aucun `f32` ni `f64` dans le module ; golden (entrées fixées → points, lettre, couverture) pour un site sain, un avertissement, un critique, 1 critique + 4 avertissements + 33 informations, un site sans agent ; permutation sans effet ; monotonie sur la grille (évaluations fixes, 0 à n constats par gravité et catégorie) ; constat critique avec contrôle en erreur : plafond conservé ; aucune catégorie : `points` vide ; `ack`, `snooze` et constats `_veilleur` n'existent pas dans l'entrée |
| 3 | Ajouter un contrôle à `Control::ALL` sans le classer fait échouer le test |
