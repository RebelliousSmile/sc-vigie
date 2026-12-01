---
status: todo
---

<!-- Fill or omit these sections; never add, rename, or reorder one. -->

# Instruction: Entrées en base, historique et écriture par `tick`

## Architecture projection

> Tree of the final files. ✅ create · ✏️ modify · ❌ delete

```txt
.
├── src/score/mod.rs        ✏️ `mod inputs;`
├── tests/score_tick.rs      ✅ tests de passage via `tick::run_with` (modèle : `tests/external_checks.rs`)
├── migrations/0024.sql      ✅ score_current, score_history, index partiel
└── src/
    ├── store.rs             ✏️ MIGRATIONS (include_str 0024), SCHEMA_SCORE, lectures, écriture, purge, remove_key, test de schéma (liste des tables et index)
    ├── score/inputs.rs      ✅ assemblage des entrées depuis le Store
    └── tick.rs              ✏️ calcul et écriture après vulns_freshness, purge avec les autres, appel du calcul
```

## User Journey

```mermaid
flowchart TD
  A[tick : contrôles, incidents, failles] --> B[close_unwatched, vulns_freshness]
  B --> C[inputs : constats ouverts, état évalué]
  C --> D[score::compute]
  D --> E[score_current écrasée]
  E --> F{point à écrire ?}
  F -->|nouveau jour ou pire état| G[score_history day]
  F -->|lettre changée, 1 h passée| H[score_history letter]
  G --> I[notify]
  H --> I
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
    Site WordPress sain avec agent et référence => exposition et intégrité évaluées: 5: cargo test
    Agent sans référence d'empreintes => intégrité non évaluée: 5: cargo test
    Contrôle externe jamais exécuté, en erreur ou plus vieux que max(24 h, 2 intervalles) => non évalué: 5: cargo test
    Inventaire absent, périmé ou non rapproché, ou vulns-sync ouvert => composants non évalués: 5: cargo test
  section Edge case - constats
    Incident d'un contrôle devenu non surveillé => absent de la note du même passage: 5: cargo test
    rapprochement en échec (error_count > 0) => constat rapprochement-echec compté: 5: cargo test
    Lecture ou écriture du score en échec => l'e-mail part quand même: 5: cargo test
    Incident acquitté ou en sourdine => compté: 5: cargo test
    Groupe dérogé => compté en information, N groupes dérogés affichés: 5: cargo test
  section Edge case - historique
    Lettre qui change deux fois dans l'heure => score_current exact, point letter écrit au tick suivant l'heure: 5: cargo test
    Passage à ni points ni lettre => point letter à vide, aucun point day: 5: cargo test
  section Edge case - suppression et schéma
    vigie site remove ou site absent de la configuration => ses lignes disparaissent, un autre site garde les siennes: 5: cargo test
    Base antérieure à SCHEMA_SCORE => status et site list n'échouent pas: 5: cargo test
```

## Tasks to do

### `1)` Migration

> `migrations/0024.sql`, déclarée dans `store.rs`.

- `score_current` (site clé primaire, instant, points, lettre, couverture, version, note de chaque catégorie (NULL = aucune donnée) et drapeau `évaluée`, plafonds actifs en masque de bits (critique, intégrité, avertissement, couverture), effectifs par gravité, groupes dérogés ; entiers ou texte court, nullables). La tendance se lit dans `score_history`, avec la même garde de schéma ; `score_history` (site, instant, jour UTC, `kind`, mêmes mesures) avec index unique **partiel** `(site, jour) WHERE kind = 'day'`. Aucune donnée libre, aucun `detail`.
- `include_str!("../migrations/0024.sql")` dans `MIGRATIONS` avec son commentaire de version, `SCHEMA_SCORE = version_of(...)`, et mise à jour des listes de tables et d'index du test de schéma.

### `2)` Lectures et écritures

> `store.rs` et `score/inputs.rs`.

- Constats ouverts d'un site, acquittés et en sourdine compris, filtrés par `Control::from_name`, plus un constat `vulns` synthétisé en avertissement (clé `rapprochement-echec`) quand `error_count` de `vuln_match_state` dépasse 0.
- État évalué par catégorie : `check_runs` (résultat, âge, intervalle) pour les contrôles externes ; `Agent::last_valid_at` et surveillance de `agent:integrity` pour l'agent ; `last_inventory`, péremption, état de rapprochement et constats `vulns-sync` ouverts pour les composants.
- Groupes dérogés : `matching::report::site_results` et `counts`, agrégés par (base, clé de groupe).
- Table pure `sources_for` (voir le plan) et test sur `registry::KNOWN` et `ENRICHMENT` ; sources `agent` et `ci` déclarées : chacune fraîche et rapprochée.
- `remove_key` : les lignes de score supprimées comptent dans la valeur de retour.
- Contrôle externe : `CheckKind::interval(site)` ; `result` vide ou `last_valid_at` à `None` = non évalué ; `vulns-sync` : incidents de `_veilleur` des sources qui servent le site.
- Écriture de la ligne courante et des points `day` et `letter` selon le plan ; `purge_score_history(now)` sur le modèle de `purge_logs`.

### `3)` `tick`

> Après `close_unwatched` et `vulns_freshness`, avant `notify`.

- `score/inputs.rs` reçoit le `Ctx { agent, baseline }` construit par `tick` ; `context` reste privée et `store.agents()` est relu avant le calcul.
- Calcul pour chaque site configuré, sans budget propre ; infaillible comme `vulns_freshness` (erreur journalisée, passage continué) ; suppression de la ligne `score_current` des sites absents de la configuration ; l'historique n'est supprimé que par `site remove` et par âge.

### `4)` `remove_key`

> Suppression de l'historique.

- Les deux tables du site sont supprimées, protégées par `SCHEMA_SCORE` comme `match_tables`.

## Test acceptance criteria

| Task | Acceptance criteria |
| ---- | ------------------- |
| 1 | La migration s'applique sur une base 0023 ; le test de schéma liste les deux tables et l'index ; un point `letter` et un point `day` du même jour coexistent |
| 2 | Chaque source d'évaluation est testée seule ; acquitté, en sourdine et dérogé sont comptés ; la purge retire les points échus ; la tendance est vide si le point J − 30 manque ou si la version diffère |
| 3 | Aucun e-mail ni incident n'est produit par la note ; `serve` n'écrit rien ; un incident de contrôle non surveillé n'entre pas dans la note du même passage |
| 4 | Un site retiré n'a plus de lignes ; un autre site garde les siennes |
