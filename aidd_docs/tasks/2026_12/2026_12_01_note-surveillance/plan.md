---
objective: "Chaque site a une note de surveillance (lettre, entier 0 à 100, couverture, version de formule), calculée par une fonction pure, historisée par `tick`, visible dans `status`, `site list` et l'API de la console."
status: todo
issue_number: 66
---

<!-- Fill or omit these sections; never add, rename, or reorder one. -->

# Plan: Note de surveillance par site (issue #66)

## Overview

| Field      | Value |
| ---------- | ----- |
| **Goal**   | Donner à l'exploitant une note synthétique, explicable et stable, sur laquelle communiquer avec ses clients |
| **Source** | Issue #66 ; `src/finding.rs`, `src/capability.rs` (registre des 17 contrôles), `src/store.rs`, `src/tick.rs`, `docs/api-console.md` ; deux relectures indépendantes du 2026-12-01 |

## Phases

| #   | Phase | File |
| --- | ----- | ---- |
| 1   | Formule, table de rattachement, module `score` pur, décisions | [`phase-1.md`](./phase-1.md) |
| 2   | Entrées lues en base, historique (migration 0024), écriture par `tick`, purge | [`phase-2.md`](./phase-2.md) |
| 3   | Affichage : `status`, `site list`, API, documentation | [`phase-3.md`](./phase-3.md) |

## Decisions

| Decision | Why |
| -------- | --- |
| **Rattachement par nom de contrôle, table fermée** (`match` sans joker, comme `capability.rs`). transport : `tls` ; en-têtes : `headers` ; exposition : `exposed`, `installer`, `agent:uploads-php` ; composants : `vulns` ; intégrité : `agent:integrity`, `agent:root`, `agent:critical-file`, `agent:must-contain`. **Hors note** : `content`, `heartbeat`, `custom`, `logs`, `agent:errors`, `typology`, `vulns-sync` | Disponibilité et exploitation ne sont pas de la sécurité : une panne de cinq minutes ne doit pas valoir un D. Les 17 noms de `Control::ALL` sont tous classés ; un test échoue si un contrôle est ajouté sans l'être |
| **Barème** : une catégorie part de 100 ; critique −40, avertissement −15, information −3 ; un incident ouvert compte une fois (clé d'incident, donc un composant à 40 failles vaut un constat) ; plancher 0. **Poids** : transport 25, exposition 25, composants 25, intégrité 15, en-têtes 10 | Valeurs proposées, figées en phase 1 dans `decisions.md` |
| **Un constat ouvert compte toujours**, même si son contrôle est en erreur ou non évalué : une catégorie entre dans la moyenne si elle est évaluée **ou** porte au moins un constat ouvert ; la couverture ne compte que les catégories évaluées | Une panne de contrôle (`RunResult::Error` laisse l'incident ouvert, `tick.rs`) ne doit jamais relever la note ni lever un plafond |
| **Plafonds**, appliqués à tous les constats ouverts des catégories notées : un critique → points ≤ 64 (D) ; un constat `agent:integrity` (dérive d'empreinte, émis en avertissement) → ≤ 79 (C) ; un avertissement ouvert → ≤ 89 (le A exige zéro avertissement) ; couverture < 100 → lettre ≤ B ; couverture < 50 → aucune lettre | Règles de gravité et non de clé : plus simples à expliquer à un client. Un fichier critique modifié ne doit pas laisser un A. Pour `vulns`, la gravité est celle déjà calculée par `vulns/severity.rs` (KEV compris) |
| **Lettres** : A ≥ 90, B ≥ 80, C ≥ 65, D ≥ 50, E ≥ 35, F en dessous. Note globale = Σ(poids × note) ÷ Σ(poids), division entière vers le bas. Sans aucune catégorie évaluée ni constat : `points`, lettre et couverture à vide, aucune ligne d'historique | Entiers seulement (`decisions.md` évite les flottants) ; pas de division par zéro |
| **« Évalué »** : une catégorie l'est si elle a au moins un contrôle surveillé (`Control::watched`) et que tous le sont. Contrôle externe (`tls`, `headers`, `exposed`, `installer`) : dernière exécution de `check_runs` non en erreur, de moins de max(24 h, 2 × son intervalle configuré). Contrôle `agent:*` : `Agent::last_valid_at` de moins de 24 h (la table `check_runs` n'a pas de ligne pour un site sain). `vulns` : inventaire reçu et non périmé (7 j, 35 j pour `ci`) et aucun constat `vulns-sync` ouvert | Les sources de chaque verdict existent déjà ; `check_runs` seule est fausse pour l'agent et pour `vulns` |
| **Un site sans agent n'a pas d'intégrité** : couverture 85 au mieux, donc lettre ≤ B en permanence | Assumé : on n'observe pas l'intégrité sans agent, un A serait une promesse |
| **Dérogation** : un groupe dérogé reste un incident `vulns` en information (`decisions.md`), il compte donc comme une information ; la sortie affiche « dont N dérogations valides » (lecture de `vuln_waivers`). Elle peut relever la note : bornée à 90 jours, jamais pour KEV, auditée | Aucune source ne conserve la gravité d'origine dans l'incident ; l'afficher suffit à rester honnête |
| **`ack` et `snooze` n'influent pas** ; les constats de `_veilleur` (`vulns-sync`) ne comptent pas dans la note d'un site | Ce sont des états de notification ou des constats hors site |
| **Historique** : tables `score_current` (une ligne par site, écrasée à chaque `tick`, c'est ce que lisent `status`, `site list` et l'API) et `score_history` (`kind` = `day` ou `letter`). Un point `day` par jour **UTC**, mis à jour au **pire** état du jour (points les plus bas, puis lettre la plus basse). Un point `letter` au changement de lettre par rapport au dernier point écrit (une lettre absente est une valeur), au plus un par heure. Tendance : écart de points avec le point `day` de J − 30 **de même version de formule**, sinon vide. Rétention 400 jours | `serve` n'écrit pas : `tick` fige la note. Sans ligne courante, l'état affiché resterait le pire du jour jusqu'au lendemain |
| **Version de formule** : entier, incrémenté à chaque changement de barème, de table ou de contrôle noté ; stockée avec chaque point | Un nouveau contrôle change la note de tous les sites |
| **`score` s'écrit en phase 2 après les failles (F7) et avant l'envoi des e-mails**, dans le budget d'échéance du passage ; budget épuisé : la ligne courante est gardée et son instant dit qu'elle est ancienne | La note de la minute ne doit pas ignorer l'inventaire du passage |
| **Nom** : `score` pour le module ; le futur rapport client s'appellera `client_report` | `report.rs` est l'ingestion des agents |
| **Hors de ce plan, en issues de suite** : rapport client `vigie site report` (fichier HTML local, aucun envoi, catégorie « composants » omise tant qu'une faille ouverte n'est pas de niveau `Free`, aucune donnée libre ni `detail`), écran de la console, nouveaux contrôles | Dépend de la levée de la réserve Wordfence ; six livrables en une issue étaient trop |
| **La sortie console n'est pas destinée à un client** : elle inclut `composants` sans filtre de redistribution ; `api-console.md` le dit | La note interne peut compter toutes les sources, la redistribution ne vaut que pour ce qui sort |
| **Écarté** : noter à la lecture dans `serve` ; catégorie sans mesure à 100 ; compter `ack` ; plafonds indexés par clé ; flottants | Voir les lignes ci-dessus |
