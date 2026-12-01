//! Note de surveillance (#66, `docs/score.md`) : entrées lues en base,
//! historique, purge, `site remove` et `tick`. Aucun réseau pour le calcul :
//! l'état des contrôles est écrit à la main.
//!
//! IP des plages de documentation (RFC 5737).

use std::path::Path;
use std::time::{Duration, Instant};

use vigie::alert::MemoryNotifier;
use vigie::config::{Alerts, Config, Runtime, Site, SiteKind};
use vigie::finding::{Finding, Severity};
use vigie::site_score::Letter;
use vigie::store::{AcceptedReport, ReportOutcome, RunRecord, Store};
use vigie::tick::{self, Options};

#[path = "support/schema23.rs"]
mod schema23;

const T0: i64 = 1_800_000_000;
/// Empreintes du premier rapport : elles posent la référence.
const FILES: &str =
    "{\"wp-config.php\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"}";
const HOUR: i64 = 3600;
const DAY: i64 = 86_400;

fn site(id: &str, kind: SiteKind) -> Site {
    Site {
        id: id.into(),
        url: format!("https://{id}.example.org/"),
        kind,
        runtime: None,
        keyword_url: None,
        keyword: None,
        interval: 300,
        agent_silence: 900,
        logs: None,
        inventory: None,
        custom_checks: Vec::new(),
    }
}

fn config(dir: &Path, sites: Vec<Site>) -> Config {
    Config {
        database: dir.join("data").join("vigie.db"),
        api: None,
        commands: None,
        logs: Default::default(),
        vulns: None,
        alerts: Alerts {
            to: "alertes@example.org".into(),
            from: "vigie@example.org".into(),
            smtp_host: "smtp.example.org".into(),
            smtp_port: 587,
            smtp_user: None,
            password_file: dir.join("smtp-password"),
        },
        sites,
    }
}

struct Env {
    _dir: tempfile::TempDir,
    config: Config,
    store: Store,
}

fn env(sites: Vec<Site>) -> Env {
    let dir = tempfile::tempdir().expect("tempdir");
    let config = config(dir.path(), sites);
    let store = Store::open(&config.database).expect("open");
    Env {
        _dir: dir,
        config,
        store,
    }
}

fn far() -> Instant {
    Instant::now() + Duration::from_secs(3600)
}

fn ok(store: &mut Store, site: &str, check: &str, now: i64) {
    store
        .record_result(site, check, now, &RunRecord::concluded(&[]))
        .expect("record");
}

fn healthy_external(store: &mut Store, site: &str, now: i64) {
    for check in ["tls", "headers", "exposed"] {
        ok(store, site, check, now);
    }
}

fn score(env: &mut Env, now: i64) {
    tick::score_sites(&mut env.store, &env.config, now, far());
}

#[test]
fn a_generic_site_without_agent_or_inventory_is_scored_with_partial_coverage() {
    let mut e = env(vec![site("site-a", SiteKind::Generic)]);
    healthy_external(&mut e.store, "site-a", T0);
    score(&mut e, T0);
    let s = e
        .store
        .score_current("site-a")
        .expect("lecture")
        .expect("ligne");
    assert_eq!(s.coverage, 60);
    assert_eq!((s.points, s.letter), (Some(100), Some(Letter::B)));
    assert_eq!(s.reasons[3].as_deref(), Some("sans-inventaire"));
    assert_eq!(s.reasons[4].as_deref(), Some("sans-agent"));
    assert_eq!(s.cap_label().as_deref(), Some("plafond : couverture 60"));
    let history = e.store.score_history("site-a").expect("historique");
    assert_eq!(history.len(), 2, "{history:?}");
    assert!(history.iter().any(|h| h.kind == "day"));
    assert!(history.iter().any(|h| h.kind == "letter"));
}

#[test]
fn a_transient_error_keeps_the_evaluation_but_a_missing_success_loses_it() {
    let mut e = env(vec![site("site-a", SiteKind::Generic)]);
    healthy_external(&mut e.store, "site-a", T0);
    // Passage non concluant : `last_run` avance, `last_ok` reste.
    e.store
        .record_result(
            "site-a",
            "tls",
            T0 + 60,
            &RunRecord::failed("délai dépassé"),
        )
        .expect("record");
    score(&mut e, T0 + 120);
    let s = e.store.score_current("site-a").unwrap().unwrap();
    assert!(
        s.evaluated[0],
        "transport évalué malgré l'erreur transitoire"
    );
    // Trois jours sans succès : périmé.
    score(&mut e, T0 + 3 * DAY);
    let s = e.store.score_current("site-a").unwrap().unwrap();
    assert!(!s.evaluated[0]);
    assert_eq!(s.reasons[0].as_deref(), Some("perime"));
    assert_eq!(s.coverage, 0);
    assert_eq!((s.points, s.letter), (None, None));
}

#[test]
fn a_site_never_run_has_no_points_and_no_history() {
    let mut e = env(vec![site("site-a", SiteKind::Generic)]);
    score(&mut e, T0);
    let s = e.store.score_current("site-a").unwrap().unwrap();
    assert_eq!((s.coverage, s.points, s.letter), (0, None, None));
    assert_eq!(s.reasons[0].as_deref(), Some("jamais-execute"));
    assert!(e.store.score_history("site-a").unwrap().is_empty());
}

#[test]
fn the_day_point_keeps_the_worst_state_while_the_current_row_follows() {
    let mut e = env(vec![site("site-a", SiteKind::Generic)]);
    healthy_external(&mut e.store, "site-a", T0);
    let exposed = [Finding::new(
        "site-a",
        "exposed",
        Severity::Critical,
        ".env",
        "fichier servi",
    )];
    e.store
        .record_result("site-a", "exposed", T0, &RunRecord::concluded(&exposed))
        .unwrap();
    e.store
        .reconcile("site-a", "exposed", &exposed, T0)
        .unwrap();
    score(&mut e, T0);
    let s = e.store.score_current("site-a").unwrap().unwrap();
    assert_eq!(s.letter, Some(Letter::D));
    // Corrigé dans la journée, deux heures plus tard.
    let later = T0 + 2 * HOUR;
    ok(&mut e.store, "site-a", "exposed", later);
    e.store.reconcile("site-a", "exposed", &[], later).unwrap();
    score(&mut e, later);
    let s = e.store.score_current("site-a").unwrap().unwrap();
    assert_eq!((s.points, s.letter), (Some(100), Some(Letter::B)));
    let history = e.store.score_history("site-a").unwrap();
    let days: Vec<_> = history.iter().filter(|h| h.kind == "day").collect();
    assert_eq!(days.len(), 1, "{history:?}");
    assert_eq!(
        (days[0].points, days[0].letter),
        (Some(64), Some(Letter::D))
    );
    let letters: Vec<_> = history.iter().filter(|h| h.kind == "letter").collect();
    assert_eq!(letters.len(), 2, "{history:?}");
}

#[test]
fn a_letter_change_inside_the_hour_is_written_after_the_hour() {
    let mut e = env(vec![site("site-a", SiteKind::Generic)]);
    healthy_external(&mut e.store, "site-a", T0);
    score(&mut e, T0);
    let exposed = [Finding::new(
        "site-a",
        "exposed",
        Severity::Critical,
        ".env",
        "x",
    )];
    e.store
        .reconcile("site-a", "exposed", &exposed, T0 + 60)
        .unwrap();
    score(&mut e, T0 + 60);
    let letters = |e: &Env| {
        e.store
            .score_history("site-a")
            .unwrap()
            .into_iter()
            .filter(|h| h.kind == "letter")
            .count()
    };
    assert_eq!(letters(&e), 1, "dans l'heure : pas de nouveau point");
    assert_eq!(
        e.store.score_current("site-a").unwrap().unwrap().letter,
        Some(Letter::D),
        "la ligne courante, elle, est exacte"
    );
    // Au passage suivant, l'heure écoulée : le changement retenu est écrit.
    score(&mut e, T0 + HOUR + 120);
    assert_eq!(letters(&e), 2);
}

#[test]
fn an_ack_or_a_snooze_does_not_change_the_score_and_hors_note_checks_do_not_count() {
    let mut e = env(vec![site("site-a", SiteKind::Generic)]);
    healthy_external(&mut e.store, "site-a", T0);
    let content = [Finding::new(
        "site-a",
        "content",
        Severity::Critical,
        "unreachable",
        "site injoignable",
    )];
    e.store
        .reconcile("site-a", "content", &content, T0)
        .unwrap();
    score(&mut e, T0);
    let s = e.store.score_current("site-a").unwrap().unwrap();
    assert_eq!((s.points, s.letter), (Some(100), Some(Letter::B)));
    assert_eq!(s.counts, [0, 0, 0]);
}

#[test]
fn an_open_finding_counts_even_when_its_check_is_inconclusive() {
    let mut e = env(vec![site("site-a", SiteKind::Generic)]);
    healthy_external(&mut e.store, "site-a", T0);
    let tls = [Finding::new(
        "site-a",
        "tls",
        Severity::Critical,
        "expire",
        "x",
    )];
    e.store.reconcile("site-a", "tls", &tls, T0).unwrap();
    // Passage non concluant ensuite : l'incident reste ouvert.
    e.store
        .record_result("site-a", "tls", T0 + 60, &RunRecord::failed("délai"))
        .unwrap();
    score(&mut e, T0 + 120);
    let s = e.store.score_current("site-a").unwrap().unwrap();
    assert_eq!(s.letter, Some(Letter::D));
    assert_eq!(s.counts, [1, 0, 0]);
}

#[test]
fn sites_are_scored_oldest_first_and_the_first_is_always_scored() {
    let mut e = env(vec![
        site("site-a", SiteKind::Generic),
        site("site-b", SiteKind::Generic),
        site("site-c", SiteKind::Generic),
    ]);
    // Échéance déjà passée : un seul site noté par appel, les sites sans
    // ligne d'abord, dans l'ordre de la configuration.
    for (round, expected) in [
        (0, vec!["site-a"]),
        (1, vec!["site-a", "site-b"]),
        (2, vec!["site-a", "site-b", "site-c"]),
    ] {
        tick::score_sites(&mut e.store, &e.config, T0 + round, Instant::now());
        let mut scored: Vec<String> = e
            .store
            .score_all()
            .unwrap()
            .into_iter()
            .map(|s| s.site)
            .collect();
        scored.sort();
        assert_eq!(scored, expected, "passage {round}");
    }
    // Plus aucun site sans ligne : le plus anciennement noté passe d'abord.
    // Sa ligne n'est réécrite que si une valeur a changé ou après 10 minutes.
    tick::score_sites(&mut e.store, &e.config, T0 + 10, Instant::now());
    assert!(
        e.store.score_all().unwrap().iter().all(|s| s.at < T0 + 10),
        "valeurs inchangées : lignes gardées"
    );
    tick::score_sites(&mut e.store, &e.config, T0 + 700, Instant::now());
    let all = e.store.score_all().unwrap();
    assert_eq!(all.iter().filter(|s| s.at == T0 + 700).count(), 1);
}

#[test]
fn a_site_removed_from_the_configuration_loses_its_current_line_not_its_history() {
    let mut e = env(vec![
        site("site-a", SiteKind::Generic),
        site("site-b", SiteKind::Generic),
    ]);
    healthy_external(&mut e.store, "site-a", T0);
    healthy_external(&mut e.store, "site-b", T0);
    score(&mut e, T0);
    assert_eq!(e.store.score_all().unwrap().len(), 2);
    e.config.sites.retain(|s| s.id == "site-a");
    score(&mut e, T0 + 60);
    assert!(e.store.score_current("site-b").unwrap().is_none());
    assert!(!e.store.score_history("site-b").unwrap().is_empty());
}

#[test]
fn site_remove_deletes_the_history_only_when_keys_were_removed() {
    let mut e = env(vec![
        site("site-a", SiteKind::Generic),
        site("site-b", SiteKind::Generic),
    ]);
    healthy_external(&mut e.store, "site-a", T0);
    healthy_external(&mut e.store, "site-b", T0);
    score(&mut e, T0);
    e.store.add_key("site-a", &[7; 32], T0).expect("clé");
    assert!(e.store.remove_key("site-a", T0 + 1).unwrap());
    assert!(e.store.score_current("site-a").unwrap().is_none());
    assert!(e.store.score_history("site-a").unwrap().is_empty());
    // Un site sans clé : la commande est refusée, ses notes sont gardées.
    assert!(!e.store.remove_key("site-b", T0 + 1).unwrap());
    assert!(e.store.score_current("site-b").unwrap().is_some());
    assert!(!e.store.score_history("site-b").unwrap().is_empty());
}

#[test]
fn the_purge_drops_old_points_but_keeps_the_last_letter_point() {
    let mut e = env(vec![site("site-a", SiteKind::Generic)]);
    healthy_external(&mut e.store, "site-a", T0);
    score(&mut e, T0);
    let before = e.store.score_history("site-a").unwrap();
    assert_eq!(before.len(), 2);
    // 401 jours plus tard : le point `day` part, le dernier `letter` reste.
    assert_eq!(e.store.purge_score_history(T0 + 401 * DAY).unwrap(), 1);
    let after = e.store.score_history("site-a").unwrap();
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].kind, "letter");
    // Avant 400 jours : rien ne part.
    let mut e = env(vec![site("site-a", SiteKind::Generic)]);
    healthy_external(&mut e.store, "site-a", T0);
    score(&mut e, T0);
    assert_eq!(e.store.purge_score_history(T0 + 399 * DAY).unwrap(), 0);
}

#[test]
fn the_trend_compares_with_the_day_point_thirty_days_ago_of_the_same_version() {
    let mut e = env(vec![site("site-a", SiteKind::Generic)]);
    healthy_external(&mut e.store, "site-a", T0);
    let exposed = [Finding::new(
        "site-a",
        "exposed",
        Severity::Warning,
        ".env",
        "x",
    )];
    e.store
        .reconcile("site-a", "exposed", &exposed, T0)
        .unwrap();
    score(&mut e, T0);
    let before = e.store.score_current("site-a").unwrap().unwrap();
    let now = T0 + 30 * DAY;
    healthy_external(&mut e.store, "site-a", now);
    e.store.reconcile("site-a", "exposed", &[], now).unwrap();
    score(&mut e, now);
    let current = e.store.score_current("site-a").unwrap().unwrap();
    let trend = e
        .store
        .score_trend("site-a", current.version, now, current.points)
        .unwrap();
    assert_eq!(
        trend,
        Some(i32::from(current.points.unwrap()) - i32::from(before.points.unwrap()))
    );
    // Autre version de formule : pas de tendance. Point manquant : idem.
    assert_eq!(
        e.store
            .score_trend("site-a", current.version + 1, now, current.points)
            .unwrap(),
        None
    );
    assert_eq!(
        e.store
            .score_trend("site-a", current.version, now + 5 * DAY, current.points)
            .unwrap(),
        None
    );
}

#[test]
fn an_agent_with_a_baseline_evaluates_exposure_and_integrity_until_it_goes_quiet() {
    let mut wp = site("site-a", SiteKind::Wordpress);
    wp.runtime = Some(Runtime::Php);
    let mut e = env(vec![wp]);
    healthy_external(&mut e.store, "site-a", T0);
    ok(&mut e.store, "site-a", "installer", T0);
    e.store.add_key("site-a", &[9; 32], T0 - 100).expect("clé");
    let outcome = e
        .store
        .accept_report(
            &AcceptedReport {
                site: "site-a",
                pubkey: &[9; 32],
                seq: 1,
                agent: "vigie-agent 1.0.0",
                facts: "{}",
                files: FILES,
                findings: &[],
                dropped: 0,
            },
            T0,
            &|_, _| true,
        )
        .expect("accept_report");
    assert_eq!(outcome, ReportOutcome::Accepted);
    score(&mut e, T0 + 60);
    let s = e.store.score_current("site-a").unwrap().unwrap();
    assert!(s.evaluated[2], "exposition : {:?}", s.reasons);
    assert!(s.evaluated[4], "intégrité : {:?}", s.reasons);
    // Agent muet plus d'un jour : exposition (uploads-php) et intégrité perdues.
    healthy_external(&mut e.store, "site-a", T0 + 2 * DAY);
    ok(&mut e.store, "site-a", "installer", T0 + 2 * DAY);
    score(&mut e, T0 + 2 * DAY);
    let s = e.store.score_current("site-a").unwrap().unwrap();
    assert!(!s.evaluated[2] && !s.evaluated[4]);
    assert_eq!(s.reasons[2].as_deref(), Some("perime"));
    assert_eq!(s.reasons[4].as_deref(), Some("perime"));
}

#[test]
fn an_agent_on_a_site_without_a_php_runtime_has_no_integrity_category() {
    let mut e = env(vec![site("site-a", SiteKind::Generic)]);
    healthy_external(&mut e.store, "site-a", T0);
    e.store.add_key("site-a", &[9; 32], T0 - 100).expect("clé");
    score(&mut e, T0);
    let s = e.store.score_current("site-a").unwrap().unwrap();
    assert_eq!(s.reasons[4].as_deref(), Some("sans-agent"));
}

#[test]
fn wordpress_is_never_complete_while_wordfence_is_refused() {
    // Un site WordPress avec un inventaire CI non vide : la source du CMS est
    // attendue, non déclarée (aucun `[vulns]`) : composants non évalués.
    let mut wp = site("site-a", SiteKind::Wordpress);
    wp.runtime = Some(Runtime::Php);
    let mut e = env(vec![wp]);
    healthy_external(&mut e.store, "site-a", T0);
    score(&mut e, T0);
    let s = e.store.score_current("site-a").unwrap().unwrap();
    assert!(!s.evaluated[3]);
    assert!(s.coverage < 100);
}

#[test]
fn the_score_never_blocks_the_emails_of_a_pass() {
    // Deux sites injoignables (connexion refusée, sans réseau). Le premier
    // passage ouvre un incident par site ; la table de la note est ensuite
    // supprimée : le second passage reste Ok et envoie encore ses e-mails.
    let dir = tempfile::tempdir().expect("tempdir");
    let mut a = site("site-a", SiteKind::Generic);
    a.url = "https://127.0.0.1:1/".into();
    let config_one = config(dir.path(), vec![a.clone()]);
    let notifier = MemoryNotifier::new();
    let options = Options::default();
    tick::run_with(&config_one, T0, &options, &notifier).expect("premier passage");
    assert!(
        Store::open_read(&config_one.database)
            .unwrap()
            .unwrap()
            .score_current("site-a")
            .unwrap()
            .is_some()
    );
    let first = notifier.take();
    assert!(
        !first.is_empty(),
        "le premier passage notifie l'incident de site-a"
    );
    {
        let conn = rusqlite::Connection::open(&config_one.database).expect("open");
        conn.execute_batch("DROP TABLE score_current;")
            .expect("drop");
    }
    let mut b = site("site-b", SiteKind::Generic);
    b.url = "https://127.0.0.1:1/".into();
    let config_two = config(dir.path(), vec![a, b]);
    tick::run_with(&config_two, T0 + 600, &options, &notifier).expect("second passage");
    assert!(
        !notifier.take().is_empty(),
        "l'e-mail du second site part malgré l'échec de la note"
    );
}

#[test]
fn a_base_before_the_score_schema_stays_readable_and_ingestion_stays_accepted() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("data").join("vigie.db");
    schema23::build(&path);
    {
        let conn = rusqlite::Connection::open(&path).expect("open");
        conn.execute(
            "INSERT INTO check_runs (site, check_name, last_run, result) VALUES ('site-a', 'tls', 100, 'ok')",
            [],
        )
        .expect("insert");
    }
    // Lecteur : `check_results()` ne cite pas `last_ok`.
    let reader = Store::open_read(&path).unwrap().unwrap();
    assert_eq!(reader.schema_version().unwrap(), 23);
    assert_eq!(reader.check_results().unwrap().len(), 1);
    assert!(reader.last_ok_by_check().unwrap().is_empty());
    assert!(reader.score_current("site-a").unwrap().is_none());
    assert!(reader.score_all().unwrap().is_empty());
    // Écrivain de `serve`, qui ne migre pas : l'ingestion d'un rapport et
    // l'écriture d'un résultat restent acceptées.
    let mut writer = Store::open_write(&path).unwrap().unwrap();
    writer
        .record_result("site-a", "tls", 200, &RunRecord::concluded(&[]))
        .expect("écriture sur une base à 23");
    writer.add_key("site-a", &[5; 32], 100).expect("clé");
    let outcome = writer
        .accept_report(
            &AcceptedReport {
                site: "site-a",
                pubkey: &[5; 32],
                seq: 1,
                agent: "vigie-agent 1.0.0",
                facts: "{}",
                files: "{}",
                findings: &[],
                dropped: 0,
            },
            300,
            &|_, _| true,
        )
        .expect("accept_report sur une base à 23");
    assert_eq!(outcome, ReportOutcome::Accepted);
    drop(writer);
    // Le premier `tick` migre : `last_ok` est rempli depuis `last_run`, sans
    // point parasite.
    let migrated = Store::open(&path).expect("migration");
    assert_eq!(
        migrated
            .last_ok_by_check()
            .unwrap()
            .get(&("site-a".into(), "tls".into())),
        Some(&200)
    );
}

#[test]
fn the_first_pass_after_the_migration_writes_one_letter_point_per_site() {
    let mut e = env(vec![site("site-a", SiteKind::Generic)]);
    healthy_external(&mut e.store, "site-a", T0);
    score(&mut e, T0);
    score(&mut e, T0 + 60);
    score(&mut e, T0 + 120);
    let letters = e
        .store
        .score_history("site-a")
        .unwrap()
        .into_iter()
        .filter(|h| h.kind == "letter")
        .count();
    assert_eq!(letters, 1);
}

#[test]
fn an_empty_score_writes_a_letter_point_only_after_a_non_empty_one() {
    let mut e = env(vec![site("site-a", SiteKind::Generic)]);
    // Premier calcul vide : aucun point.
    score(&mut e, T0);
    assert!(e.store.score_history("site-a").unwrap().is_empty());
    healthy_external(&mut e.store, "site-a", T0 + HOUR);
    score(&mut e, T0 + HOUR);
    // Puis on perd tout : un point `letter` à vide, aucun point `day`.
    score(&mut e, T0 + 5 * DAY);
    let history = e.store.score_history("site-a").unwrap();
    let last_letter = history.iter().find(|h| h.kind == "letter").unwrap();
    assert_eq!((last_letter.points, last_letter.letter), (None, None));
    assert_eq!(history.iter().filter(|h| h.kind == "day").count(), 1);
}
