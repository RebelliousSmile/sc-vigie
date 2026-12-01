# Note de surveillance

Issue #66. Valeurs figées dans [`decisions.md`](./decisions.md#note-de-surveillance-par-site-issue-66).
La note est calculée par `tick` (`src/site_score/`), une ligne courante par
site et un historique en base ; `status`, `site list` et l'API la lisent sans
jamais la recalculer.

> Note de surveillance : mesure ce que Vigie observe, ne garantit pas que le
> site est sûr.

## Lire une note

- **Points** (0 à 100) : ce que Vigie a observé de mauvais. Ils ne se lisent
  jamais sans la couverture et la cause du plafond.
- **Couverture** : somme des poids des catégories évaluées. Sous 50, ni
  points ni lettre. Sous 100, la lettre est B au plus.
- **Lettre** : A ≥ 90, B ≥ 80, C ≥ 65, D ≥ 50, E ≥ 35, F en dessous, après
  plafonds. Un site à 97 points et lettre B n'est pas une erreur : la
  couverture n'est pas complète.
- **Version** : la formule en vigueur. Une tendance ne compare que deux points
  de même version.
- **Jour** : toujours UTC.

## Catégories

| Catégorie | Poids | Contrôles |
| --- | --- | --- |
| transport | 25 | `tls` |
| exposition | 25 | `exposed`, `installer`, `agent:uploads-php` |
| composants | 25 | `vulns` |
| intégrité | 15 | `agent:integrity`, `agent:root`, `agent:critical-file`, `agent:must-contain` |
| en-têtes | 10 | `headers` |

Hors note : `content`, `heartbeat`, `custom`, `logs`, `agent:errors`,
`typology`, `vulns-sync`. Ils restent des incidents ; la note ne les compte
pas. Un nouveau contrôle doit être classé (`site_score::category_of`, `match`
sans joker) et incrémente la version de formule.

## Calcul

1. Chaque catégorie part de 100 et perd 40 par critique, 15 par avertissement
   et 3 par information ouverts, sans descendre sous 0. Un incident ouvert
   compte une fois ; `ack` et `snooze` n'y changent rien.
2. Points = Σ(poids × note de catégorie) ÷ 100, division entière, sur les
   cinq catégories, évaluées ou non.
3. Plafonds : un critique ouvert → 64 ; une dérive d'empreinte → 79 ; un
   avertissement ouvert → 89.
4. Couverture < 50 : ni points ni lettre. Couverture < 100 : la lettre ne
   dépasse pas B.

Causes de plafond affichées (la plus basse liante ; l'avertissement passe
avant la couverture) : « plafond : critique ouvert », « plafond : dérive
d'empreinte », « plafond : avertissement ouvert », « plafond : couverture N ».

Un constat ouvert compte toujours, même si son contrôle est en erreur : une
panne ne lève aucun plafond. Un constat de plus, ou une perte d'évaluation, ne
relèvent jamais points ni lettre. Deux cas relèvent légitimement la note : la
clôture d'un incident (y compris par le retrait d'un contrôle de la
configuration) et la baisse de gravité d'un incident existant (dérogation).

### Valeurs de référence

| Cas | Résultat |
| --- | --- |
| exposition : 1 critique, 4 avertissements, 33 informations | 64, D |
| un avertissement de transport | 89, B |
| dérive d'intégrité seule | 79, C |
| site sain | 100, A |
| site sain sans agent (couverture 85) | 100 points, B |
| couverture 40 | ni points ni lettre |
| racine introuvable (`agent:root` critique) sur un site sain | 64, D |
| transport à 9 informations, 1 information en composants, intégrité et en-têtes ; transport non évalué | 91 points, A puis B |

## Évalué ou non

Une catégorie est évaluée si elle a au moins un contrôle surveillé
(`Control::watched`) et que tous sont à jour :

- contrôles externes : dernier **succès** (`check_runs.last_ok`) de moins de
  max(24 h, 2 × intervalle du contrôle) ; une erreur transitoire ne fait pas
  perdre l'évaluation ;
- agent : dernier rapport accepté de moins de max(24 h, `agent_silence`) ;
  la perte de l'agent est déjà un incident `heartbeat` ;
- intégrité : exige en plus `agent:integrity` surveillé, donc une référence
  d'empreintes ;
- composants : inventaire reçu, non vide et non périmé (`seen_at`, 7 jours
  pour l'agent, 35 pour la CI), rapprochement du dernier inventaire effectué
  et sans erreur, toutes les sources de failles attendues déclarées, prêtes
  (`ready`) et chargées (`active_generation` > 0), aucun constat
  `vulns-sync` ouvert pour elles, `kev` ou `epss`.

### Sources attendues

`sources_for` : wordpress → `wordfence`, prestashop → `friends-of-presta`,
`composer` → `osv-packagist`, `npm` → `osv-npm`, `cargo` → `osv-crates-io`
(écosystèmes présents dans le dernier inventaire, union des inventaires
`agent` et `ci`). `kev` et `epss` ne sont pas exigés chargés. La source du
CMS est attendue pour tout site WordPress ou PrestaShop, même sans composant
de ce CMS. Un inventaire vide n'attend aucune source : composants non
évalués.

Tant que `wordfence` est refusée (relecture des conditions non consignée),
**tous** les sites WordPress ont une couverture de 75 au plus et une lettre B
au plus. Communiquer ou non cette note à un client WordPress avant la levée de
la réserve est une décision de l'exploitant.

### Raisons, par ordre de précédence

La catégorie retient la raison de plus petit rang parmi ses contrôles, et à
égalité celle du premier contrôle dans l'ordre de `Control::ALL`.

| Code | Condition |
| --- | --- |
| `sans-agent` | contrôles agent non surveillés : clé absente ou runtime non `php` |
| `sans-reference` | pas de référence d'empreintes (intégrité) |
| `sans-inventaire` | aucune source d'inventaire déclarée ou aucun inventaire reçu ; `sans-inventaire:<source>` quand deux sont déclarées et qu'une manque |
| `inventaire-vide` | tous les inventaires reçus sont vides |
| `perime` | inventaire, dernier succès ou dernier rapport trop vieux |
| `rapprochement` | état de `vuln_match_state` non conforme (inventaire, run, époque, erreurs) |
| `source-non-declaree:<id>` | source attendue absente de `registry::declared` |
| `source-refusee:<id>` | `ready` en erreur (par exemple `wordfence` sans relecture) |
| `source-non-chargee:<id>` | `vuln_sources.active_generation` absent ou 0 |
| `vulns-sync:<id>` | constat `vulns-sync` ouvert |
| `jamais-execute` | aucun succès d'un contrôle externe, ou aucun rapport accepté de l'agent |

Les codes sont ASCII en base et dans l'API ; le libellé accentué est rendu par
`Display` (par exemple « composants non évalués : source wordfence refusée »).

## Historique

- `score_current` : une ligne par site, écrasée quand un champ stocké a
  changé (hors instant `at`) ou quand elle a plus de 10 minutes.
- `score_history` : un point `day` par jour UTC au **pire** état du jour
  (lettre la plus basse, puis points, puis couverture ; « vide » est plus bas
  que F et n'écrit jamais de point `day`), et un point `letter` quand la
  lettre (vide comprise) diffère de celle du dernier point `letter`, au plus
  un par heure.
- Rétention de 400 jours ; la purge garde le dernier point `letter` de chaque
  site. `site remove` supprime l'historique si des clés ont été retirées :
  un site sans clé garde ses notes (la commande reste refusée).
- Tendance : points courants moins ceux du point `day` de J − 30, de même
  version de formule ; vide sinon. Elle compare un état courant à un pire état
  de jour : le biais est connu.

## Cas à connaître

- Site injoignable (incident `content` de clé `unreachable`) : les autres
  contrôles externes ne tournent plus, leurs derniers succès restent frais un
  jour, la note reste inchangée un jour entier ; `status` affiche
  « injoignable » ; puis la couverture tombe.
- Agent muet plus de max(24 h, `agent_silence`) : l'exposition perd aussi
  `agent:uploads-php`.
- Racine introuvable : critique, donc D, même sur un site sain (souvent une
  erreur de configuration).
- Sans agent : pas d'intégrité, couverture 85 au mieux, lettre B au plus.
  Sans source d'inventaire : pas de composants, 25 de moins.
- Retrait d'un contrôle ou d'une clé d'agent : `close_unwatched` clôt ses
  incidents avant le calcul ; points et lettre peuvent monter. La couverture
  ne le dit que si la catégorie devient non évaluée.
- Chaque incident `vulns` gardé en information coûte 3 points de la catégorie
  composants : dix composants dérogés valent 92 points au lieu de 100.
- Premier `tick` après la migration : `last_ok` est rempli depuis
  `last_run`, aucun point parasite.
- `tick` lit le jeton Wordfence (via `ready`) avec le même utilisateur que la
  synchronisation, sinon la source est vue refusée à tort.

## Exemples de sortie

`vigie status` (site fictif, une ligne par site, la phrase de cadrage une
fois) :

```console
$ ~/vigie/bin/vigie status
…
  site-a  https://site-a.example.org/  contrôlé il y a 2 min
    note : B 100/100, couverture 75 %, formule v1, calculée il y a 1 min, tendance +3 sur 30 j
    plafond : couverture 75
    composants non évalués : source wordfence refusée
Note de surveillance : mesure ce que Vigie observe, ne garantit pas que le site est sûr.
```

Sous couverture 50, ni points ni lettre, mais les critiques ouverts se voient :

```console
    note : aucune note (sous couverture 50 : ni points ni lettre), couverture 40 %, formule v1, calculée il y a 1 min
    critiques ouverts : 1
    plafond : couverture 40
```

`vigie site list` (dernière colonne : `lettre points/couverture`) :

```console
$ ~/vigie/bin/vigie site list
site-a	https://site-a.example.org/	sans agent	inventaire : —	-	B 100/75
site-b	https://site-b.example.org/	sans agent	inventaire : —	-	- -/40
site-c	https://site-c.example.org/	sans agent	inventaire : —	-	n/d
```

`n/d` : aucune ligne de note (premier `tick` pas encore passé) ou base
antérieure à la migration 24.

## Retour arrière

Une base migrée en 0024 est refusée par l'ancien binaire (« binaire trop
ancien ») : restaurer la sauvegarde de la base d'avant la migration.
