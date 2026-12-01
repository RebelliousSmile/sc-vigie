//! Base d'avant la note de surveillance (#66) : les migrations 0001 à 0023
//! rejouées, `user_version` à 23. `MIGRATIONS` est privé : c'est le seul moyen
//! de fabriquer ce schéma dans un test d'intégration. Inclus par `#[path]`.

use std::path::Path;

const MIGRATIONS_23: [&str; 23] = [
    include_str!("../../migrations/0001.sql"),
    include_str!("../../migrations/0002.sql"),
    include_str!("../../migrations/0003.sql"),
    include_str!("../../migrations/0004.sql"),
    include_str!("../../migrations/0005.sql"),
    include_str!("../../migrations/0006.sql"),
    include_str!("../../migrations/0007.sql"),
    include_str!("../../migrations/0008.sql"),
    include_str!("../../migrations/0009.sql"),
    include_str!("../../migrations/0010.sql"),
    include_str!("../../migrations/0011.sql"),
    include_str!("../../migrations/0012.sql"),
    include_str!("../../migrations/0013.sql"),
    include_str!("../../migrations/0014.sql"),
    include_str!("../../migrations/0015.sql"),
    include_str!("../../migrations/0016.sql"),
    include_str!("../../migrations/0017.sql"),
    include_str!("../../migrations/0018.sql"),
    include_str!("../../migrations/0019.sql"),
    include_str!("../../migrations/0020.sql"),
    include_str!("../../migrations/0021.sql"),
    include_str!("../../migrations/0022.sql"),
    include_str!("../../migrations/0023.sql"),
];

/// Crée (ou complète) `path` au schéma 23.
pub fn build(path: &Path) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("dossier");
    }
    let conn = rusqlite::Connection::open(path).expect("open");
    conn.execute_batch("PRAGMA journal_mode=WAL;").expect("wal");
    for migration in MIGRATIONS_23 {
        conn.execute_batch(migration).expect("migration");
    }
    conn.pragma_update(None, "user_version", 23)
        .expect("version");
}
