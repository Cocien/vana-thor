//! Trusts' main and sub jobs for a server that sends them as 0 (ours: data/trusts.txt, by the trust's model). Only
//! views that show jobs read this; the roster keeps the server's zeros, as FFXiMain's does.

use super::World;
use super::items::JOBS;
use super::party::Member;
use std::collections::HashMap;
use std::sync::LazyLock;

const BUNDLED: &str = include_str!("../../data/trusts.txt");

/// Model id -> (main job, sub job).
static TABLE: LazyLock<HashMap<u16, (u8, u8)>> = LazyLock::new(|| parse(BUNDLED));

fn parse(text: &str) -> HashMap<u16, (u8, u8)> {
    let job = |s: &str| JOBS.iter().position(|j| !j.is_empty() && *j == s).map(|i| i as u8);
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            Some((f.get(1)?.parse().ok()?, (job(f.get(2)?)?, job(f.get(3)?)?)))
        })
        .collect()
}

/// A trust's jobs by its model, from the table.
pub fn by_model(model: u16) -> Option<(u8, u8)> {
    TABLE.get(&model).copied()
}

/// The jobs to show for a party member: the server's, else ours from our stats (as the party window's own row), else,
/// for a trust it sent none for, the table's (levels 0).
pub fn shown(w: &World, m: &Member) -> [u8; 5] {
    let own = w.stats.as_ref().filter(|_| m.id == w.my_id).map(|s| (s.main, s.sub));
    let at = w.entity_at(m.index).map(|(id, e)| (id, e.marks.trust, e.model));
    pick(m.jobs, own, trust_jobs(m.id, at))
}

/// The table's jobs for member `id` when the entity at its index, `at` (id, trust mark, model), is that trust.
fn trust_jobs(id: u32, at: Option<(u32, bool, u16)>) -> Option<(u8, u8)> {
    at.filter(|&(at_id, trust, _)| at_id == id && trust).and_then(|(_, _, model)| by_model(model))
}

/// `shown`'s choice: `own` is our (main, sub) as (job, level) when the member is us, `trust` the table's jobs when
/// the member is a trust.
fn pick(jobs: [u8; 5], own: Option<((u8, u8), (u8, u8))>, trust: Option<(u8, u8)>) -> [u8; 5] {
    if jobs[0] != 0 {
        return jobs;
    }
    match (own, trust) {
        (Some((main, sub)), _) => [main.0, main.1, sub.0, sub.1, jobs[4]],
        (None, Some((main, sub))) => [main, 0, sub, 0, 0],
        (None, None) => jobs,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_parses() {
        let rows = BUNDLED.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).count();
        assert_eq!(TABLE.len(), rows, "a row with a bad model or job, or a repeated model");
        assert_eq!(rows, 122);
    }

    #[test]
    fn known_trusts() {
        // Valaineral, Koru-Moru and Kupofried by the models retail sent; Shantotto II apart from Shantotto.
        assert_eq!(by_model(3014), Some((7, 1)));
        assert_eq!(by_model(3057), Some((5, 3)));
        assert_eq!(by_model(3093), Some((21, 10)));
        assert_eq!(by_model(3000), Some((4, 4)));
        assert_eq!(by_model(3110), Some((4, 3)));
        assert_eq!(by_model(2999), None);
    }

    #[test]
    fn server_jobs_first() {
        let sent = [1, 75, 3, 37, 0];
        assert_eq!(pick(sent, Some(((7, 99), (1, 49))), Some((4, 4))), sent);
    }

    #[test]
    fn ours_from_stats() {
        assert_eq!(pick([0, 0, 0, 0, 2], Some(((7, 99), (1, 49))), None), [7, 99, 1, 49, 2]);
    }

    #[test]
    fn trust_from_table() {
        assert_eq!(pick([0; 5], None, Some((5, 3))), [5, 0, 3, 0, 0]);
        assert_eq!(pick([0; 5], None, None), [0; 5]);
    }

    #[test]
    fn trust_by_entity() {
        assert_eq!(trust_jobs(7, Some((7, true, 3057))), Some((5, 3)));
        // Another entity now holds the index, or it is not a trust.
        assert_eq!(trust_jobs(7, Some((8, true, 3057))), None);
        assert_eq!(trust_jobs(7, Some((7, false, 3057))), None);
        assert_eq!(trust_jobs(7, None), None);
    }
}
