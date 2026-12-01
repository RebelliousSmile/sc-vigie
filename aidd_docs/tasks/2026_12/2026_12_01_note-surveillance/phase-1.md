---
status: todo
---

<!-- Fill or omit these sections; never add, rename, or reorder one. -->

# Instruction: Formule et module `site_score`

## Architecture projection

> Tree of the final files. ✅ create · ✏️ modify · ❌ delete

```txt
.
├── docs/
│   ├── score.md          ✅ formule, table de rattachement, plafonds, barème, lettres, couverture, rétention, phrase de cadrage, jour UTC
│   └── decisions.md      ✏️ une ligne datée (2026-12-01) par valeur figée, au format du registre (poids, barème, seuils, plafonds, rétention, version 1)
└── src/
    ├── lib.rs                ✏️ pub mod site_score
    └── site_score/mod.rs     ✅ module pur : Category, category_of, Input, SiteScore, Rank, compute
```

```txt
.
└── tests/site_score.rs       ✅ golden, permutation, perte d'évaluation, grille et tirage (xorshift local), codes de raison
```

## User Journey

```mermaid
flowchart TD
  A[constats ouverts + état évalué par catégorie + groupes dérogés] --> B[rattachement par contrôle]
  B --> C[note par catégorie]
  C --> D[points : moyenne pondérée à poids plein]
  D --> E[plafonds de gravité]
  E --> F[couverture : lettre ≤ B sous 100, aucune lettre sous 50]
  F --> G[SiteScore]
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
    Dérive d'intégrité seule => 79, C: 5: cargo test
    agent root ou must-contain critique => D: 5: cargo test
    Critique content ou custom => sans effet: 5: cargo test
    Constat critique + contrôle en erreur => plafond conservé: 5: cargo test
  section Edge case - couverture
    Site sain sans agent => 100 points, lettre B, couverture 85: 5: cargo test
    Couverture 40 (transport et intégrité évalués seuls, 25 + 15) => ni points ni lettre: 5: cargo test
    Critique, dérive d'empreinte et avertissement ouverts ensemble => cause du plafond le plus bas affichée, masque complet conservé: 5: cargo test
    Aucune catégorie évaluée => ni points ni lettre: 5: cargo test
    Perte d'évaluation de transport (9 informations, 1 information en composants, intégrité et en-têtes) => 91 points, lettre A puis B: 5: cargo test
    Racine introuvable (agent root critique) sur un site sain => D, cause indiquée: 5: cargo test
    Pire état du jour (lettre la plus basse d'abord, 95 B avant 100 A, puis points, puis couverture): 5: cargo test
  section Edge case - propriétés
    Permutation des constats => même note: 5: cargo test
    Un constat de plus ou une perte d'évaluation ne relèvent ni points ni lettre: 5: cargo test
```

## Tasks to do

### `1)` Figer la formule

> Valeurs du plan dans `decisions.md`, formule dans `docs/score.md`.

- Figer poids, barème, seuils, lettres, plafonds, rétention (400 jours) et version 1.
- Écrire dans `docs/score.md` : jour UTC, tendance entre les points courants et le point `day` de J − 30 de même version, couverture = somme des poids évalués, points = observation de problèmes (à lire avec la couverture), plafond B sans agent ni inventaire (couverture 85, 75 ou 60), double effet de `inventaire-perime-*` et du rapprochement en échec, racine introuvable plafonnée à D, site injoignable (note inchangée un jour, « injoignable » dans `status`), tous les sites WordPress à B au plus tant que Wordfence est refusé, coût des informations dérogées, agent muet, seuil max(24 h, `agent_silence`), retour arrière (une base 0024 est refusée par l'ancien binaire), retrait d'un contrôle, `site remove` sans clé, phrase de cadrage et libellés exacts des causes de plafond (constantes du plan, testées), raison de chaque catégorie non évaluée et sa table de précédence (celle du plan), cause du plafond affichée avec les points, accès de `tick` au jeton Wordfence (jusqu'ici lu par `vulns sync` seul, même utilisateur `vigie`), `site remove` : l'historique de note est conservé pour un site sans clé alors que les rapports, logs et inventaires partent déjà (exception volontaire), état vide ignoré par le point `day` (« ni points ni lettre » est plus bas que F pour la lettre seulement).

### `2)` Module `site_score`

> Pur : ni horloge, ni base, ni flottant.

- `Category` (cinq) et `category_of(Control) -> Option<Category>`, `match` exhaustif ; `None` pour les sept contrôles hors note.
- Entrée : constats ouverts (`Control`, clé, gravité), par catégorie `evaluated: bool` et sa `reason: Option<Reason>` (code court, reprise telle quelle dans `SiteScore.categories`), et `waived_groups: u32`. Sortie : `SiteScore { points: Option<u8>, letter: Option<Letter>, coverage: u8, categories, caps, waived_groups, version }`. Calculs en `u32`, conversion en `u8` à la fin.
- `impl Display for Reason` (codes courts et rendu « composants non évalués : source wordfence refusée ») et les constantes de libellés (causes de plafond, phrase de cadrage) vivent dans le module pur ; la phase 3 ne fait que les afficher.
- Une clé de rang `Rank { letter, points, coverage }` (« vide » le plus bas, puis lettre, points, couverture croissants) est exposée par `SiteScore` ; c'est elle que `tick` compare en Rust pour le point `day` (pas d'`Ord` sur `SiteScore`, qui porte aussi des catégories et des plafonds).
- Points = Σ(poids × note) ÷ 100 sur les cinq catégories, plafonds de gravité ensuite ; couverture < 100 → lettre ≤ B ; couverture < 50 → `points` et `letter` vides.

### `3)` Tests

- Le `match` de `category_of` n'a aucun joker ; un test énumère le classement attendu pour attraper une variante rangée dans la mauvaise catégorie.
- Golden (valeurs du plan), permutation, perte d'évaluation, plafond `agent:integrity` distingué de `agent:root` et `agent:must-contain`.
- Ordre de la lettre : « ni points ni lettre » est plus bas que F.
- Table des codes de raison : un test par code, dont le rendu « composants non évalués : source wordfence refusée ».
- Grille : 32 états d'évaluation × une catégorie × 0, 1, 2 et 5 constats par gravité × un pas d'ajout (et, pour chaque état, la perte d'une évaluation), complétée par un tirage à graine fixe incluant la dérive `agent:integrity` et les cinq catégories à la fois (xorshift local au test, aucune crate de hasard) d'au moins 100 000 états.

## Test acceptance criteria

| Task | Acceptance criteria |
| ---- | ------------------- |
| 1 | `docs/score.md` contient la table des 17 contrôles, le barème, les poids, les lettres, les plafonds, la couverture, la rétention et la phrase de cadrage ; `decisions.md` reprend chaque valeur |
| 2 | `#![deny(clippy::float_arithmetic)]` sur `src/site_score` et aucun `f32` ni `f64` ; `site_score::compute` et `site_score/mod.rs` ne dépendent pas de `Store` (l'import de `Control` est admis) ; `ack`, `snooze` et constats `_veilleur` n'existent pas dans l'entrée |
| 3 | Les huit valeurs de référence du plan (dont la racine introuvable) sortent exactement ; la permutation n'a aucun effet ; la grille et le tirage (graine fixe) ne trouvent aucune montée de points ni de lettre, ni pour un constat de plus ni pour une perte d'évaluation |
