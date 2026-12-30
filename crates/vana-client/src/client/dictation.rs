//! Single-utterance Android dictation. Recognised words are drafts, never key presses.

mod cues;

fn clean(s: &str) -> String {
    s.split_whitespace()
        .map(|w| w.chars().filter(|c| !c.is_control() && !crate::dat::font::is_phrase(*c)).collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}

fn key(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

type Pending = Option<(i64, bool, Option<egui::Id>)>;

fn accept(pending: &mut Pending, id: i64, chat: bool, focus: Option<egui::Id>, text: &str) -> bool {
    let Some((expected, was_chat, field)) = *pending else { return false };
    if expected != id {
        return false;
    }
    *pending = None;
    !text.trim().is_empty() && was_chat == chat && (chat || field == focus)
}

fn phrase_id(d: &crate::dat::autotrans::Dictionary, term: &str) -> Option<[u8; 4]> {
    // Match the display text, including multi-word phrases. Let the normal picker handle partial words.
    for group in &d.groups {
        for (id, text, _) in &group.phrases {
            if *id != 0 && key(text) == term {
                return Some(crate::dat::autotrans::phrase_block(group.id, *id));
            }
        }
    }
    None
}

/// Only explicit spoken prefixes change the meaning of a sentence. A second utterance after "/" can
/// complete a command. The flag asks the client to show its ordinary Auto-Translate candidates.
fn interpret(
    spoken: &str,
    after_slash: bool,
    new_line: bool,
    command: impl Fn(&str, bool) -> bool,
    phrase: impl Fn(&str) -> Option<[u8; 4]>,
) -> (String, bool) {
    let text = clean(spoken);
    let mut words: Vec<_> = text.split_whitespace().collect();
    if (new_line || after_slash)
        && words.len() >= 2
        && let Some((name, count)) = cues::repair(&key(words[0]), &key(words[1]), &words)
    {
        words.splice(..count, [name]);
    }
    let token = |n: usize| words.get(n).map_or_else(String::new, |w| key(w));
    let first = token(0);
    let second = token(1);
    // A channel cue addresses this line only. In a message already being composed these are ordinary words.
    if (new_line || after_slash) && !text.starts_with('/') {
        let channel = match (first.as_str(), second.as_str()) {
            ("link", "shell" | "shel" | "shells") | ("links", "hell" | "shell") => Some(("linkshell", 2)),
            ("linkshell" | "say" | "party", "chat") => Some((first.as_str(), 2)),
            ("linkshell" | "say" | "party", _) => Some((first.as_str(), 1)),
            _ => None,
        };
        if let Some((name, count)) = channel
            && command(name, false)
        {
            let slash = if after_slash { "" } else { "/" };
            return (format!("{slash}{name} {}", words[count..].join(" ")), false);
        }
    }
    let translation = match (first.as_str(), second.as_str()) {
        ("auto", "translate") => 2,
        ("autotranslate", _) => 1,
        _ => 0,
    };
    if translation > 0 {
        let term = words[translation..].join(" ");
        let query = key(&term);
        if !query.is_empty()
            && let Some(id) = phrase(&query)
        {
            return (super::fep::block(id), false);
        }
        return (term.trim_end_matches(['.', ',', '!', '?']).to_owned(), true);
    }
    let skip = match (first.as_str(), second.as_str()) {
        ("forward", "slash") | ("e", "mote" | "moat") => 2,
        ("slash" | "forwardslash" | "command" | "emote" | "emotes", _) => 1,
        _ if words.first() == Some(&"/") => 1,
        _ if after_slash || text.starts_with('/') => 0,
        _ => return (text, false),
    };
    let slash = if after_slash { "" } else { "/" };
    let emote = matches!(first.as_str(), "emote" | "emotes" | "e");
    if words.len() == skip && !emote {
        return (slash.to_owned(), false);
    }
    let raw = token(skip);
    let next = token(skip + 1);
    // Confusable short commands need an explicit cue. Check every correction in the loaded game's table.
    let (name, used) = match (raw.as_str(), next.as_str()) {
        ("link", "shell") | ("links", "hell") => ("linkshell", 2),
        ("heel", _) => ("heal", 1),
        ("waive", _) => ("wave", 1),
        ("bo" | "beau", _) => ("bow", 1),
        ("chair", _) if emote && !command("chair", true) => ("cheer", 1),
        _ => (raw.as_str(), 1),
    };
    if !name.is_empty() && command(name, emote) {
        let args = words[skip + used..].join(" ");
        let suffix = if args.is_empty() { String::new() } else { format!(" {args}") };
        return (format!("{slash}{name}{suffix}"), false);
    }
    (text, false)
}

/// If Android offered multiple readings of a single explicit emote, accept a unique
/// game match. Never use a lower-ranked transcript for message text or other commands.
fn resolve_emote<'a>(top: &str, others: impl Iterator<Item = &'a str>, valid: impl Fn(&str) -> bool) -> String {
    let name = |s: &str| {
        let mut words = s.split_whitespace();
        let cue = key(words.next()?);
        let word = key(words.next()?);
        (matches!(cue.as_str(), "emote" | "emotes") && !word.is_empty() && words.next().is_none()).then_some(word)
    };
    if name(top).is_none_or(|s| valid(&s)) {
        return top.to_owned();
    }
    let mut choice = None;
    for candidate in others.take(2).filter_map(name).filter(|s| valid(s)) {
        if choice.as_ref().is_some_and(|previous| *previous != candidate) {
            return top.to_owned();
        }
        choice = Some(candidate);
    }
    choice.map_or_else(|| top.to_owned(), |s| format!("/{s}"))
}

fn known_command(name: &str, emote: bool) -> bool {
    if emote { super::textcmd::is_game_emote(name) } else { super::textcmd::is_game_command(name) }
}

#[cfg(target_os = "android")]
pub(super) use android::*;

#[cfg(target_os = "android")]
mod android {
    use super::super::{World, fep, swkbd, text_field_open};
    use super::{Pending, accept, clean, interpret, known_command, phrase_id, resolve_emote};
    use jni::objects::{JClass, JObjectArray, JString};
    use std::sync::{
        Mutex,
        atomic::{AtomicI64, Ordering},
    };

    #[derive(Debug, Clone, Default)]
    pub(crate) struct Session {
        pub bounds: std::cell::Cell<Option<[f32; 4]>>,
        pending: Pending,
        translate_next: bool,
    }

    // The activity runs on the UI thread. Only the requesting keyboard can take its result.
    static NEXT: AtomicI64 = AtomicI64::new(1);
    static RESULT: Mutex<Option<(i64, Vec<String>, bool)>> = Mutex::new(None);

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_org_vanaclient_VanaClientNativeActivity_nativeDictation(
        mut env: jni::JNIEnv<'_>,
        _class: JClass<'_>,
        id: i64,
        text: JObjectArray<'_>,
        unavailable: jni::sys::jboolean,
    ) {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let count = env.get_array_length(&text).unwrap_or(0).min(3);
            let words = (0..count)
                .map(|i| {
                    let value = env.get_object_array_element(&text, i).ok().map(JString::from)?;
                    env.get_string(&value).ok().map(String::from)
                })
                .map(Option::unwrap_or_default)
                .collect();
            if let Ok(mut slot) = RESULT.lock() {
                *slot = Some((id, words, unavailable != 0));
            }
        }));
    }

    pub(in crate::client) fn request(w: &mut World, request: vana_touch_pad::Request, focus: Option<egui::Id>) {
        if request == vana_touch_pad::Request::Keyboard {
            swkbd::android_back(w);
            return;
        }
        if !text_field_open(w) {
            return;
        }
        let Some(k) = w.swkbd.as_mut() else {
            return;
        };
        if request == vana_touch_pad::Request::Clear {
            if w.typing {
                // Drop late recognition and queued keystrokes before starting a fresh draft.
                k.speech.pending = None;
                k.speech.translate_next = false;
                w.swkbd_out.clear();
                w.ime_preedit.clear();
                w.chat_input.clear();
                w.chat_anchor = None;
                w.chat_caret = None;
                w.cmd_tab = None;
                w.fep = None;
                w.line_hist.reset();
            }
            return;
        }
        if k.speech.pending.is_some() {
            return;
        }
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        k.speech.pending = Some((id, w.typing, focus));
        if crate::android_fs::with_activity(|env, a| {
            env.call_method(a, "dictate", "(J)V", &[jni::objects::JValue::Long(id)])?;
            Ok(())
        })
        .is_err()
        {
            k.speech.pending = None;
            w.chat.push_colour("Speech input is unavailable.".to_owned(), super::super::lua::ERROR);
        }
    }

    pub(in crate::client) fn update(w: &mut World, focus: Option<egui::Id>) {
        let Some((id, readings, unavailable)) = RESULT.lock().ok().and_then(|mut r| r.take()) else {
            return;
        };
        let Some(k) = w.swkbd.as_mut() else {
            return;
        };
        if !k.speech.pending.is_some_and(|p| p.0 == id) {
            return;
        }
        let mut readings = readings.into_iter();
        let words = readings.next().unwrap_or_default();
        let valid = accept(&mut k.speech.pending, id, w.typing, focus, &words);
        if unavailable {
            w.chat.push_colour("Speech input is unavailable.".to_owned(), super::super::lua::ERROR);
            return;
        }
        let next = k.speech.translate_next;
        if !valid || !text_field_open(w) {
            return;
        }
        if !w.typing {
            w.swkbd_out.push(egui::Event::Text(clean(&words)));
            return;
        }
        let words = if let Some(names) = w.names.as_ref() {
            use crate::dat::names::NameSource;
            let mut places = vana_navigation::places::Places::default();
            for id in 1..=512 {
                if let Some(label) = names.place(id as u32) {
                    places.add(id, &label);
                }
            }
            places.correct(&words)
        } else {
            words
        };
        let spoken = if next && w.fep.is_some() { format!("auto translate {words}") } else { words };
        let caret = fep::caret(w);
        let after_slash = w.chat_input.chars().take(caret).last() == Some('/') && fep::selection(w).is_none();
        let new_line = w.chat_input.is_empty() || fep::selection(w) == Some((0, w.chat_input.chars().count()));
        let (mut draft, suggest) = interpret(&spoken, after_slash, new_line, known_command, |term| {
            phrase_id(w.battle.as_ref()?.phrases.as_ref()?, term)
        });
        if new_line && !suggest && draft == spoken {
            draft = resolve_emote(&spoken, readings.as_slice().iter().map(String::as_str), |s| known_command(s, true));
        }
        if let Some(k) = w.swkbd.as_mut() {
            k.speech.translate_next = suggest && draft.is_empty();
        }
        w.fep = None;
        if !draft.is_empty() {
            let previous = w.chat_input.chars().take(caret).last();
            if fep::selection(w).is_none() && previous.is_some_and(|c| !c.is_whitespace() && c != '/') {
                draft.insert(0, ' ');
            }
            w.line_hist.edited();
            let old = w.chat_input.clone();
            fep::insert(w, &draft);
            if old == w.chat_input && fep::selection(w).is_none() {
                w.chat.push_colour("Dictation did not fit in the chat line.".to_owned(), super::super::lua::ERROR);
                return;
            }
        }
        if suggest {
            fep::open(w);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn draft(s: &str, slash: bool) -> (String, bool) {
        interpret(
            s,
            slash,
            !slash,
            |cmd, _| matches!(cmd, "wave" | "bow" | "heal" | "party" | "say" | "linkshell" | "yes" | "no"),
            |key| (key == "hello").then_some([2, 2, 3, 4]),
        )
    }
    #[test]
    fn speech_understands_unseen_cues_without_rewriting_conversation() {
        for (heard, want) in [
            ("Link shelt Ready to go?", "/linkshell Ready to go?"),
            ("Partie hello!", "/party hello!"),
            ("E mode waive", "/wave"),
            ("Comand heel", "/heal"),
            ("Forwards slash bow", "/bow"),
            ("I like the party", "I like the party"),
            ("Link should be here", "Link should be here"),
            ("Part of the team", "Part of the team"),
            ("Sayings are funny", "Sayings are funny"),
            ("Come and heal me", "Come and heal me"),
            ("Partygoers", "Partygoers"),
            ("Commanders wave", "Commanders wave"),
            ("Remote wave", "Remote wave"),
            ("My party is ready", "My party is ready"),
            ("Partly sunny", "Partly sunny"),
            ("I meant link shelt hello", "I meant link shelt hello"),
            ("Partygo now", "Partygo now"),
            ("Link sharing works", "Link sharing works"),
            ("Link. Shelt hello", "Link. Shelt hello"),
            ("Emotive wave", "Emotive wave"),
            ("Commandment wave", "Commandment wave"),
            ("Comand missing", "Comand missing"),
            ("Emoat wave", "/wave"),
            ("Pardy chat hello", "/party hello"),
            ("Lynk shell hello", "/linkshell hello"),
            ("E mode missing", "E mode missing"),
        ] {
            assert_eq!(draft(heard, false), (want.into(), false), "{heard}");
        }
        for s in ["Partie hello", "Comand heel", "E mode wave", "Link shelt OK"] {
            assert_eq!(interpret(s, false, false, |_, _| true, |_| None), (s.into(), false));
            assert_eq!(interpret(s, false, true, |_, _| false, |_| None), (s.into(), false));
        }
        assert_eq!(draft("Otto translate hello", false), (super::super::fep::block([2, 2, 3, 4]), false));
    }

    #[test]
    fn alternatives_can_resolve_an_explicit_emote_but_never_replace_a_message() {
        let resolve = |top, alternatives: &[&str]| {
            resolve_emote(top, alternatives.iter().copied(), |name| matches!(name, "wave" | "bow"))
        };
        assert_eq!(resolve("Emote weigh", &["Emote wave"]), "/wave");
        assert_eq!(resolve("Emote weigh", &["Emote bow", "Emote wave"]), "Emote weigh");
        assert_eq!(resolve("Emote bow", &["Emote wave"]), "Emote bow");
        assert_eq!(resolve("Emote weigh", &["command wave", "emote logout"]), "Emote weigh");
        assert_eq!(resolve("Weigh", &["emote wave"]), "Weigh");
        assert_eq!(resolve("Party wait", &["emote wave"]), "Party wait");
        assert_eq!(resolve("Emote weigh now", &["Emote wave"]), "Emote weigh now");
        assert_eq!(resolve("Emote weigh", &[]), "Emote weigh");
    }

    #[test]
    fn commands_and_emotes_are_only_expanded_when_requested() {
        for (s, want) in [
            ("Forward slash wave.", "/wave"),
            ("Emote, bow!", "/bow"),
            ("command wave", "/wave"),
            ("Emote yes", "/yes"),
            ("Command heal", "/heal"),
            ("command heel", "/heal"),
            ("forward slash waive", "/wave"),
            ("e mote bo", "/bow"),
            ("emote weigh", "emote weigh"),
            ("I saw a wave", "I saw a wave"),
            ("Command party Ready to go?", "/party Ready to go?"),
            ("command", "/"),
            ("forward slash", "/"),
            ("Wave", "Wave"),
            ("a command wave", "a command wave"),
            ("emote missing", "emote missing"),
            ("thank you\nparty", "thank you party"),
        ] {
            assert_eq!(draft(s, false), (want.into(), false), "{s}");
        }
        assert_eq!(draft("Wave.", true), ("wave".into(), false));
    }
    #[test]
    fn spoken_channels_address_one_chat_message() {
        for (s, want, mode) in [
            ("Link shell hello", "/linkshell hello", 5),
            ("links hell hello", "/linkshell hello", 5),
            ("link shell, party up", "/linkshell party up", 5),
            ("party chat ready", "/party ready", 4),
            ("party chat", "/party ", 4),
            ("Linkshell, Hello team!", "/linkshell Hello team!", 5),
            ("Party hello", "/party hello", 4),
            ("Say hello", "/say hello", 0),
        ] {
            let (line, suggest) = draft(s, false);
            assert_eq!(line, want);
            assert!(!suggest);
            assert_eq!(super::super::chat_channel(line.split_once(' ').unwrap().0), Some(mode));
        }
        assert_eq!(draft("Meet the party here", false), ("Meet the party here".into(), false));
        assert_eq!(draft("Party hello", true), ("party hello".into(), false));
        assert_eq!(draft("linkshell", false), ("/linkshell ".into(), false));
        assert_eq!(interpret("say hello", false, false, |_, _| true, |_| None), ("say hello".into(), false));
    }

    #[test]
    fn installed_commands_and_phrases_make_round_trip_drafts() {
        use crate::dat::{DatIndex, autotrans::Dictionary, ffximain};
        let game = crate::config::Config::load().ffxi_dir();
        let Ok(index) = DatIndex::open(&game) else { return };
        let Ok(dll) = std::fs::read(ffximain(&game)) else { return };
        let d = Dictionary::load_lang(&index, &dll, crate::dat::items::Lang::En).unwrap();
        for (words, expected) in [
            ("emote wave", "/wave"),
            ("emote bow", "/bow"),
            ("command heal", "/heal"),
            ("command party Hello", "/party Hello"),
            ("party Hello", "/party Hello"),
            ("say Hello", "/say Hello"),
            ("link shell Hello", "/linkshell Hello"),
            ("emote logout", "emote logout"),
            ("auto translate hello", "Hello!"),
            ("auto translate nice to meet you", "Nice to meet you."),
        ] {
            let (draft, suggest) = interpret(words, false, true, known_command, |term| phrase_id(&d, term));
            assert!(!suggest, "{words}");
            if expected.starts_with('/') || expected == words {
                assert_eq!(draft, expected);
            } else {
                assert_eq!(draft.chars().count(), 4);
                assert_eq!(d.expand_plain(&draft, None), expected);
            }
        }
    }

    #[test]
    fn cancelled_and_stale_results_cannot_type_in_another_field() {
        let field = Some(egui::Id::unique("first field"));
        let mut pending = Some((3, false, field));
        assert!(!accept(&mut pending, 2, false, field, "stale"));
        assert!(pending.is_some());
        assert!(!accept(&mut pending, 3, false, field, ""));
        assert!(pending.is_none());
        let mut pending = Some((4, false, field));
        assert!(!accept(&mut pending, 4, false, None, "other field"));
        let mut pending = Some((5, true, None));
        assert!(!accept(&mut pending, 5, false, None, "closed chat"));
        let mut pending = Some((6, true, None));
        assert!(accept(&mut pending, 6, true, None, "hey"));
        assert!(!accept(&mut pending, 6, true, None, "duplicate"));
    }

    #[test]
    fn translation_uses_real_phrase_blocks_or_offers_completion() {
        assert_eq!(draft("Auto-translate hello!", false), (super::super::fep::block([2, 2, 3, 4]), false));
        assert_eq!(draft("auto translate hel", false), ("hel".into(), true));
        assert_eq!(draft("auto translate", false), (String::new(), true));
    }
}
