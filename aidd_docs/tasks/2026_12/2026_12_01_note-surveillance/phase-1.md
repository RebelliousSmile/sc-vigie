---
status: todo
---

# Instruction: Formule et module `score`

## Tasks to do

1. Figer les valeurs de `plan.md` (poids, barème, seuil de couverture, bornes des lettres, plafonds) dans `docs/decisions.md` et décrire la formule, la table de rattachement et les plafonds dans un nouveau `docs/score.md`.
2. `src/score.rs` (module pur, sans horloge ni base) :
   - `Category` (cinq catégories) et `category_of(check: &str, key: &str) -> Option<Category>` par `match` sans joker ; `None` pour les contrôles hors note (`content`, `heartbeat`, `custom`, `logs`, `vulns-sync`) ; un nom absent des deux listes fait échouer un test de cohérence avec `capability::Control::ALL` et les familles `agent:*`.
   - Entrée : constats ouverts (check, clé, gravité, dérogé ou non) et, par catégorie, un état `Evaluated | NotEvaluated` fourni par l'appelant.
   - Sortie : `Score { points: u8, letter: Option<Letter>, coverage: u8, categories: [CategoryScore; 5], waived: u32, version: u16 }`.
3. Table des plafonds par (contrôle, clé), exhaustive ; pour `vulns`, lecture de la gravité déjà calculée.
4. Tests (voir critères).

## Test acceptance criteria

| Task | Acceptance criteria |
| ---- | ------------------- |
| 1 | `docs/score.md` contient la table de rattachement, le barème, les poids, les bornes des lettres et la phrase de cadrage ; `decisions.md` les reprend |
| 2 | Aucun `f32`/`f64` dans le module ; un `check` inconnu fait échouer le test de cohérence ; `ack` et `snooze` n'apparaissent pas dans l'entrée |
| 3 | Chaque plafond a un test ; un critique `content` ou `custom` ne plafonne rien et ne compte pas |
| 4 | Golden (entrées fixées → points, lettre, couverture) ; permutation des constats sans effet ; site sain = A avec couverture 100 ; un avertissement ; catégorie non évaluée = exclue de la moyenne, lettre ≤ B ; couverture < 50 = aucune lettre ; dérogation comptée et signalée ; monotonie à couverture constante (un constat de plus ne relève jamais points ni lettre), parcourue sur toutes les combinaisons de la grille |
