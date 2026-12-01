---
status: todo
---

<!-- Fill or omit these sections; never add, rename, or reorder one. -->

# Instruction: Entrées en base, historique et écriture par `tick`

## Architecture projection

> Tree of the final files. ✅ create · ✏️ modify · ❌ delete

```txt
.
├── tests/cli.rs             ✏️ ligne ~57 : `SCHEMA_ERRORS` devient `SCHEMA_SCORE`, commentaire « dernière migration » (la suite reste verte dès la migration)
├── src/vulns/sync/registry.rs ✏️ `Registered::ready`
├── migrations/0024.sql      ✅ score_current, score_history, index partiel, check_runs.last_ok
├── tests/support/schema23.rs ✅ helper commun : `include_str!` des migrations 0001 à 0023 puis `user_version = 23`, pour l'API, l'ingestion, le premier `tick` et `status`/`site list`
├── tests/ingest.rs          ✏️ ingestion sur base à 23
├── tests/cli.rs             ✏️ `site remove` avec et sans clé (assertion ligne 657 incluse)
├── tests/api_read.rs        ✏️ garde de non-régression sur base à 23
├── tests/score_tick.rs      ✅ tests de passage via `tick::run_with` (modèle : `tests/external_checks.rs`)
└── src/
    ├── site_score/mod.rs         ✏️ `pub mod inputs;`
    ├── site_score/inputs.rs      ✅ assemblage des entrées depuis le Store
    ├── store.rs             ✏️ MIGRATIONS (include_str 0024), SCHEMA_SCORE, `record_result_in` écrit `last_ok`, lectures, écriture, purge, remove_key, test de migration et de schéma
    ├── vulns/matching/report.rs  ✏️ `waived_groups` publique
    ├── main.rs              ✏️ message de `site remove`
    └── tick.rs              ✏️ calcul et écriture après vulns_freshness, purge avec les autres, en-tête de module (étape de calcul de la note)
```

## User Journey

```mermaid
flowchart TD
  A[tick : contrôles, incidents, failles] --> B[close_unwatched, vulns_freshness]
  B --> C[inputs : constats ouverts, état évalué, groupes dérogés]
  C --> D[site_score::compute]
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
    Agent muet avec agent_silence supérieur à 24 h => seuil max(24 h, agent_silence) respecté: 5: cargo test
    Site WordPress sain avec agent et référence => exposition et intégrité évaluées: 5: cargo test
    Agent sans référence d'empreintes => intégrité non évaluée: 5: cargo test
    Une erreur transitoire d'un contrôle externe => évaluation conservée grâce à last_ok: 5: cargo test
    Contrôle externe sans succès depuis plus de max(24 h, 2 intervalles) => non évalué: 5: cargo test
    Premier tick après migration (last_ok rempli) => exactement un point letter initial par site, puis aucun: 5: cargo test
    Site ajouté => un point letter initial, puis aucun tant que la lettre ne change pas: 5: cargo test
    Changement de version de formule dans la journée => le point day de la nouvelle version remplace l'ancien (comparaison du rang en Rust): 5: cargo test
    last_ok conservé après une erreur, écrasé par un succès, intact après record_run: 5: cargo test
    Inventaire absent, périmé ou non rapproché => composants non évalués: 5: cargo test
    Cas positif composants évalués testé sur un site generic ou prestashop, le cas WordPress ne testant que source-refusee:wordfence (la constante de relecture reste None): 5: cargo test
    Source attendue non déclarée ou jamais chargée (dont source du CMS) => composants non évalués: 5: cargo test
    vulns-sync ouvert pour une source qui sert le site => composants non évalués, pour une autre => évalués: 5: cargo test
  section Edge case - constats
    Incident d'un contrôle devenu non surveillé ou clé d'agent retirée => absent de la note du même passage, points qui peuvent monter, couverture réduite: 5: cargo test
    Inventaire vide ou sans écosystème retenu => composants non évalués: 5: cargo test
    rapprochement en échec (error_count > 0) => constat rapprochement-echec compté: 5: cargo test
    Incident acquitté ou en sourdine => compté: 5: cargo test
    Groupe dérogé => compté en information, N groupes dérogés affichés: 5: cargo test
    Échéance de la boucle de notes dépassée (send_reserve au moins égal à send_budget) => premier site noté, les autres gardent leur ligne, e-mails envoyés: 5: cargo test
    Lecture ou écriture du score en échec (table score_current ou score_history supprimée) => l'e-mail part quand même, mêmes notifications qu'avant: 5: cargo test
  section Edge case - historique
    Premier calcul non vide => un point letter, premier calcul vide => aucun point: 5: cargo test
    Lettre qui change deux fois dans l'heure => score_current exact, point letter écrit au tick suivant l'heure: 5: cargo test
    Passage à ni points ni lettre => point letter à vide, aucun point day: 5: cargo test
  section Edge case - suppression et schéma
    vigie site remove avec clés => historique et ligne courante supprimés, un autre site garde les siens: 5: cargo test
    vigie site remove d'un site sans clé => commande refusée, historique conservé: 5: cargo test
    Garde de non-régression, overview et sites/id sur une base à 23 => 200, last_ok non lu: 5: cargo test
    Ingestion d'un rapport d'agent sur une base à 23 (tests/ingest.rs) => accepté, last_ok non écrit: 5: cargo test
    Chaque code de raison, dont source-refusee avec Wordfence refusée, source-non-declaree et source-non-chargee: 5: cargo test
    Site absent de la configuration => sa ligne score_current disparaît, son historique reste jusqu'à l'âge: 5: cargo test
```

## Tasks to do

### `1)` Migration

> `migrations/0024.sql`, déclarée dans `store.rs`.

- `score_current` (site clé primaire, `at`, points, lettre, couverture, version, note de chaque catégorie (NULL = aucune donnée) et drapeau `évaluée` et sa raison en code court, plafonds actifs en masque de bits (critique, intégrité, avertissement, couverture), effectifs par gravité, groupes dérogés ; entiers ou texte court, nullables) ; `score_history` (site, `at`, jour UTC, `kind`, mêmes mesures) avec index unique **partiel** `(site, jour) WHERE kind = 'day'` (le point `day` est lu, comparé par `Rank` en Rust, puis inséré ou mis à jour dans la transaction `Immediate` ; l'`ON CONFLICT ... WHERE kind = 'day'` ne sert qu'à l'unicité). Aucune donnée libre, aucun `detail`. La tendance se lit dans `score_history`, avec la même garde de schéma.
- `record_result_in` (qui reçoit une `&Connection`, parfois une transaction) a deux `INSERT`, choisis par `PRAGMA user_version` lu sur la connexion via une fonction libre `schema_version_of(&Connection)` ; `record_run` ne change pas, son `INSERT` ne cite pas `last_ok`.
- `ALTER TABLE check_runs ADD COLUMN last_ok INTEGER` puis `UPDATE check_runs SET last_ok = last_run WHERE result IN ('ok','finding')` ; `record_result_in` l'écrit à l'insertion par `CASE WHEN ?4 <> 'error' THEN ?3 END` (paramètres positionnels de l'`INSERT` existant) et dans la clause de conflit par `CASE WHEN excluded.result <> 'error' THEN excluded.last_run ELSE check_runs.last_ok END`, `record_run` la laisse intacte ; `check_results()` et `CheckRun` restent inchangés (un lecteur sur une base non migrée ne doit pas échouer) : une fonction dédiée `last_ok_by_check`, gardée par `SCHEMA_SCORE`, lit `last_ok` ; le test de colonnes de `check_runs` est mis à jour.
- `include_str!("../migrations/0024.sql")` dans `MIGRATIONS` avec son commentaire de version, `SCHEMA_SCORE = version_of(...)`. Mettre à jour le test de migration (`store.rs` ~4155) : garder `SCHEMA_SNOOZE + 1 == SCHEMA_ERRORS`, ajouter `SCHEMA_ERRORS + 1 == SCHEMA_SCORE` et **remplacer** `assert_eq!(SCHEMA_ERRORS, MIGRATIONS.len())` (ligne ~4155, qui échouerait) par `SCHEMA_SCORE == MIGRATIONS.len()`, et lister dans les attentes de schéma (liste ~3659, index ~3679, tables ~3718, triées par type puis nom : `score_current` et `score_history` entre `reports` et `site_inventory`, l'index du point `day` entre `log_verdicts_score` et `site_inventory_components_base` ; `MIGRATIONS` est privé : les tests d'intégration appliquent les fichiers 0001 à 0023 puis `user_version`, les tests unitaires de `store.rs` appliquent `MIGRATIONS[..23]` puis `user_version = 23` )
- Helper de test : `tests/support/schema23.rs` est le seul moyen de fabriquer une base à 23 dans les tests d'intégration (les tests unitaires de `store.rs` appliquent `MIGRATIONS[..23]`) les tables `score_current` et `score_history`, l'index partiel et la colonne `check_runs.last_ok`.

### `2)` Lectures et écritures

> `store.rs`, `site_score/inputs.rs`, `matching/report.rs`.

- Constats ouverts d'un site, acquittés et en sourdine compris, filtrés par `Control::from_name` (clé de constat lue par `Incident::finding_key()`), plus un constat `vulns` en avertissement (clé `rapprochement-echec`) quand `error_count` de `vuln_match_state` dépasse 0.
- État évalué par catégorie : `last_ok` par `last_ok_by_check` (gardée par `SCHEMA_SCORE`) et `CheckKind::interval(site)` pour les contrôles externes ; `Agent::last_valid_at` (seuil max(24 h, `site.agent_silence`)) et surveillance de `agent:integrity` pour l'agent ; pour les composants : dernier inventaire non périmé (`seen_at`), `vuln_match_state` (`inventory_id`, `active_run`, `match_epoch` = `epoch::match_epoch(conn, &epoch::declared_vulns(config))`, `error_count` = 0), les sources attendues (`sources_for` pour le CMS et les écosystèmes du dernier inventaire) contre `registry::declared(config)`, `vuln_sources.active_generation` > 0 de chacune, et constats `vulns-sync` ouverts de `_veilleur` pour ces sources, `kev` et `epss`.
- `sources_for(kind, écosystèmes)` pure, dans `site_score/inputs.rs`, avec un test sur `registry::KNOWN` et `ENRICHMENT` : chaque identifiant est classé. États des sources dans l'ordre du plan : `registry::declared(config)` ; `registry::build_with(config, id)` puis `ready(&SyncContext)` (lu à chaque `tick`, mis en cache pour le passage) ; `vuln_sources.active_generation`. Fonctions de lecture publiques gardées par `SCHEMA_SCORE` : `score_current(site)`, `score_all()`, `score_trend(site, version)`. Sources `agent` et `ci` déclarées : chacune reçue, fraîche et rapprochée.
- `waived_groups(results, rows, now)` publique dans `matching/report.rs` ; lue seulement si un incident `vulns` est ouvert ou si le site a une dérogation valide.
- Écriture de la ligne courante et des points `day` et `letter` selon le plan, dans une seule transaction `Immediate` par site ; `pub fn record_score(...)` (écriture publique, nécessaire à `tests/score_tick.rs` et à `app/src-tauri/tests/contract.rs`) et `purge_score_history(now)` (conserve le dernier point `letter` de chaque site) sur le modèle de `purge_logs`.

### `3)` `tick`

> Après `close_unwatched` et `vulns_freshness`, avant `notify`.

- `site_score/inputs.rs` reçoit le `Ctx { agent, baseline }` construit par `tick` ; `context` reste privée ; `store.agents()` est relu avant le calcul.
- Calcul pour chaque site configuré, sous l'échéance du plan (`start + send_budget − send_reserve`) ; ligne `score_current` réécrite seulement si la note a changé ou a plus de 10 minutes ; infaillible comme `vulns_freshness` (erreur journalisée, passage continué) ; suppression de la ligne `score_current` des sites absents de la configuration.

### `4)` `remove_key`

> Suppression de l'historique.

- Les deux tables du site sont supprimées dans la transaction existante, protégées par `SCHEMA_SCORE` comme `match_tables` ; le retour reste celui des clés ; les tables de note ne sont supprimées que si `removed > 0` ; le message garde le préfixe « clés et inventaires de <site> retirés » (assertion de `tests/cli.rs:657`) et dit que l'historique part, un site sans clé garde ses notes, test des deux cas.

## Test acceptance criteria

| Task | Acceptance criteria |
| ---- | ------------------- |
| 1 | La migration s'applique sur une base 0023 ; le test de migration et de schéma passe avec les nouvelles tables, colonne et index ; un point `letter` et un point `day` du même jour coexistent |
| 2 | Chaque source d'évaluation est testée seule ; acquitté, en sourdine et dérogé sont comptés ; la purge retire les points échus ; la tendance est vide si le point J − 30 manque ou si la version diffère |
| 3 | Aucun e-mail ni incident n'est produit par la note ; `serve` n'écrit rien ; un incident de contrôle non surveillé n'entre pas dans la note du même passage |
| 4 | Un site retiré n'a plus de lignes de score ; un autre site garde les siennes |
