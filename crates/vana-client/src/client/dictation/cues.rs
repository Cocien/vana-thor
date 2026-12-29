//! English cue classifier trained by scripts/train_speech.py. Score only the opening
//! words. A match is a suggestion to the normal game command and phrase lookups.
use std::{collections::HashMap, sync::LazyLock};

#[derive(serde::Deserialize)]
struct Model<'a> {
    labels: [&'a str; 7],
    bias: [i32; 7],
    #[serde(borrow)]
    weights: HashMap<&'a str, [i16; 7]>,
}

static MODEL: LazyLock<Model<'static>> =
    LazyLock::new(|| serde_json::from_str(include_str!("cues.json")).expect("bundled speech weights"));

fn classify(word: &str) -> Option<&'static str> {
    if !(4..=15).contains(&word.len()) || !word.bytes().all(|b| b.is_ascii_lowercase()) {
        return None;
    }
    let model = &*MODEL;
    let mut scores = model.bias;
    let marked = format!("^{word}$");
    for n in [2, 3] {
        for i in 0..=marked.len() - n {
            let gram = &marked[i..i + n];
            // Training used binary features. Repeated sounds count only once.
            if !marked[..i + n - 1].contains(gram)
                && let Some(weights) = model.weights.get(gram)
            {
                for (sum, weight) in scores.iter_mut().zip(weights) {
                    *sum += i32::from(*weight);
                }
            }
        }
    }
    let mut ranked = std::array::from_fn::<_, 7, _>(|i| (model.labels[i], scores[i]));
    ranked.sort_unstable_by_key(|&(_, score)| std::cmp::Reverse(score));
    let (label, score) = ranked[0];
    // Abstain on close scores. Also guard against longer words containing an entire cue.
    let gap = score - ranked[1].1;
    match label {
        "linkshell" if gap >= 3000 && (7..=10).contains(&word.len()) && word.starts_with('l') => Some(label),
        "party" if gap >= 1200 && word.len() <= 6 && word.starts_with('p') => Some(label),
        "emote" if gap >= 1200 && word.len() <= 6 && word.starts_with('e') => Some(label),
        "command" if gap >= 2500 && word.len() <= 8 => Some(label),
        "slash" if gap >= 2500 => Some(label),
        "translate" if gap >= 3000 => Some("autotranslate"),
        _ => None,
    }
}

pub(super) fn repair(first: &str, second: &str, words: &[&str]) -> Option<(&'static str, usize)> {
    if words.len() < 2 || words[0].starts_with('/') || first.len() > 15 {
        return None;
    }
    // Leave all exact cues to the existing parser, including bare cues followed by a second recording.
    match first {
        "command" | "slash" | "forwardslash" | "party" | "say" | "emote" | "emotes" | "linkshell" | "autotranslate" => {
            None
        }
        "link" | "links" | "lynk" | "e" | "auto" | "otto" | "forward" | "forwards" | "foward" => {
            if words.len() < 3 || second.len() > 12 || words[0].ends_with(['.', '!', '?']) {
                return None;
            }
            classify(&format!("{first}{second}")).map(|name| (name, 2))
        }
        _ => classify(first).map(|name| (name, 1)),
    }
}
