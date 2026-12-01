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
| **Source** | Issue #66 ; `src/finding.rs`, `src/capability.rs` (registre des 17 contrôles), `src/store.rs`, `src/tick.rs`, `docs/api-console.md` |

## Phases

| #   | Phase | File |
| --- | ----- | ---- |
| 1   | Formule, table de rattachement, module `score` pur, décisions | [`phase-1.md`](./phase-1.md) |
| 2   | Entrées lues en base, historique (migration 0024), écriture par `tick`, purge | [`phase-2.md`](./phase-2.md) |
| 3   | Affichage : `status`, `site list`, API, documentation | [`phase-3.md`](./phase-3.md) |

## Decisions

| Decision | Why |
| -------- | --- |
| **Rattachement par contrôle** : `category_of(Control) -> Option<Category>`, `match` exhaustif sur l'enum (une variante ajoutée ne compile plus sans être classée) ; les noms lus en base passent par `Control::from_name`, et un incident au nom inconnu n'est pas compté (il est refermé par `close_unwatched`). Transport : `tls`. En-têtes : `headers`. Exposition : `exposed`, `installer`, `agent:uploads-php`. Composants : `vulns`. Intégrité : `agent:integrity`, `agent:root`, `agent:critical-file`, `agent:must-contain`. **Hors note** : `content`, `heartbeat`, `custom`, `logs`, `agent:errors`, `typology`, `vulns-sync` | Disponibilité et exploitation ne sont pas de la sécurité : une panne de cinq minutes ne doit pas valoir un D. Les 17 contrôles de `Control::ALL` sont classés |
| **Barème** : une catégorie part de 100 ; critique −40, avertissement −15, information −3 ; un incident ouvert compte une fois (un composant à 40 failles vaut un constat) ; plancher 0. **Poids** : transport 25, exposition 25, composants 25, intégrité 15, en-têtes 10. **Couverture** = somme des poids des catégories évaluées (entier de 0 à 100) | Valeurs proposées, figées en phase 1 dans `decisions.md` |
| **Moyenne** : `moy` = Σ(poids × note) ÷ Σ(poids) sur les catégories **évaluées**, division entière vers le bas. Une catégorie **non évaluée mais porteuse d'un constat ouvert** entre avec la note `min(sa note, moy)` et son poids. Sous couverture 50 : **ni points ni lettre**, seulement les catégories et leurs constats | Un constat ne doit jamais relever la note : sans le `min`, une catégorie non évaluée à 97 entrerait au-dessus d'une moyenne de 20. Une panne de contrôle (`RunResult::Error` laisse l'incident ouvert) ne relève rien et ne lève aucun plafond. Sous 50 %, des points se liraient comme un bon score |
| **Plafonds**, sur tous les constats ouverts des catégories notées : un critique → points ≤ 64 (D) ; un constat `agent:integrity` (dérive d'empreinte, émis en avertissement) → ≤ 79 (C) ; un avertissement ouvert → ≤ 89 (le A exige zéro avertissement) ; couverture < 100 → lettre ≤ B (les points restent affichés, avec la cause du plafond) | Gravité et non clé : plus simple à expliquer. Pour `vulns`, la gravité est celle déjà calculée par `vulns/severity.rs` (KEV compris). `agent:uploads-php` est émis en critique |
| **Lettres** : A ≥ 90, B ≥ 80, C ≥ 65, D ≥ 50, E ≥ 35, F en dessous. Arithmétique entière uniquement | `decisions.md` évite les flottants |
| **Valeurs de référence** (une seule catégorie touchée, les autres à 100) : exposition avec 1 critique + 4 avertissements + 33 informations → catégorie 0, moy 75, plafond critique → **64, D** ; un avertissement de transport → catégorie 85, moy 96, plafond → **89, B** ; une dérive d'intégrité seule → catégorie 85, moy 97, plafond → **79, C** ; site sain à cinq catégories → **100, A** ; site sain sans agent (couverture 85) → **100 points, lettre B** ; couverture 40 → **ni points ni lettre** | Fixe les valeurs attendues des tests golden |
| **« Évalué »** : une catégorie l'est si elle a au moins un contrôle surveillé (`Control::watched`) et que tous sont à jour. Contrôle externe (`tls`, `headers`, `exposed`, `installer`) : dernière exécution de `check_runs` sans erreur, de moins de max(24 h, 2 × son intervalle configuré). Contrôle `agent:*` : `Agent::last_valid_at` de moins de 24 h (`check_runs` n'a pas de ligne pour un site sain). **Intégrité** : exige en plus `agent:integrity` surveillé, donc une référence d'empreintes. **Composants** : inventaire reçu, non périmé (7 j, 35 j pour `ci`), rapprochement du dernier inventaire effectué (état `match_epoch`), aucun constat `vulns-sync` ouvert | Chaque source existe déjà ; `check_runs` seule est fausse pour l'agent et pour `vulns` ; sans référence, l'intégrité ne compare rien |
| **Sites sans agent ni inventaire** : sans agent, pas d'intégrité (couverture 85 au mieux) ; sans source d'inventaire déclarée, pas de composants (couverture 75 de moins). La plupart des sites seront donc plafonnés à B tant que l'inventaire n'est pas déclaré : assumé, un A serait une promesse non mesurée | Documenté dans `docs/score.md` |
| **Constat `inventaire-perime-*` et échec de rapprochement** : ils comptent comme constats de composants (avertissement, plafond 89) **et** rendent la catégorie non évaluée ; le double effet est voulu | Un inventaire qui cesse d'arriver doit se voir deux fois |
| **Dérogation** : un groupe dérogé reste un incident `vulns` en information (`decisions.md`) et compte comme tel ; la sortie affiche « dont N groupes dérogés » (groupes avec `Waiver::applies` = `Ok`, pas les lignes de `vuln_waivers` expirées ou caduques). Elle peut relever la note : bornée à 90 jours, jamais pour KEV, auditée. **La monotonie porte sur l'ajout d'un constat** : la baisse de gravité d'un incident existant (avertissement vers information par dérogation) relève légitimement la note | L'incident ne conserve pas la gravité d'origine ; l'afficher suffit à rester honnête |
| **`ack` et `snooze` n'influent pas** ; les constats de `_veilleur` ne comptent pas dans la note d'un site | États de notification ou constats hors site |
| **Historique** : `score_current` (une ligne par site, écrasée à chaque `tick`, **fait foi** pour `status`, `site list` et l'API) et `score_history` (`kind` = `day` ou `letter`). Point `day` par jour **UTC**, au **pire** état du jour (points les plus bas, puis lettre la plus basse) ; jamais écrit si les points sont vides ; si la version de formule change dans la journée, le point de la nouvelle version remplace l'ancien. Point `letter` quand la lettre (vide comprise) diffère du dernier point écrit, au plus un par heure : un changement retenu est écrit au `tick` suivant l'heure écoulée. Tendance : écart de points avec le point `day` de J − 30 **de même version de formule**, sinon vide. Rétention 400 jours | `serve` n'écrit pas : `tick` fige la note |
| **Insertion dans `tick`** : après `close_unwatched` et `vulns_freshness`, avant `notify`, sans budget propre (quelques lectures SQL) | Avant, des incidents de contrôles retirés sont encore ouverts et `vulns-sync` n'est pas à jour : une erreur transitoire resterait dans l'historique 400 jours |
| **Version de formule** : entier, incrémenté à chaque changement de barème, de table ou de contrôle noté ; stockée avec chaque point | Un nouveau contrôle change la note de tous les sites |
| **Modules** : `src/score/mod.rs` pur (aucune dépendance à `Store`), `src/score/inputs.rs` pour l'assemblage depuis la base ; le futur rapport client s'appellera `client_report` | `report.rs` est l'ingestion des agents ; le calcul reste testable sans base |
| **Hors de ce plan, en issues de suite** : rapport client `vigie site report` (fichier HTML local, aucun envoi, catégorie « composants » omise tant qu'une faille ouverte n'est pas de niveau `Free`, aucune donnée libre ni `detail`), écran de la console, nouveaux contrôles | Dépend de la levée de la réserve Wordfence |
| **La sortie console n'est pas destinée à un client** : elle inclut `composants` sans filtre de redistribution ; `api-console.md` le dit | La redistribution ne vaut que pour ce qui sort |
| **Écarté** : noter à la lecture dans `serve` ; catégorie sans mesure à 100 ; compter `ack` ; plafonds indexés par clé ; flottants | Voir les lignes ci-dessus |
