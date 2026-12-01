// SPDX-License-Identifier: GPL-3.0-only
//! Room profiles and window classification (C-13). Matching uses only OS window metadata.

use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};

use crate::model::Size;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Table,
    Lobby,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TitleRule {
    pub regex: String,
    pub kind: Kind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomProfile {
    pub id: String,
    /// Executable names (basename, case-insensitive). Empty = any process.
    pub process: Vec<String>,
    /// Window class names (case-insensitive). Empty = any class.
    pub class: Vec<String>,
    pub title_rules: Vec<TitleRule>,
    pub aspect: f32,
    pub min_size: Size,
    pub blocked: bool,
    /// False while process/class values are unconfirmed placeholders.
    pub verified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Classification {
    Ignore,
    Blocked { room: String },
    Window { room: String, kind: Kind },
}

pub struct CompiledProfile {
    pub profile: RoomProfile,
    rules: Vec<(Regex, Kind)>,
}

/// Compile a profile. The error never includes window titles.
pub fn compile(profile: RoomProfile) -> Result<CompiledProfile, String> {
    let mut rules = Vec::new();
    for r in &profile.title_rules {
        let re = RegexBuilder::new(&r.regex)
            .size_limit(1 << 20)
            .build()
            .map_err(|_| format!("invalid title regex in room '{}'", profile.id))?;
        rules.push((re, r.kind));
    }
    Ok(CompiledProfile { profile, rules })
}

/// Parse a JSON array of profiles and compile them.
pub fn load_profiles(json: &str) -> Result<Vec<CompiledProfile>, String> {
    let raw: Vec<RoomProfile> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    raw.into_iter().map(compile).collect()
}

/// Built-in profiles. Process/class values are unverified placeholders (see BLOCKERS B-01).
pub fn builtin_profiles() -> Vec<CompiledProfile> {
    load_profiles(include_str!("../rooms/builtin.json")).expect("builtin profiles are valid")
}

fn basename(p: &str) -> &str {
    p.rsplit(['\\', '/']).next().unwrap_or(p)
}

fn process_matches(p: &RoomProfile, process: &str) -> bool {
    p.process.is_empty()
        || p.process
            .iter()
            .any(|x| x.eq_ignore_ascii_case(basename(process)))
}

fn class_matches(p: &RoomProfile, class: &str) -> bool {
    p.class.is_empty() || p.class.iter().any(|x| x.eq_ignore_ascii_case(class))
}

/// Name of the first blocked room whose process is running, if any.
pub fn blocked_running<'a>(profiles: &'a [CompiledProfile], processes: &[&str]) -> Option<&'a str> {
    profiles
        .iter()
        .filter(|c| c.profile.blocked && !c.profile.process.is_empty())
        .find(|c| processes.iter().any(|p| process_matches(&c.profile, p)))
        .map(|c| c.profile.id.as_str())
}

/// Process → class → first matching title rule. A blocked room wins before any title check.
pub fn classify(
    profiles: &[CompiledProfile],
    process: &str,
    class: &str,
    title: &str,
) -> Classification {
    for c in profiles {
        let p = &c.profile;
        if !process_matches(p, process) || !class_matches(p, class) {
            continue;
        }
        if p.blocked {
            return Classification::Blocked { room: p.id.clone() };
        }
        if let Some((_, kind)) = c.rules.iter().find(|(re, _)| re.is_match(title)) {
            return Classification::Window {
                room: p.id.clone(),
                kind: *kind,
            };
        }
    }
    Classification::Ignore
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(id: &str, process: &str, class: &str, blocked: bool) -> RoomProfile {
        RoomProfile {
            id: id.into(),
            process: if process.is_empty() {
                vec![]
            } else {
                vec![process.into()]
            },
            class: if class.is_empty() {
                vec![]
            } else {
                vec![class.into()]
            },
            title_rules: vec![
                TitleRule {
                    regex: "^Lobby".into(),
                    kind: Kind::Lobby,
                },
                TitleRule {
                    regex: r"Mesa \d+".into(),
                    kind: Kind::Table,
                },
            ],
            aspect: 1.333,
            min_size: Size { w: 800, h: 600 },
            blocked,
            verified: true,
        }
    }

    fn set() -> Vec<CompiledProfile> {
        vec![
            compile(profile("ps", "PokerStars.exe", "PSClass", false)).unwrap(),
            compile(profile("gg", "GGnet.exe", "", true)).unwrap(),
        ]
    }

    #[test]
    fn classifies_table_and_lobby() {
        let s = set();
        let t = classify(&s, r"C:\Apps\pokerstars.EXE", "psclass", "Mesa 12 - Torneo");
        assert_eq!(
            t,
            Classification::Window {
                room: "ps".into(),
                kind: Kind::Table
            }
        );
        let l = classify(&s, "PokerStars.exe", "PSClass", "Lobby principal");
        assert_eq!(
            l,
            Classification::Window {
                room: "ps".into(),
                kind: Kind::Lobby
            }
        );
    }

    #[test]
    fn first_matching_rule_wins() {
        let s = set();
        let c = classify(&s, "PokerStars.exe", "PSClass", "Lobby Mesa 3");
        assert!(matches!(
            c,
            Classification::Window {
                kind: Kind::Lobby,
                ..
            }
        ));
    }

    #[test]
    fn unmatched_title_or_process_is_ignored() {
        let s = set();
        assert_eq!(
            classify(&s, "PokerStars.exe", "PSClass", "Settings"),
            Classification::Ignore
        );
        assert_eq!(
            classify(&s, "notepad.exe", "PSClass", "Mesa 1"),
            Classification::Ignore
        );
        assert_eq!(
            classify(&s, "PokerStars.exe", "Other", "Mesa 1"),
            Classification::Ignore
        );
    }

    #[test]
    fn blocked_wins_before_title() {
        let s = set();
        assert_eq!(
            classify(&s, "GGnet.exe", "whatever", "anything"),
            Classification::Blocked { room: "gg".into() }
        );
    }

    #[test]
    fn detects_blocked_process_running() {
        let s = set();
        assert_eq!(
            blocked_running(&s, &["a.exe", r"D:\x\ggnet.exe"]),
            Some("gg")
        );
        assert_eq!(blocked_running(&s, &["PokerStars.exe"]), None);
    }

    #[test]
    fn invalid_regex_errors_without_leaking() {
        let mut p = profile("x", "", "", false);
        p.title_rules[0].regex = "(".into();
        let e = compile(p).err().unwrap();
        assert!(e.contains("room 'x'"));
    }

    #[test]
    fn builtin_profiles_load_and_are_unverified() {
        let b = builtin_profiles();
        assert!(b.len() >= 4);
        assert!(b.iter().all(|c| !c.profile.verified));
        assert!(b.iter().any(|c| c.profile.blocked));
    }
}
