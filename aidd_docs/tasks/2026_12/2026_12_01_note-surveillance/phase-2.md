---
status: todo
---

# Instruction: Historique de la note

## Tasks to do

1. `migrations/0024.sql` : table `score_history` (site, jour UTC, instant, points, lettre, couverture, version de formule, catégories en entiers) ; aucune donnée libre, aucun `detail`.
2. `store.rs` : lecture des constats ouverts et de l'âge de la dernière exécution réussie par contrôle ; écriture d'un point ; `purge_score_history(now)` sur le modèle de `purge_logs` (rétention à fixer en phase 1, 400 jours proposés).
3. `tick.rs` : après les contrôles et les incidents, calcul de la note de chaque site et écriture d'un point par jour (pire état du jour) ; un point de plus au changement de lettre, au plus un par heure ; appel de la purge avec les autres.
4. Site retiré (`vigie site remove`) : historique supprimé avec le reste.

## Test acceptance criteria

| Task | Acceptance criteria |
| ---- | ------------------- |
| 1 | La migration s'applique sur une base 0023 existante ; le test de schéma de `store.rs` liste la nouvelle table |
| 2 | Un contrôle jamais exécuté, en erreur ou plus vieux que 24 h rend sa catégorie non évaluée ; la purge retire les points échus et garde les autres |
| 3 | Deux `tick` le même jour = un point ; une chute de lettre ajoute un point, une oscillation dans l'heure n'en ajoute pas ; `serve` n'écrit rien ; aucun e-mail n'est émis par la note |
| 4 | `site remove` supprime l'historique ; un autre site garde le sien |
