-- Note de surveillance par site (#66, `docs/score.md`).
--
-- `check_runs.last_ok` : instant du dernier passage concluant d'un contrôle
-- (`ok` ou `finding`), conservé quand le passage suivant est une erreur ;
-- une erreur transitoire ne fait donc pas perdre l'évaluation d'une
-- catégorie. Rempli depuis `last_run` pour les lignes existantes.
ALTER TABLE check_runs ADD COLUMN last_ok INTEGER;
UPDATE check_runs SET last_ok = last_run WHERE result IN ('ok', 'finding');

-- Dernière note de chaque site, écrasée par `tick` ; c'est ce que lisent
-- `status`, `site list` et l'API. `at` : instant du calcul. Une note de
-- catégorie vaut 0 à 100 ; `points` et `letter` sont NULL sous couverture
-- 50. `caps` : masque des plafonds actifs (1 critique, 2 dérive
-- d'empreinte, 4 avertissement, 8 couverture). `*_reason` : code court
-- ASCII de non-évaluation, NULL si la catégorie est évaluée. Aucune donnée
-- libre : ni détail de constat, ni nom de composant.
CREATE TABLE score_current (
    site TEXT PRIMARY KEY,
    at INTEGER NOT NULL,
    points INTEGER CHECK (points IS NULL OR points BETWEEN 0 AND 100),
    letter TEXT CHECK (letter IS NULL OR letter IN ('A', 'B', 'C', 'D', 'E', 'F')),
    coverage INTEGER NOT NULL CHECK (coverage BETWEEN 0 AND 100),
    version INTEGER NOT NULL,
    transport_note INTEGER NOT NULL, transport_evaluated INTEGER NOT NULL, transport_reason TEXT,
    headers_note INTEGER NOT NULL, headers_evaluated INTEGER NOT NULL, headers_reason TEXT,
    exposure_note INTEGER NOT NULL, exposure_evaluated INTEGER NOT NULL, exposure_reason TEXT,
    components_note INTEGER NOT NULL, components_evaluated INTEGER NOT NULL, components_reason TEXT,
    integrity_note INTEGER NOT NULL, integrity_evaluated INTEGER NOT NULL, integrity_reason TEXT,
    caps INTEGER NOT NULL,
    n_critical INTEGER NOT NULL,
    n_warning INTEGER NOT NULL,
    n_info INTEGER NOT NULL,
    waived_groups INTEGER NOT NULL
);

-- Historique : `day` est le pire état du jour UTC (un point par jour),
-- `letter` un changement de lettre (au plus un par heure, vide compris :
-- points et lettre NULL). Notes de catégorie en entiers, aucune donnée
-- libre. Conservation de 400 jours, dernier point `letter` de chaque site
-- gardé.
CREATE TABLE score_history (
    site TEXT NOT NULL,
    at INTEGER NOT NULL,
    day TEXT NOT NULL CHECK (length(day) = 10),
    kind TEXT NOT NULL CHECK (kind IN ('day', 'letter')),
    points INTEGER CHECK (points IS NULL OR points BETWEEN 0 AND 100),
    letter TEXT CHECK (letter IS NULL OR letter IN ('A', 'B', 'C', 'D', 'E', 'F')),
    coverage INTEGER NOT NULL CHECK (coverage BETWEEN 0 AND 100),
    version INTEGER NOT NULL,
    caps INTEGER NOT NULL,
    transport_note INTEGER NOT NULL,
    headers_note INTEGER NOT NULL,
    exposure_note INTEGER NOT NULL,
    components_note INTEGER NOT NULL,
    integrity_note INTEGER NOT NULL,
    PRIMARY KEY (site, at, kind)
);
CREATE UNIQUE INDEX score_history_day ON score_history (site, day) WHERE kind = 'day';
CREATE INDEX score_history_at ON score_history (at);
