---
objective: "Chaque site a une note de surveillance (lettre, entier 0 à 100, couverture, version de formule), calculée par une fonction pure, historisée par `tick`, visible dans `status`, `site list` et l'API de la console."
status: todo
issue_number: 66
---

# Plan: Note de surveillance par site (issue #66)

## Overview

| Field      | Value |
| ---------- | ----- |
| **Goal**   | Donner à l'exploitant une note synthétique, explicable et stable, sur laquelle communiquer avec ses clients |
| **Source** | Issue #66 (corps mis à jour après relecture indépendante du 2026-12-01) ; `src/finding.rs`, `src/capability.rs`, `src/store.rs`, `src/tick.rs`, `docs/api-console.md` |

## Relecture critique (rechallenge)

| Piste écartée | Raison |
| --- | --- |
| Noter par gravité seule (« un critique plafonne à D ») | Un site injoignable ou un mot-clé modifié (`content`, `heartbeat`, `custom`) est critique sans être un problème de sécurité. Le plafond est indexé par (contrôle, clé), et ces contrôles sont hors note. |
| Une catégorie sans mesure vaut 100 | Fausse assurance. Elle est « non évaluée » et la couverture le dit. |
| Calculer la note à la lecture, dans `serve` | `serve` n'écrit rien de plus que ce que le README admet ; la note du jour doit être figée au passage de `tick`, qui est le seul écrivain. |
| Flottants | `decisions.md` les évite ; le calcul est en entiers, division entière arrondie vers le bas. |
| Rapport client et écran de console dans cette issue | Six livrables en un ; le rapport dépend de la levée de la réserve Wordfence. Issues de suite. |
| Compter `ack` et `snooze` | Ce sont des états de notification : les compter permettrait de monter la note en faisant taire un incident. |

## Décisions

Reprises de l'issue #66 (points 1 à 10). Les valeurs ci-dessous sont **proposées** ; la phase 1 les fige et les consigne dans `docs/decisions.md` avant tout code.

| Sujet | Valeur proposée |
| --- | --- |
| Catégories et poids (somme 100) | transport 25, exposition 25, composants 25, intégrité 15, en-têtes 10 |
| Barème par constat ouvert | critique −40, avertissement −15, information −3 ; un constat compte une fois par clé d'incident ; plancher 0 par catégorie |
| Note globale | Σ(poids × note de catégorie) ÷ Σ(poids) sur les catégories **évaluées**, division entière |
| Couverture | Σ des poids des catégories évaluées, en pourcentage ; **aucune lettre sous 50** |
| Lettres | A ≥ 90, B ≥ 80, C ≥ 65, D ≥ 50, E ≥ 35, F en dessous |
| Plafonds | un constat critique de transport, exposition, intégrité ou composants (gravité déjà calculée, KEV compris) → note ≤ 64 (D) ; couverture < 100 → lettre ≤ B |
| « Évalué » | contrôle surveillé (`capability`) **et** dernière exécution réussie < 24 h ; `vulns` : inventaire non périmé (7 j, 35 j pour `ci`) |
| Dérogation | compte avec sa gravité d'origine ; sortie « dont N dérogés » |
| Historique | un point par jour (pire état du jour) + un point par changement de lettre, au plus un par heure ; tendance = écart à 30 jours |

Limite assumée : retirer une catégorie très mauvaise de la mesure peut relever la moyenne. Le plafond « couverture < 100 → B » borne l'effet, et un test le couvre ; la monotonie est donc garantie **à couverture constante**. La formulation de l'issue (« y compris couverture ») est à corriger en ce sens.

## Phases

| #   | Phase | File |
| --- | ----- | ---- |
| 1   | Formule, table de rattachement, module `score` pur, décisions, tests | [`phase-1.md`](./phase-1.md) |
| 2   | Historique : migration 0024, écriture par `tick`, purge | [`phase-2.md`](./phase-2.md) |
| 3   | Affichage : `status`, `site list`, API, documentation | [`phase-3.md`](./phase-3.md) |

## Issues de suite (à ouvrir après la phase 3)

- Rapport client `vigie site report` (module `client_report`, fichier HTML local, aucun envoi, garde-fous de redistribution).
- Écran de la console.
- Nouveaux contrôles qui enrichiront les catégories (en-têtes étendus, DNS, durcissement WordPress, TLS avancé, réputation) ; chacun incrémente la version de formule.
