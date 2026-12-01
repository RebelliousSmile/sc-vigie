---
status: todo
---

<!-- Fill or omit these sections; never add, rename, or reorder one. -->

# Instruction: Entrées en base, historique et écriture par `tick`

## Architecture projection

> Tree of the final files. ✅ create · ✏️ modify · ❌ delete

```txt
.
├── migrations/0024.sql   ✅ score_current, score_history
└── src/
    ├── store.rs          ✏️ SCHEMA_SCORE, lectures des entrées, écriture, purge, remove_key
    ├── score.rs          ✏️ fonction d'assemblage des entrées (hors du calcul pur)
    └── tick.rs           ✏️ calcul et écriture après F7, purge avec les autres
```

## User Journey

```mermaid
flowchart TD
  A[tick : contrôles, incidents, failles F7] --> B[lecture des constats ouverts et de l'état de chaque contrôle]
  B --> C[score::compute]
  C --> D[score_current écrasée]
  D --> E{point à écrire ?}
  E -->|nouveau jour ou pire état| F[score_history day]
  E -->|changement de lettre, 1 h passée| G[score_history letter]
  F --> H[e-mails]
  G --> H
```

## Test Scope

```mermaid
---
title: Test scope
---
journey
  section Happy path
    Deux tick le même jour => un seul point day, à l'état le plus bas: 5: cargo test
    Correction dans la journée => score_current remonte, le point day reste au pire: 5: cargo test
  section Edge case - évaluation
    Site WordPress sain avec agent => exposition et intégrité évaluées: 5: cargo test
    Contrôle externe jamais exécuté, en erreur ou plus vieux que max(24 h, 2 intervalles) => non évalué: 5: cargo test
    Inventaire absent ou périmé, ou vulns-sync ouvert => composants non évalués: 5: cargo test
  section Edge case - historique
    Chute de lettre puis oscillation dans l'heure => un seul point letter: 5: cargo test
    Site sans aucune donnée => score_current vide, aucune ligne d'historique: 5: cargo test
  section Edge case - suppression
    vigie site remove ou site absent de la configuration => ses lignes disparaissent, un autre site garde les siennes: 5: cargo test
    Base antérieure à SCHEMA_SCORE => status et site list n'échouent pas: 5: cargo test
```

## Tasks to do

1. `migrations/0024.sql` : `score_current` (site clé primaire, instant, points, lettre, couverture, version, une colonne par catégorie, dérogations valides, tous entiers ou texte court, nullable) ; `score_history` (site, instant, jour UTC, `kind` `day` ou `letter`, mêmes mesures ; index unique (site, jour) pour `day`). Aucune donnée libre, aucun `detail`.
2. `store.rs` : constante `SCHEMA_SCORE` et garde de version comme `SCHEMA_VULNS_MATCH` ; lecture des constats ouverts d'un site ; lecture de l'état évalué par catégorie : `check_runs` (résultat non en erreur, âge) pour les contrôles externes, `Agent::last_valid_at` pour `agent:*`, `last_inventory` et la date de déclaration pour `vulns`, constats `vulns-sync` ouverts de `_veilleur` ; nombre de dérogations valides (`vuln_waivers`) ; écriture de la ligne courante, des points `day` et `letter` ; `purge_score_history(now)` sur le modèle de `purge_logs`.
3. `tick.rs` : après F7 et avant les e-mails, sous le budget d'échéance du passage (budget épuisé : ligne courante gardée) ; règle d'écriture du plan ; purge des sites absents de la configuration, avec les autres purges.
4. `remove_key` supprime les deux tables du site, protégé par `SCHEMA_SCORE`.

## Test acceptance criteria

| Task | Acceptance criteria |
| ---- | ------------------- |
| 1 | La migration s'applique sur une base 0023 ; le test de schéma de `store.rs` liste les deux tables |
| 2 | Les trois sources d'évaluation sont testées une à une ; la purge retire les points échus et garde les autres ; la tendance renvoie vide si le point J − 30 manque ou si la version diffère |
| 3 | Aucun e-mail ni incident n'est produit par la note ; `serve` n'écrit rien ; budget épuisé : ligne courante inchangée |
| 4 | Un site retiré n'a plus de lignes ; un autre site garde les siennes |
