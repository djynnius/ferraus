//! LilyPond source writer (absolute pitches, chord names, lyrics, drum staves, grand
//! staves, repeats as repeat commands) and a reader for the same subset.

use crate::chords;
use crate::model::*;
use crate::pitch::{lcm, type_for, TYPES};
use ferraus_core::{Error, Result};
use std::fmt::Write as _;

fn ly_pitch(p: Pitch) -> String {
    let mut s = String::new();
    s.push(p.step.to_ascii_lowercase());
    let acc = match p.alter {
        2 => "isis",
        1 => "is",
        -1 => "es",
        -2 => "eses",
        _ => "",
    };
    s.push_str(acc);
    // c = C3; c' = C4
    let marks = p.octave as i32 - 3;
    if marks > 0 {
        s.push_str(&"'".repeat(marks as usize));
    } else if marks < 0 {
        s.push_str(&",".repeat((-marks) as usize));
    }
    s
}

fn ly_dur(t: &str, dots: u8) -> String {
    let base = match t {
        "breve" => "\\breve",
        "whole" => "1",
        "half" => "2",
        "quarter" => "4",
        "eighth" => "8",
        "16th" => "16",
        "32nd" => "32",
        "64th" => "64",
        "128th" => "128",
        _ => "4",
    };
    format!("{base}{}", ".".repeat(dots as usize))
}

/// Duration string for a plain (non-tuplet) length; falls back to a scaled duration.
fn dur_for(d: u32, div: u32, tup: Option<(u32, u32)>) -> String {
    match type_for(d, div, tup) {
        Some((t, dots)) => ly_dur(t, dots),
        None => {
            // quarter scaled: 4*n/m
            let g = crate::pitch::gcd(d as u64, div as u64);
            format!("4*{}/{}", d as u64 / g, div as u64 / g)
        }
    }
}

fn drum_name(key: i32) -> &'static str {
    match key {
        35 => "bda",
        36 => "bd",
        37 => "ss",
        38 => "sn",
        39 => "hc",
        40 => "sne",
        41 => "tomfl",
        42 => "hhc",
        43 => "tomfh",
        44 => "hhp",
        45 => "toml",
        46 => "hho",
        47 => "tomml",
        48 => "tommh",
        49 => "cymc",
        50 => "tomh",
        51 => "cymr",
        52 => "cymch",
        53 => "rb",
        54 => "tamb",
        55 => "cyms",
        56 => "cb",
        57 => "cymcb",
        59 => "cymrb",
        _ => "sn",
    }
}

fn drum_key(name: &str) -> Option<i32> {
    Some(match name {
        "bda" => 35,
        "bd" | "bassdrum" => 36,
        "ss" | "sidestick" => 37,
        "sn" | "snare" => 38,
        "hc" | "handclap" => 39,
        "sne" => 40,
        "tomfl" => 41,
        "hhc" | "hh" => 42,
        "tomfh" => 43,
        "hhp" => 44,
        "toml" => 45,
        "hho" => 46,
        "tomml" => 47,
        "tommh" => 48,
        "cymc" | "cymca" => 49,
        "tomh" => 50,
        "cymr" | "cymra" => 51,
        "cymch" => 52,
        "rb" => 53,
        "tamb" => 54,
        "cyms" => 55,
        "cb" => 56,
        "cymcb" => 57,
        "cymrb" => 59,
        _ => return None,
    })
}

fn quality_ly(q: &str) -> &'static str {
    match q {
        "maj" => "",
        "min" => ":m",
        "7" => ":7",
        "maj7" => ":maj7",
        "m7" => ":m7",
        "dim" => ":dim",
        "dim7" => ":dim7",
        "m7b5" => ":m7.5-",
        "aug" => ":aug",
        "sus2" => ":sus2",
        "sus4" => ":sus4",
        "add9" => ":5.9",
        "6" => ":6",
        "m6" => ":m6",
        "9" => ":9",
        _ => "",
    }
}

fn spelled_ly(s: Spelled) -> String {
    ly_pitch(Pitch { step: s.step, alter: s.alter, octave: 3 })
}

/// Serialize as LilyPond source.
pub fn write(score: &Score) -> String {
    let mut s = String::new();
    s.push_str("\\version \"2.24.0\"\n\n");
    s.push_str("\\header {\n");
    if let Some(t) = &score.title {
        let _ = writeln!(s, "  title = \"{}\"", t.replace('"', "'"));
    }
    if let Some(c) = &score.composer {
        let _ = writeln!(s, "  composer = \"{}\"", c.replace('"', "'"));
    }
    s.push_str("  tagline = ##f\n}\n\n");
    s.push_str("\\score {\n  <<\n");
    for p in &score.parts {
        // chord names above the first staff of the part
        let st0 = &p.staves[0];
        if st0.measures.iter().any(|m| !m.harmonies.is_empty()) {
            s.push_str("    \\new ChordNames \\chordmode {\n      ");
            s.push_str(&chord_line(score, st0));
            s.push_str("\n    }\n");
        }
        if p.percussion {
            let _ =
                writeln!(s, "    \\new DrumStaff \\with {{ instrumentName = \"{}\" }} <<", p.name.replace('"', "'"));
            write_voices(&mut s, score, st0, true, "      ");
            s.push_str("    >>\n");
            continue;
        }
        if p.staves.len() > 1 {
            let _ =
                writeln!(s, "    \\new PianoStaff \\with {{ instrumentName = \"{}\" }} <<", p.name.replace('"', "'"));
            for st in &p.staves {
                let _ = writeln!(s, "      \\new Staff = \"{}{}\" <<", p.id, st.number);
                write_voices(&mut s, score, st, false, "        ");
                s.push_str("      >>\n");
            }
            s.push_str("    >>\n");
        } else {
            let _ = writeln!(s, "    \\new Staff \\with {{ instrumentName = \"{}\" }} <<", p.name.replace('"', "'"));
            write_voices(&mut s, score, st0, false, "      ");
            s.push_str("    >>\n");
        }
        // lyrics
        let mut syl = Vec::new();
        for m in &st0.measures {
            if let Some(v) = m.voices.iter().find(|v| v.number == 1) {
                for e in &v.events {
                    if e.is_rest() || e.notes.iter().all(|n| n.tie_stop) {
                        continue;
                    }
                    match e.lyrics.first() {
                        Some(l) => {
                            let t = if l.text.chars().all(|c| c.is_alphanumeric()) {
                                l.text.clone()
                            } else {
                                format!("\"{}\"", l.text.replace('"', "'"))
                            };
                            syl.push(t);
                            if l.syllabic == "begin" || l.syllabic == "middle" {
                                syl.push("--".into());
                            }
                        }
                        None => syl.push("_".into()),
                    }
                }
            }
        }
        if syl.iter().any(|x| x != "_" && x != "--") {
            let _ = writeln!(s, "    \\new Lyrics \\lyricsto \"{}-1-v1\" {{ {} }}", p.id, syl.join(" "));
        }
    }
    s.push_str("  >>\n  \\layout { }\n}\n");
    s
}

fn chord_line(score: &Score, st: &Staff) -> String {
    let div = score.divisions;
    let mut out = Vec::new();
    for (mi, m) in st.measures.iter().enumerate() {
        let len: u32 = m.voices.first().map(|v| v.events.iter().map(|e| e.duration).sum()).unwrap_or(0);
        let len = if len == 0 { Score::time_at(st, mi).measure_divisions(div) } else { len };
        if mi == 0 && m.implicit {
            out.push(format!("\\partial {}", dur_for(len, div, None)));
        }
        let mut hs: Vec<&Harmony> = m.harmonies.iter().collect();
        hs.sort_by_key(|h| h.offset);
        let mut pos = 0u32;
        let mut cur: Option<String> = None;
        let mut bounds: Vec<(u32, Option<String>)> = Vec::new();
        for h in hs {
            if h.offset > pos {
                bounds.push((h.offset - pos, cur.clone()));
                pos = h.offset;
            }
            let mut c = format!("{}{}", spelled_ly(h.root), "");
            let q = quality_ly(&h.quality);
            let dur_marker = "{D}";
            c = format!("{c}{dur_marker}{q}");
            if let Some(b) = h.bass {
                c.push('/');
                c.push_str(&spelled_ly(b));
            }
            cur = Some(c);
        }
        if len > pos {
            bounds.push((len - pos, cur.clone()));
        }
        for (d, c) in bounds {
            let ds = dur_for(d, div, None);
            match c {
                Some(c) => out.push(c.replace("{D}", &ds)),
                None => out.push(format!("s{ds}")),
            }
        }
        out.push("|".into());
    }
    out.join(" ")
}

fn write_voices(s: &mut String, score: &Score, st: &Staff, drums: bool, ind: &str) {
    let two = st.measures.iter().any(|m| m.voices.len() > 1);
    let nv = if two { 2 } else { 1 };
    let part_id = "";
    let _ = part_id;
    for vn in 1..=nv {
        let name = format!("{}-{}-v{}", "P", st.number, vn);
        let _ = name;
        let mode = if drums { "\\drummode" } else { "" };
        let voice_cmd = if drums { "DrumVoice" } else { "Voice" };
        let _ = writeln!(s, "{ind}\\new {voice_cmd} = \"{}\" {mode} {{", voice_id(score, st, vn));
        let mut body = String::new();
        if two {
            body.push_str(if vn == 1 { "\\voiceOne " } else { "\\voiceTwo " });
        }
        body.push_str(&voice_music(score, st, vn, drums, vn == 1));
        for line in wrap(&body, 90) {
            let _ = writeln!(s, "{ind}  {line}");
        }
        let _ = writeln!(s, "{ind}}}");
    }
}

fn voice_id(score: &Score, st: &Staff, vn: u32) -> String {
    // the lyrics refer to "<part>-<staff>-v<voice>"
    let pid = score
        .parts
        .iter()
        .find(|p| p.staves.iter().any(|x| std::ptr::eq(x, st)))
        .map(|p| p.id.clone())
        .unwrap_or_else(|| "P1".into());
    format!("{pid}-{}-v{vn}", st.number)
}

/// Quote a LilyPond string, escaping characters that would end or alter it.
fn ly_quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' | '\r' | '\t' => out.push(' '),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

fn wrap(s: &str, width: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    // Keep quoted strings together so that wrapping preserves their contents.
    let mut toks: Vec<String> = Vec::new();
    let mut quoted = false;
    let mut escaped = false;
    let mut pending = String::new();
    for (i, part) in s.split(' ').enumerate() {
        if i > 0 {
            if quoted {
                pending.push(' ');
            } else {
                toks.push(std::mem::take(&mut pending));
            }
        }
        pending.push_str(part);
        for c in part.chars() {
            if escaped {
                escaped = false;
            } else if quoted && c == '\\' {
                escaped = true;
            } else if c == '"' {
                quoted = !quoted;
            }
        }
    }
    toks.push(pending);
    for tok in &toks {
        if !cur.is_empty() && cur.len() + tok.len() + 1 > width {
            out.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(tok);
        if tok == "|" {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Marks assigned to the principal events of each measure.
struct MarkPlan<T> {
    voices: Vec<u32>,
    events: Vec<Vec<Vec<T>>>,
    end: Vec<T>,
}

/// Attach each mark to the principal event starting at its offset, or to the event
/// containing it. Marks at the end of a measure move to the next available event.
fn plan_marks<T: Copy>(st: &Staff, marks: impl Fn(usize) -> Vec<(u32, T)>) -> MarkPlan<T> {
    let nv = if st.measures.iter().any(|m| m.voices.len() > 1) { 2 } else { 1 };
    let mut plan = MarkPlan { voices: Vec::new(), events: Vec::new(), end: Vec::new() };
    let mut pending: Vec<T> = Vec::new();
    for (mi, m) in st.measures.iter().enumerate() {
        let vn = (1..=nv)
            .find(|vn| m.voices.iter().any(|v| v.number == *vn && v.events.iter().any(|e| !e.grace && e.duration > 0)))
            .unwrap_or(1);
        let voice = m.voices.iter().find(|v| v.number == vn);
        let mut current = marks(mi);
        current.sort_by_key(|(offset, _)| *offset);
        let mut items: Vec<(u32, T)> = pending.drain(..).map(|t| (0, t)).collect();
        items.extend(current);

        // An absent voice is written as one spacer covering the measure.
        let spans: Vec<(bool, u32)> = match voice {
            Some(v) => v.events.iter().map(|e| (!e.grace && e.duration > 0, e.duration)).collect(),
            None => {
                let len: u32 =
                    m.voices.iter().map(|v| v.events.iter().map(|e| e.duration).sum::<u32>()).max().unwrap_or(0);
                vec![(true, len.max(1))]
            }
        };
        let mut events: Vec<Vec<T>> = (0..spans.len()).map(|_| Vec::new()).collect();
        let mut idx = 0;
        let mut pos = 0u32;
        for (ei, (principal, duration)) in spans.iter().enumerate() {
            if !principal {
                continue;
            }
            let end = pos + duration;
            while idx < items.len() && items[idx].0 < end {
                events[ei].push(items[idx].1);
                idx += 1;
            }
            pos = end;
        }
        pending.extend(items[idx..].iter().map(|(_, t)| *t));
        plan.voices.push(vn);
        plan.events.push(events);
    }
    plan.end = pending;
    plan
}

fn is_hairpin_stop(d: &Direction) -> bool {
    d.kind == "wedge" && d.value == "stop"
}

fn is_hairpin_start(d: &Direction) -> bool {
    d.kind == "wedge" && matches!(d.value.as_str(), "crescendo" | "diminuendo")
}

/// End an active hairpin before starting another one on the same event.
fn order_directions<'a>(mut dirs: Vec<&'a Direction>, active: &mut bool) -> Vec<&'a Direction> {
    if *active {
        let start = dirs.iter().position(|d| is_hairpin_start(d));
        let stop = dirs.iter().position(|d| is_hairpin_stop(d));
        if let (Some(start), Some(stop)) = (start, stop) {
            if stop > start {
                let d = dirs.remove(stop);
                dirs.insert(start, d);
            }
        }
    }
    for d in &dirs {
        if is_hairpin_start(d) {
            *active = true;
        } else if is_hairpin_stop(d) || d.kind == "dynamic" {
            *active = false;
        }
    }
    dirs
}

fn ly_dynamic(d: &str) -> String {
    match d {
        // MusicXML dynamics that LilyPond does not define as commands.
        "pppppp" | "ffffff" | "sffz" | "rf" | "pf" | "sfpp" => {
            format!("-#(make-dynamic-script {})", ly_quote(d))
        }
        _ if crate::musicxml::DYNAMICS.contains(&d) => format!("\\{d}"),
        _ => format!("\\{}", crate::musicxml::dynamic_tag(d)),
    }
}

fn ly_event_dynamic(d: &str) -> String {
    if crate::musicxml::DYNAMICS.contains(&d) {
        ly_dynamic(d)
    } else {
        format!("\\{d}")
    }
}

fn ly_direction(d: &Direction) -> String {
    match (d.kind.as_str(), d.value.as_str()) {
        ("pedal", "start") => "\\sustainOn".into(),
        ("pedal", "stop") => "\\sustainOff".into(),
        ("pedal", "change") => "\\sustainOff\\sustainOn".into(),
        ("wedge", "crescendo") => "\\<".into(),
        ("wedge", "diminuendo") => "\\>".into(),
        ("wedge", "stop") => "\\!".into(),
        ("dynamic", value) => {
            let dy = ly_dynamic(value);
            if d.placement.as_deref() == Some("above") {
                format!("^{}", dy.strip_prefix('-').unwrap_or(&dy))
            } else {
                dy
            }
        }
        ("pedal" | "wedge", _) => String::new(),
        (_, value) => {
            let prefix = if d.placement.as_deref() == Some("below") { '_' } else { '^' };
            format!("{prefix}\\markup {{ {} }}", ly_quote(value))
        }
    }
}

fn plan_directions(st: &Staff) -> MarkPlan<&Direction> {
    let mut plan = plan_marks(st, |mi| st.measures[mi].directions.iter().map(|d| (d.offset, d)).collect());
    let mut active = false;
    for (mi, m) in plan.events.iter_mut().enumerate() {
        let vn = plan.voices[mi];
        let voice = st.measures[mi].voices.iter().find(|v| v.number == vn);
        for (ei, dirs) in m.iter_mut().enumerate() {
            let event_dynamic = voice.and_then(|v| v.events.get(ei)).and_then(|e| e.dynamic.as_ref());
            let mut seen: Vec<&str> = event_dynamic.into_iter().map(String::as_str).collect();
            dirs.retain(|d| {
                if d.kind != "dynamic" {
                    return true;
                }
                if seen.contains(&d.value.as_str()) {
                    false
                } else {
                    seen.push(d.value.as_str());
                    true
                }
            });
            if event_dynamic.is_some() {
                // The event's dynamic ends any active hairpin.
                active = false;
            }
            *dirs = order_directions(std::mem::take(dirs), &mut active);
        }
    }
    plan.end = order_directions(std::mem::take(&mut plan.end), &mut active);
    plan
}

fn ly_tempo(t: &TempoMark) -> String {
    let bpm = t.bpm.round() as i64;
    match &t.text {
        Some(text) if !text.is_empty() => format!("\\tempo {} 4 = {bpm}", ly_quote(text)),
        _ => format!("\\tempo 4 = {bpm}"),
    }
}

fn render_directions(dirs: &[&Direction]) -> String {
    dirs.iter().map(|d| ly_direction(d)).collect()
}

fn is_spanner_direction(d: &Direction) -> bool {
    matches!(d.kind.as_str(), "pedal" | "wedge")
}

/// Text and dynamics at the end of the piece are placed near the end of the last event,
/// because LilyPond cannot engrave them after the final barline.
fn final_annotations(dirs: &[&Direction], duration: u32, div: u32, tup: Option<(u32, u32)>) -> Vec<String> {
    let (a, b) = tup.unwrap_or((1, 1));
    let num = duration as u64 * 7 * a as u64;
    let den = div.max(1) as u64 * 8 * b.max(1) as u64;
    let g = crate::pitch::gcd(num, den).max(1);
    let delay = format!("4*{}/{}", num / g, den / g);
    dirs.iter()
        .filter(|d| !is_spanner_direction(d))
        .map(|d| {
            let annotation = if d.kind == "dynamic" {
                let dy = ly_dynamic(&d.value);
                if d.placement.as_deref() == Some("above") {
                    format!("^{}", dy.strip_prefix('-').unwrap_or(&dy))
                } else if dy.starts_with('-') {
                    dy
                } else {
                    format!("-{dy}")
                }
            } else {
                let prefix = if d.placement.as_deref() == Some("below") { '_' } else { '^' };
                format!("{prefix}{}", ly_quote(&d.value))
            };
            format!("\\after {delay} {annotation}")
        })
        .collect()
}

fn voice_music(score: &Score, st: &Staff, vn: u32, drums: bool, with_meta: bool) -> String {
    let div = score.divisions;
    let mut toks: Vec<String> = Vec::new();
    let mut cur_time: Option<TimeSig> = None;
    let mut cur_key: Option<KeySig> = None;
    let directions = plan_directions(st);
    let tempos = plan_marks(st, |mi| st.measures[mi].tempo.iter().map(|t| (t.offset, t)).collect());
    let final_event = if directions.end.iter().any(|d| !is_spanner_direction(d)) {
        st.measures.iter().enumerate().rev().find_map(|(mi, m)| {
            let carrier = directions.voices[mi];
            match m.voices.iter().find(|v| v.number == carrier) {
                Some(v) => v
                    .events
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(_, e)| !e.grace && e.duration > 0)
                    .map(|(ei, e)| (mi, ei, carrier, e.duration, e.tuplet.map(|t| (t.actual, t.normal)))),
                None => {
                    let len: u32 =
                        m.voices.iter().map(|v| v.events.iter().map(|e| e.duration).sum::<u32>()).max().unwrap_or(0);
                    Some((mi, 0, carrier, len.max(1), None))
                }
            }
        })
    } else {
        None
    };
    if vn == 1 && st.measures.iter().any(|m| m.directions.iter().any(|d| d.kind == "pedal")) {
        let ctx = if drums { "DrumStaff" } else { "Staff" };
        toks.push(format!("\\set {ctx}.pedalSustainStyle = #'bracket"));
        if directions.end.iter().any(|d| d.kind == "pedal" && d.value == "stop") {
            toks.push(format!("\\override {ctx}.PianoPedalBracket.to-barline = ##t"));
        }
    }
    for (mi, m) in st.measures.iter().enumerate() {
        let time = Score::time_at(st, mi);
        let key = Score::key_at(st, mi);
        if mi == 0 {
            if let Some(c) = &m.clef {
                if !drums {
                    toks.push(format!(
                        "\\clef {}",
                        match c.sign.as_str() {
                            "F" => "bass",
                            "C" => "alto",
                            _ => "treble",
                        }
                    ));
                }
            }
        }
        if cur_key != Some(key) && !drums {
            let t = crate::pitch::key_tonic(key);
            toks.push(format!(
                "\\key {} {}",
                spelled_ly(t).trim_end_matches(','),
                if key.mode == Mode::Minor { "\\minor" } else { "\\major" }
            ));
            cur_key = Some(key);
        }
        if cur_time != Some(time) {
            toks.push(format!("\\time {}/{}", time.beats, time.beat_type));
            cur_time = Some(time);
        }
        let voice = m.voices.iter().find(|v| v.number == vn);
        let len: u32 = m.voices.iter().map(|v| v.events.iter().map(|e| e.duration).sum::<u32>()).max().unwrap_or(0);
        if mi == 0 && m.implicit {
            toks.push(format!("\\partial {}", dur_for(len, div, None)));
        }
        if with_meta {
            if m.repeat_start {
                toks.push("\\set Score.repeatCommands = #'(start-repeat)".into());
            }
            if let Some(e) = &m.ending {
                if e.starts() {
                    toks.push(format!("\\set Score.repeatCommands = #'((volta \"{}\"))", e.number));
                }
            }
        }
        let with_directions = directions.voices[mi] == vn;
        match voice {
            None => {
                // spacer for an absent voice
                if with_directions {
                    toks.extend(tempos.events[mi][0].iter().map(|t| ly_tempo(t)));
                }
                if let Some((fm, 0, fv, duration, tup)) = final_event {
                    if fm == mi && fv == vn {
                        toks.extend(final_annotations(&directions.end, duration, div, tup));
                    }
                }
                let mut tok = format!("s{}", dur_for(len.max(1), div, None));
                if with_directions {
                    tok.push_str(&render_directions(&directions.events[mi][0]));
                }
                toks.push(tok);
            }
            Some(v) => {
                let mut in_tuplet = false;
                let mut in_grace = false;
                for (ei, e) in v.events.iter().enumerate() {
                    if with_directions && (ei == 0 || (!v.events[ei - 1].grace && v.events[ei - 1].duration > 0)) {
                        if let Some(k) = (ei..v.events.len()).find(|&k| !v.events[k].grace && v.events[k].duration > 0)
                        {
                            toks.extend(tempos.events[mi][k].iter().map(|t| ly_tempo(t)));
                        }
                    }
                    if let Some(t) = e.tuplet {
                        if t.start && !in_tuplet {
                            if in_grace {
                                toks.push("}".into());
                                in_grace = false;
                            }
                            toks.push(format!("\\tuplet {}/{} {{", t.actual, t.normal));
                            in_tuplet = true;
                        }
                    }
                    if e.grace && !in_grace {
                        toks.push("\\grace {".into());
                        in_grace = true;
                    }
                    let tup = e.tuplet.map(|t| (t.actual, t.normal));
                    let d = if e.grace {
                        match &e.note_type {
                            Some(t) => ly_dur(t, e.dots),
                            None => "8".into(),
                        }
                    } else if e.measure_rest {
                        dur_for(e.duration, div, None)
                    } else {
                        dur_for(e.duration, div, tup)
                    };
                    if let Some((fm, fe, fv, duration, tup)) = final_event {
                        if fm == mi && fe == ei && fv == vn {
                            toks.extend(final_annotations(&directions.end, duration, div, tup));
                        }
                    }
                    let mut tok = String::new();
                    if let Some(dy) = &e.dynamic {
                        let _ = dy;
                    }
                    if e.is_rest() {
                        if e.measure_rest && e.visible {
                            tok.push_str(&format!("R{d}"));
                        } else {
                            tok.push_str(&format!("{}{d}", if e.visible { "r" } else { "s" }));
                        }
                    } else if e.notes.len() == 1 {
                        let n = &e.notes[0];
                        let p = if drums { drum_name(n.midi).to_string() } else { ly_pitch(n.pitch) };
                        tok.push_str(&format!("{p}{d}"));
                        if n.tie_start {
                            tok.push('~');
                        }
                    } else {
                        tok.push('<');
                        let ps: Vec<String> = e
                            .notes
                            .iter()
                            .map(|n| {
                                let mut p = if drums { drum_name(n.midi).to_string() } else { ly_pitch(n.pitch) };
                                if n.tie_start {
                                    p.push('~');
                                }
                                p
                            })
                            .collect();
                        tok.push_str(&ps.join(" "));
                        tok.push('>');
                        tok.push_str(&d);
                    }
                    for a in &e.articulations {
                        tok.push_str(match a.as_str() {
                            "staccato" => "-.",
                            "tenuto" => "--",
                            "accent" => "->",
                            "marcato" => "-^",
                            "staccatissimo" => "-!",
                            "fermata" => "\\fermata",
                            _ => "",
                        });
                    }
                    if e.arpeggio && !e.is_rest() {
                        tok.push_str("\\arpeggio");
                    }
                    let dirs: &[&Direction] = if with_directions { &directions.events[mi][ei] } else { &[] };
                    if let Some(dy) = &e.dynamic {
                        // Close a previous hairpin before the dynamic, and write the dynamic
                        // before any hairpin that starts here.
                        let mut written = false;
                        for d in dirs {
                            if !written && !is_hairpin_stop(d) {
                                tok.push_str(&ly_event_dynamic(dy));
                                written = true;
                            }
                            tok.push_str(&ly_direction(d));
                        }
                        if !written {
                            tok.push_str(&ly_event_dynamic(dy));
                        }
                    } else {
                        tok.push_str(&render_directions(dirs));
                    }
                    for sl in &e.slurs {
                        tok.push_str(if sl == "start" { "(" } else { ")" });
                    }
                    toks.push(tok);
                    if in_grace
                        && (!v.events.get(ei + 1).map(|n| n.grace).unwrap_or(false)
                            || (in_tuplet && e.tuplet.map(|t| t.stop).unwrap_or(false)))
                    {
                        toks.push("}".into());
                        in_grace = false;
                    }
                    if let Some(t) = e.tuplet {
                        if t.stop && in_tuplet {
                            toks.push("}".into());
                            in_tuplet = false;
                        }
                    }
                }
                if in_tuplet {
                    toks.push("}".into());
                }
            }
        }
        if mi + 1 == st.measures.len() && with_directions {
            toks.extend(tempos.end.iter().map(|t| ly_tempo(t)));
        }
        if mi + 1 == st.measures.len() && with_directions && !directions.end.is_empty() {
            let end: String = directions
                .end
                .iter()
                .filter(|d| final_event.is_none() || is_spanner_direction(d))
                .map(|d| ly_direction(d))
                .collect();
            if !end.is_empty() {
                toks.push(format!("<>{end}"));
                // A hairpin ending at an incomplete final measure needs a barline.
                if len < time.measure_divisions(div)
                    && directions.end.iter().any(|d| is_hairpin_stop(d))
                    && !matches!(m.barline.as_deref(), Some("light-heavy" | "light-light"))
                {
                    toks.push("\\bar \"\"".into());
                }
            }
        }
        if with_meta {
            if let Some(e) = &m.ending {
                if e.stops() {
                    toks.push("\\set Score.repeatCommands = #'((volta #f))".into());
                }
            }
            if m.repeat_end.is_some() {
                toks.push("\\set Score.repeatCommands = #'(end-repeat)".into());
            }
            if m.barline.as_deref() == Some("light-heavy") {
                toks.push("\\bar \"|.\"".into());
            } else if m.barline.as_deref() == Some("light-light") {
                toks.push("\\bar \"||\"".into());
            }
        }
        toks.push("|".into());
    }
    toks.join(" ")
}

// ------------------------------------------------------------------------------------
// Reader (subset)
// ------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Cmd(String),
    Word(String),
    Str(String),
    Open,
    Close,
    ChordOpen,
    ChordClose,
    SimOpen,
    SimClose,
    Bar,
    Other(char),
}

fn tokenize(src: &str) -> Vec<Tok> {
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < chars.len() {
        let c = chars[i];
        if c == '%' {
            if i + 1 < chars.len() && chars[i + 1] == '{' {
                while i + 1 < chars.len() && !(chars[i] == '%' && chars[i + 1] == '}') {
                    i += 1;
                }
                i += 2;
            } else {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            continue;
        }
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        match c {
            '{' => {
                out.push(Tok::Open);
                i += 1;
            }
            '}' => {
                out.push(Tok::Close);
                i += 1;
            }
            '<' if i + 1 < chars.len() && chars[i + 1] == '<' => {
                out.push(Tok::SimOpen);
                i += 2;
            }
            '>' if i + 1 < chars.len() && chars[i + 1] == '>' => {
                out.push(Tok::SimClose);
                i += 2;
            }
            '<' => {
                out.push(Tok::ChordOpen);
                i += 1;
            }
            '>' => {
                out.push(Tok::ChordClose);
                i += 1;
            }
            '|' => {
                out.push(Tok::Bar);
                i += 1;
            }
            '"' => {
                let mut j = i + 1;
                let mut s = String::new();
                while j < chars.len() && chars[j] != '"' {
                    if chars[j] == '\\' && j + 1 < chars.len() && matches!(chars[j + 1], '"' | '\\') {
                        j += 1;
                    }
                    s.push(chars[j]);
                    j += 1;
                }
                out.push(Tok::Str(s));
                i = j + 1;
            }
            '\\' => {
                let mut j = i + 1;
                let mut s = String::new();
                while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '.' && s.is_empty()) {
                    s.push(chars[j]);
                    j += 1;
                }
                if s.is_empty() && j < chars.len() {
                    s.push(chars[j]);
                    j += 1;
                }
                out.push(Tok::Cmd(s));
                i = j;
            }
            '#' => {
                // scheme expression: skip a balanced (...) or a single token
                let mut j = i + 1;
                if j < chars.len() && chars[j] == '\'' {
                    j += 1;
                }
                if j < chars.len() && chars[j] == '(' {
                    let mut depth = 0;
                    let mut quoted = false;
                    while j < chars.len() {
                        if quoted {
                            if chars[j] == '\\' && j + 1 < chars.len() {
                                j += 1;
                            } else if chars[j] == '"' {
                                quoted = false;
                            }
                        } else if chars[j] == '"' {
                            quoted = true;
                        } else if chars[j] == '(' {
                            depth += 1;
                        } else if chars[j] == ')' {
                            depth -= 1;
                            if depth == 0 {
                                j += 1;
                                break;
                            }
                        }
                        j += 1;
                    }
                } else {
                    while j < chars.len() && !chars[j].is_whitespace() && chars[j] != '}' {
                        j += 1;
                    }
                }
                let s: String = chars[i..j].iter().collect();
                out.push(Tok::Word(s));
                i = j;
            }
            c if c.is_alphanumeric()
                || c == '\''
                || c == ','
                || c == '.'
                || c == '~'
                || c == '*'
                || c == '/'
                || c == '-'
                || c == '_'
                || c == '('
                || c == ')'
                || c == '^'
                || c == '!'
                || c == ':'
                || c == '=' =>
            {
                let mut j = i;
                let mut s = String::new();
                while j < chars.len() {
                    let d = chars[j];
                    if d.is_alphanumeric()
                        || matches!(
                            d,
                            '\'' | ',' | '.' | '~' | '*' | '/' | '-' | '_' | '(' | ')' | '^' | '!' | ':' | '='
                        )
                    {
                        s.push(d);
                        j += 1;
                    } else {
                        break;
                    }
                }
                out.push(Tok::Word(s));
                i = j;
            }
            other => {
                out.push(Tok::Other(other));
                i += 1;
            }
        }
    }
    out
}

struct LyNote {
    pitches: Vec<(Pitch, bool, i32)>,
    rest: bool,
    visible: bool,
    measure_rest: bool,
    /// Length in quarter notes as a rational (num, den).
    len: (u64, u64),
    tuplet: Option<(u32, u32)>,
    /// Written duration of a grace note, which takes no time.
    grace: Option<(u64, u64)>,
    articulations: Vec<String>,
    arpeggio: bool,
}

struct LyVoice {
    notes: Vec<LyNote>,
    /// (note index, key, time, partial, repeat cmd)
    events: Vec<(usize, String)>,
    /// Directions and the index of the note at whose start they occur.
    directions: Vec<(usize, Direction)>,
    tempos: Vec<(usize, TempoMark)>,
}

impl LyVoice {
    fn add_direction(&mut self, index: usize, kind: &str, value: &str, placement: Option<String>) {
        self.directions.push((index, Direction { offset: 0, kind: kind.into(), value: value.into(), placement }));
    }
}

fn parse_dur(s: &str) -> Option<((u64, u64), usize)> {
    // returns length in quarters and characters consumed
    let chars: Vec<char> = s.chars().collect();
    let mut j = 0;
    let mut num = String::new();
    while j < chars.len() && chars[j].is_ascii_digit() {
        num.push(chars[j]);
        j += 1;
    }
    if num.is_empty() {
        return None;
    }
    let d: u64 = num.parse().ok()?;
    if d == 0 {
        return None;
    }
    // quarters = 4/d
    let mut n = 4u64;
    let mut den = d;
    let mut dots = 0;
    while j < chars.len() && chars[j] == '.' {
        dots += 1;
        j += 1;
    }
    if dots > 0 {
        n *= (1 << (dots + 1)) - 1;
        den *= 1 << dots;
    }
    // *a/b scaling
    if j < chars.len() && chars[j] == '*' {
        j += 1;
        let mut a = String::new();
        while j < chars.len() && chars[j].is_ascii_digit() {
            a.push(chars[j]);
            j += 1;
        }
        let mut b = String::from("1");
        if j < chars.len() && chars[j] == '/' {
            j += 1;
            b.clear();
            while j < chars.len() && chars[j].is_ascii_digit() {
                b.push(chars[j]);
                j += 1;
            }
        }
        n *= a.parse::<u64>().unwrap_or(1);
        den *= b.parse::<u64>().unwrap_or(1);
    }
    let g = crate::pitch::gcd(n, den);
    Some(((n / g, den / g), j))
}

fn parse_ly_pitch(w: &str) -> Option<(Pitch, usize)> {
    let chars: Vec<char> = w.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let step = chars[0].to_ascii_uppercase();
    if !('A'..='G').contains(&step) || !chars[0].is_ascii_lowercase() {
        return None;
    }
    let rest: String = chars[1..].iter().collect();
    let (alter, used) = if rest.starts_with("isis") {
        (2, 4)
    } else if rest.starts_with("eses") {
        (-2, 4)
    } else if rest.starts_with("is") {
        (1, 2)
    } else if rest.starts_with("es") {
        (-1, 2)
    } else if rest.starts_with('s') && (step == 'E' || step == 'A') {
        (-1, 1)
    } else {
        (0, 0)
    };
    let mut j = 1 + used;
    let mut octave = 3i8;
    while j < chars.len() && (chars[j] == '\'' || chars[j] == ',') {
        octave += if chars[j] == '\'' { 1 } else { -1 };
        j += 1;
    }
    Some((Pitch { step, alter, octave }, j))
}

/// Read LilyPond source written by [`write`] (and simple hand-written files in absolute mode).
pub fn read(src: &str) -> Result<Score> {
    let toks = tokenize(src);
    let mut title = None;
    let mut composer = None;
    // header
    for (i, t) in toks.iter().enumerate() {
        if let Tok::Word(w) = t {
            if (w == "title" || w == "composer") && matches!(toks.get(i + 1), Some(Tok::Word(x)) if x == "=") {
                if let Some(Tok::Str(s)) = toks.get(i + 2) {
                    if w == "title" {
                        title = Some(s.clone());
                    } else {
                        composer = Some(s.clone());
                    }
                }
            }
        }
    }
    if toks.iter().any(|t| matches!(t, Tok::Cmd(c) if c == "relative")) {
        return Err(Error::unsupported(
            "LilyPond \\relative mode is not supported by the reader; write absolute pitches",
        ));
    }
    // staves: \new Staff / DrumStaff, voices: \new Voice / DrumVoice
    struct StaffIn {
        drums: bool,
        name: String,
        voices: Vec<LyVoice>,
        group: usize,
    }
    let mut staves: Vec<StaffIn> = Vec::new();
    let mut i = 0;
    let mut group = 0usize;
    let mut in_piano = false;
    while i < toks.len() {
        match &toks[i] {
            Tok::Cmd(c) if c == "new" => {
                let kind = match toks.get(i + 1) {
                    Some(Tok::Word(w)) => w.clone(),
                    _ => String::new(),
                };
                match kind.as_str() {
                    "PianoStaff" | "GrandStaff" => {
                        in_piano = true;
                        group += 1;
                        i += 2;
                        continue;
                    }
                    "Staff" | "DrumStaff" => {
                        let mut name = String::new();
                        let mut j = i + 2;
                        // optional = "id"
                        if matches!(toks.get(j), Some(Tok::Word(w)) if w == "=") {
                            j += 2;
                        }
                        // optional \with { instrumentName = "..." }
                        if matches!(toks.get(j), Some(Tok::Cmd(c)) if c == "with") {
                            j += 1;
                            let mut depth = 0;
                            while j < toks.len() {
                                match &toks[j] {
                                    Tok::Open => depth += 1,
                                    Tok::Close => {
                                        depth -= 1;
                                        if depth == 0 {
                                            j += 1;
                                            break;
                                        }
                                    }
                                    Tok::Word(w) if w == "instrumentName" => {
                                        if let Some(Tok::Str(s)) = toks.get(j + 2) {
                                            name = s.clone();
                                        }
                                    }
                                    _ => {}
                                }
                                j += 1;
                            }
                        }
                        if matches!(toks.get(j), Some(Tok::Cmd(c)) if c == "drummode") {
                            j += 1;
                        }
                        if !in_piano {
                            group += 1;
                        }
                        staves.push(StaffIn { drums: kind == "DrumStaff", name, voices: Vec::new(), group });
                        if toks.get(j) == Some(&Tok::Open) {
                            // music directly in the staff (a single voice)
                            let (v, end) = parse_music(&toks, j)?;
                            staves.last_mut().unwrap().voices.push(v);
                            i = end;
                        } else {
                            i = j;
                        }
                        continue;
                    }
                    "Voice" | "DrumVoice" => {
                        // find the music block
                        let mut j = i + 2;
                        while j < toks.len() && toks[j] != Tok::Open {
                            j += 1;
                        }
                        let (v, end) = parse_music(&toks, j)?;
                        if staves.is_empty() {
                            group += 1;
                            staves.push(StaffIn {
                                drums: kind == "DrumVoice",
                                name: String::new(),
                                voices: Vec::new(),
                                group,
                            });
                        }
                        staves.last_mut().unwrap().voices.push(v);
                        i = end;
                        continue;
                    }
                    "ChordNames" | "Lyrics" | "FretBoards" => {
                        // skip the block
                        let mut j = i + 2;
                        while j < toks.len() && toks[j] != Tok::Open {
                            j += 1;
                        }
                        let mut depth = 0;
                        while j < toks.len() {
                            match toks[j] {
                                Tok::Open => depth += 1,
                                Tok::Close => {
                                    depth -= 1;
                                    if depth == 0 {
                                        break;
                                    }
                                }
                                _ => {}
                            }
                            j += 1;
                        }
                        i = j + 1;
                        continue;
                    }
                    _ => {}
                }
                i += 1;
            }
            Tok::SimClose => {
                if in_piano && staves.last().map(|s| s.group) == Some(group) {
                    // closing a staff or the piano staff; heuristically end piano when two staves seen
                    let n = staves.iter().filter(|s| s.group == group).count();
                    if n >= 2 {
                        in_piano = false;
                    }
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    // a bare music block { ... } with no \new Staff
    if staves.is_empty() {
        if let Some(j) = toks.iter().position(|t| *t == Tok::Open) {
            let start = toks
                .iter()
                .enumerate()
                .skip(j)
                .find(|(_, t)| matches!(t, Tok::Word(w) if parse_ly_pitch(w).is_some() || w.starts_with('r')))
                .map(|_| j);
            if let Some(j) = start {
                let (v, _) = parse_music(&toks, j)?;
                staves.push(StaffIn { drums: false, name: String::new(), voices: vec![v], group: 1 });
            }
        }
    }
    if staves.is_empty() {
        return Err(Error::input("no LilyPond music found"));
    }
    // rational → divisions
    let mut den = 4u64;
    for s in &staves {
        for v in &s.voices {
            for n in &v.notes {
                if n.grace.is_none() {
                    den = lcm(den, n.len.1);
                }
            }
        }
    }
    let div = den as u32;
    let mut score = Score { title, composer, divisions: div, ..Score::default() };
    let mut groups: Vec<usize> = staves.iter().map(|s| s.group).collect();
    groups.dedup();
    for (pi, g) in groups.iter().enumerate() {
        let members: Vec<&StaffIn> = staves.iter().filter(|s| s.group == *g).collect();
        let drums = members.iter().any(|s| s.drums);
        let mut part = Part {
            id: format!("P{}", pi + 1),
            name: members.iter().map(|s| s.name.clone()).find(|n| !n.is_empty()).unwrap_or_else(|| {
                if drums {
                    "Drums".into()
                } else {
                    format!("Part {}", pi + 1)
                }
            }),
            abbreviation: None,
            program: if drums { None } else { Some(0) },
            channel: if drums { Some(10) } else { None },
            percussion: drums,
            staves: Vec::new(),
        };
        for (si, st) in members.iter().enumerate() {
            part.staves.push(build_staff(st.voices.as_slice(), div, si as u32 + 1, drums));
        }
        // Tempo marks belong to the first staff, as in MusicXML.
        if part.staves.len() > 1 {
            let (first, rest) = part.staves.split_at_mut(1);
            for st in rest {
                for (mi, m) in st.measures.iter_mut().enumerate() {
                    let tempos = std::mem::take(&mut m.tempo);
                    if let Some(target) = first[0].measures.get_mut(mi) {
                        for t in tempos {
                            if !target.tempo.contains(&t) {
                                target.tempo.push(t);
                            }
                        }
                        target.tempo.sort_by_key(|t| t.offset);
                    }
                }
            }
        }
        score.parts.push(part);
    }
    Ok(score)
}

fn build_staff(voices: &[LyVoice], div: u32, number: u32, drums: bool) -> Staff {
    // meta from the first voice
    let mut time = TimeSig::new(4, 4);
    let mut key = KeySig::major(0);
    let mut clef = if drums { Clef::percussion() } else { Clef::treble() };
    let mut partial: Option<u64> = None;
    let mut meta_at: Vec<(usize, String)> = Vec::new();
    if let Some(v) = voices.first() {
        meta_at = v.events.clone();
    }
    for (idx, m) in &meta_at {
        if *idx > 0 {
            continue;
        }
        if let Some(t) = m.strip_prefix("time ") {
            if let Some((a, b)) = t.split_once('/') {
                time = TimeSig::new(a.parse().unwrap_or(4), b.parse().unwrap_or(4));
            }
        } else if let Some(k) = m.strip_prefix("key ") {
            if let Some(kk) = crate::pitch::parse_key(k) {
                key = kk;
            }
        } else if let Some(c) = m.strip_prefix("clef ") {
            clef = match c {
                "bass" => Clef::bass(),
                "alto" => Clef { sign: "C".into(), line: 3, octave_change: 0 },
                _ => Clef::treble(),
            };
        } else if let Some(p) = m.strip_prefix("partialq ") {
            if let Some((a, b)) = p.split_once('/') {
                let (a, b): (u64, u64) = (a.parse().unwrap_or(1), b.parse().unwrap_or(1));
                partial = Some(a * div as u64 / b.max(1));
            }
        }
    }
    let mlen = time.measure_divisions(div) as u64;
    let mut measures: Vec<Measure> = Vec::new();
    for (vi, v) in voices.iter().enumerate() {
        let mut mi = 0usize;
        let mut pos = 0u64;
        let cap = |mi: usize| -> u64 {
            if mi == 0 {
                partial.unwrap_or(mlen)
            } else {
                mlen
            }
        };
        let mut cur: Vec<Event> = Vec::new();
        let flush = |mi: usize, cur: &mut Vec<Event>, measures: &mut Vec<Measure>| {
            while measures.len() <= mi {
                let n = measures.len();
                measures.push(Measure {
                    number: if partial.is_some() { n as u32 } else { n as u32 + 1 },
                    implicit: n == 0 && partial.is_some(),
                    ..Measure::default()
                });
            }
            if cur.iter().all(|e| e.is_rest() && !e.visible) && vi > 0 {
                cur.clear();
                return;
            }
            measures[mi].voices.push(Voice { number: vi as u32 + 1, events: std::mem::take(cur) });
        };
        for (ni, n) in v.notes.iter().enumerate() {
            let _ = ni;
            let mut d = if n.grace.is_some() { 0 } else { n.len.0 * div as u64 / n.len.1 };
            let mut first = true;
            while d > 0 || (n.grace.is_some() && first) {
                let room = cap(mi) - pos;
                let take = d.min(room);
                let mut ev = if n.rest {
                    let mut e = Event::rest(take as u32);
                    e.visible = n.visible;
                    e.measure_rest = n.measure_rest && take == cap(mi);
                    e
                } else {
                    let notes = n
                        .pitches
                        .iter()
                        .map(|(p, tie, dk)| {
                            let mut nt = Note::new(*p);
                            if drums {
                                nt.midi = *dk;
                                nt.unpitched = true;
                                let sp = crate::drums::spec(*dk as u8);
                                nt.pitch = crate::drums::display_pitch(sp.key);
                                nt.notehead = sp.notehead.map(|h| h.to_string());
                                nt.instrument = Some(sp.name.to_string());
                            }
                            nt.tie_start = *tie || take < d;
                            nt.tie_stop = !first;
                            nt
                        })
                        .collect();
                    Event::notes(take as u32, notes)
                };
                if first {
                    ev.articulations = n.articulations.clone();
                    ev.arpeggio = n.arpeggio;
                }
                if let Some(written) = n.grace {
                    ev.grace = true;
                    let (t, dots) = grace_type(written);
                    ev.note_type = Some(t.into());
                    ev.dots = dots;
                }
                if let Some((a, b)) = n.tuplet {
                    ev.tuplet = Some(Tuplet { actual: a, normal: b, start: false, stop: false });
                }
                cur.push(ev);
                pos += take;
                d -= take;
                first = false;
                if pos == cap(mi) {
                    flush(mi, &mut cur, &mut measures);
                    mi += 1;
                    pos = 0;
                }
            }
        }
        if !cur.is_empty() {
            flush(mi, &mut cur, &mut measures);
        }
    }
    // tie_stop from previous ties (across events)
    for m in measures.iter_mut() {
        for v in m.voices.iter_mut() {
            let n = v.events.len();
            for i in 0..n {
                if let Some(t) = v.events[i].tuplet {
                    let prev = i > 0 && v.events[i - 1].tuplet.is_some();
                    let next = i + 1 < n && v.events[i + 1].tuplet.is_some();
                    v.events[i].tuplet = Some(Tuplet { start: !prev, stop: !next, ..t });
                }
            }
        }
    }
    let mut open: Vec<i32> = Vec::new();
    for m in measures.iter_mut() {
        if let Some(v) = m.voices.first_mut() {
            for e in v.events.iter_mut() {
                for nt in e.notes.iter_mut() {
                    if open.contains(&nt.midi) {
                        nt.tie_stop = true;
                    }
                }
                if !e.is_rest() {
                    open = e.notes.iter().filter(|n| n.tie_start).map(|n| n.midi).collect();
                } else {
                    open.clear();
                }
            }
        }
    }
    // repeat commands and barlines from the first voice: (note index, command)
    if let Some(v) = voices.first() {
        let mut starts: Vec<u64> = Vec::new();
        let mut acc = 0u64;
        for n in &v.notes {
            starts.push(acc);
            if n.grace.is_none() {
                acc += n.len.0 * div as u64 / n.len.1;
            }
        }
        starts.push(acc);
        let measure_of = |pos: u64| -> usize {
            let p0 = partial.unwrap_or(mlen);
            if pos < p0 {
                0
            } else {
                1 + ((pos - p0) / mlen) as usize
            }
        };
        let mut open_end: Option<String> = None;
        for (idx, cmd) in &v.events {
            let pos = starts.get(*idx).copied().unwrap_or(acc);
            // commands after the last note of a measure apply to that measure
            let mi_next = measure_of(pos).min(measures.len().saturating_sub(1));
            let mi_prev = if pos > 0 { measure_of(pos - 1).min(measures.len().saturating_sub(1)) } else { 0 };
            if cmd == "start-repeat" {
                measures[mi_next].repeat_start = true;
            } else if cmd == "end-repeat" {
                measures[mi_prev].repeat_end = Some(2);
            } else if let Some(num) = cmd.strip_prefix("volta ") {
                if num == "#f" {
                    let has_rep = measures[mi_prev].repeat_end.is_some();
                    if let Some(e) = measures[mi_prev].ending.as_mut() {
                        let ty = if has_rep { "stop" } else { "discontinue" };
                        e.kind = if e.kind == "start" { format!("start-{ty}") } else { ty.to_string() };
                    }
                    open_end = None;
                } else {
                    open_end = Some(num.to_string());
                    measures[mi_next].ending = Some(Ending { number: num.to_string(), kind: "start".into() });
                }
            } else if let Some(b) = cmd.strip_prefix("bar ") {
                if b == "|." {
                    measures[mi_prev].barline = Some("light-heavy".into());
                } else if b == "||" {
                    measures[mi_prev].barline = Some("light-light".into());
                }
            }
            let _ = &open_end;
        }
        // fix end-repeat kinds set before the repeat flag was known
        for m in measures.iter_mut() {
            if let (Some(e), Some(_)) = (m.ending.as_mut(), m.repeat_end) {
                if e.kind == "discontinue" {
                    e.kind = "stop".into();
                } else if e.kind == "start-discontinue" {
                    e.kind = "start-stop".into();
                }
            }
        }
        // middle measures of multi-measure endings
        let mut open: Option<String> = None;
        for m in measures.iter_mut() {
            match &m.ending {
                Some(e) if e.starts() && !e.stops() => open = Some(e.number.clone()),
                Some(e) if e.stops() => open = None,
                None => {
                    if let Some(n) = &open {
                        m.ending = Some(Ending { number: n.clone(), kind: "continue".into() });
                    }
                }
                _ => {}
            }
        }
        // time/key changes after the first measure
        let mut last_t = time;
        let mut last_k = key;
        for (idx, cmd) in &v.events {
            if *idx == 0 {
                continue;
            }
            let pos = starts.get(*idx).copied().unwrap_or(acc);
            let mi = measure_of(pos).min(measures.len().saturating_sub(1));
            if let Some(t) = cmd.strip_prefix("time ") {
                if let Some((a, b)) = t.split_once('/') {
                    let ts = TimeSig::new(a.parse().unwrap_or(4), b.parse().unwrap_or(4));
                    if ts != last_t {
                        measures[mi].time = Some(ts);
                        last_t = ts;
                    }
                }
            } else if let Some(k) = cmd.strip_prefix("key ") {
                if let Some(kk) = crate::pitch::parse_key(k) {
                    if kk != last_k {
                        measures[mi].key = Some(kk);
                        last_k = kk;
                    }
                }
            }
        }
    }
    if !measures.is_empty() {
        for (vi, v) in voices.iter().enumerate() {
            let starts = note_starts(v, div);
            for (idx, d) in &v.directions {
                let pos = starts.get(*idx).copied().unwrap_or(*starts.last().unwrap());
                let (mi, offset) = measure_offset(pos, partial, mlen, measures.len());
                let m = &mut measures[mi];
                if d.kind == "dynamic" && d.placement.is_none() && pos < *starts.last().unwrap() {
                    // Prefer the voice carrying the dynamic, then look for another visible event.
                    let mut order: Vec<usize> = (0..m.voices.len()).collect();
                    order.sort_by_key(|&k| m.voices[k].number != vi as u32 + 1);
                    let mut placed = false;
                    'voices: for k in order {
                        let mut at = 0u32;
                        for e in &mut m.voices[k].events {
                            if at == offset && e.visible && e.dynamic.is_none() && !e.grace {
                                e.dynamic = Some(d.value.clone());
                                placed = true;
                                break 'voices;
                            }
                            at += e.duration;
                            if at > offset {
                                break;
                            }
                        }
                    }
                    if placed {
                        continue;
                    }
                }
                m.directions.push(Direction { offset, ..d.clone() });
            }
        }
        for m in &mut measures {
            m.directions.sort_by_key(|d| d.offset);
        }
    }
    for m in measures.iter_mut() {
        if m.voices.is_empty() {
            let mut r = Event::rest(mlen as u32);
            r.measure_rest = true;
            m.voices.push(Voice { number: 1, events: vec![r] });
        }
        // renumber voices densely
        for (i, v) in m.voices.iter_mut().enumerate() {
            v.number = i as u32 + 1;
        }
    }
    if let Some(m0) = measures.first_mut() {
        m0.time = Some(time);
        if !drums {
            m0.key = Some(key);
        }
        m0.clef = Some(clef);
    }
    if !measures.is_empty() {
        for v in voices {
            let starts = note_starts(v, div);
            for (idx, t) in &v.tempos {
                let pos = starts.get(*idx).copied().unwrap_or(*starts.last().unwrap());
                let (mi, offset) = measure_offset(pos, partial, mlen, measures.len());
                let mark = TempoMark { offset, ..t.clone() };
                if !measures[mi].tempo.contains(&mark) {
                    measures[mi].tempo.push(mark);
                }
            }
        }
        for m in &mut measures {
            m.tempo.sort_by_key(|t| t.offset);
        }
    }
    Staff { number, measures }
}

/// Start of every note in a voice, followed by the end of the voice.
fn note_starts(v: &LyVoice, div: u32) -> Vec<u64> {
    let mut starts = Vec::with_capacity(v.notes.len() + 1);
    let mut acc = 0u64;
    for n in &v.notes {
        starts.push(acc);
        if n.grace.is_none() {
            acc += n.len.0 * div as u64 / n.len.1;
        }
    }
    starts.push(acc);
    starts
}

/// Measure and offset of an absolute position; the end of the piece belongs to the last measure.
fn measure_offset(pos: u64, partial: Option<u64>, mlen: u64, count: usize) -> (usize, u32) {
    let p0 = partial.unwrap_or(mlen);
    let mi = if pos < p0 { 0 } else { 1 + ((pos - p0) / mlen) as usize };
    let mi = mi.min(count - 1);
    let start = if mi == 0 { 0 } else { p0 + (mi as u64 - 1) * mlen };
    (mi, pos.saturating_sub(start) as u32)
}

fn parse_music(toks: &[Tok], start: usize) -> Result<(LyVoice, usize)> {
    let mut v = LyVoice { notes: Vec::new(), events: Vec::new(), directions: Vec::new(), tempos: Vec::new() };
    let mut i = start;
    let mut depth = 0i32;
    let mut last_len = (1u64, 1u64);
    let mut tuplets: Vec<(u32, u32, i32)> = Vec::new();
    let mut grace_until = 0usize;
    let mut empty_chord = false;
    let mut hairpin = false;
    let mut delayed: Vec<Direction> = Vec::new();
    let mut delayed_after: Option<usize> = None;
    while i <= toks.len() {
        if !delayed.is_empty() && delayed_after.is_none() {
            delayed_after = Some(v.notes.len());
        }
        // Delayed annotations occur at the end of the event they precede.
        if let Some(before) = delayed_after {
            if v.notes.len() > before && v.notes.last().map(|n| n.grace.is_none()).unwrap_or(false) {
                let continues = match toks.get(i) {
                    Some(Tok::Cmd(c)) => !matches!(
                        c.as_str(),
                        "after"
                            | "tempo"
                            | "grace"
                            | "acciaccatura"
                            | "appoggiatura"
                            | "tuplet"
                            | "times"
                            | "bar"
                            | "set"
                            | "time"
                            | "key"
                            | "clef"
                    ),
                    Some(Tok::Str(_)) => direction_prefix(toks, i).is_some(),
                    Some(Tok::Word(w)) => w.starts_with(['^', '_', '-', '~', '#']),
                    _ => false,
                };
                if !continues {
                    flush_delayed(&mut v, &mut delayed, &mut hairpin);
                    delayed_after = None;
                }
            }
        }
        if i == toks.len() {
            break;
        }
        match &toks[i] {
            Tok::Open => {
                depth += 1;
                i += 1;
            }
            Tok::Close => {
                depth -= 1;
                if let Some(t) = tuplets.last() {
                    if t.2 == depth + 1 {
                        tuplets.pop();
                    }
                }
                i += 1;
                if depth <= 0 {
                    break;
                }
            }
            Tok::Cmd(c) => {
                let c = c.as_str();
                match c {
                    "time" => {
                        if let Some(Tok::Word(w)) = toks.get(i + 1) {
                            v.events.push((v.notes.len(), format!("time {w}")));
                        }
                        i += 2;
                    }
                    "key" => {
                        if let (Some(Tok::Word(w)), Some(Tok::Cmd(m))) = (toks.get(i + 1), toks.get(i + 2)) {
                            let (p, _) = parse_ly_pitch(w).unwrap_or((Pitch { step: 'C', alter: 0, octave: 3 }, 0));
                            let name = Spelled { step: p.step, alter: p.alter }.name();
                            v.events
                                .push((v.notes.len(), format!("key {name}{}", if m == "minor" { "m" } else { "" })));
                        }
                        i += 3;
                    }
                    "clef" => {
                        let w = match toks.get(i + 1) {
                            Some(Tok::Word(w)) | Some(Tok::Str(w)) => w.clone(),
                            _ => "treble".into(),
                        };
                        v.events.push((v.notes.len(), format!("clef {w}")));
                        i += 2;
                    }
                    "partial" => {
                        if let Some(Tok::Word(w)) = toks.get(i + 1) {
                            if let Some((len, _)) = parse_dur(w) {
                                // in divisions later: store as quarters*1000/den is lossy; use (num/den)*48
                                v.events.push((v.notes.len(), format!("partialq {}/{}", len.0, len.1)));
                            }
                        }
                        i += 2;
                    }
                    "tempo" => {
                        // \tempo ["text"] [4 = 120]
                        let (text, bpm, end) = parse_tempo(toks, i + 1);
                        match bpm {
                            Some(bpm) => v.tempos.push((v.notes.len(), TempoMark { offset: 0, bpm, text })),
                            None => {
                                if let Some(text) = text {
                                    v.add_direction(v.notes.len(), "words", &text, Some("above".into()));
                                }
                            }
                        }
                        i = end;
                    }
                    "grace" | "acciaccatura" | "appoggiatura" => {
                        grace_until = grace_until.max(grace_end(toks, i + 1));
                        i += 1;
                    }
                    "tuplet" | "times" => {
                        if let Some(Tok::Word(w)) = toks.get(i + 1) {
                            if let Some((a, b)) = w.split_once('/') {
                                let (a, b): (u32, u32) = (a.parse().unwrap_or(3), b.parse().unwrap_or(2));
                                let (a, b) = if c == "times" { (b, a) } else { (a, b) };
                                tuplets.push((a, b, depth + 1));
                            }
                        }
                        i += 2;
                    }
                    "set" => {
                        // \set Score.repeatCommands = #'(...)
                        let mut j = i + 1;
                        while j < toks.len() && j < i + 5 {
                            if let Tok::Word(w) = &toks[j] {
                                if w.starts_with("#'") {
                                    if w.contains("start-repeat") {
                                        v.events.push((v.notes.len(), "start-repeat".into()));
                                    } else if w.contains("end-repeat") {
                                        v.events.push((v.notes.len(), "end-repeat".into()));
                                    } else if w.contains("volta #f") {
                                        v.events.push((v.notes.len(), "volta #f".into()));
                                    }
                                    break;
                                }
                            }
                            if let Tok::Str(s) = &toks[j] {
                                v.events.push((v.notes.len(), format!("volta {s}")));
                                // skip the rest of the scheme list
                                j += 1;
                                break;
                            }
                            j += 1;
                        }
                        i = j + 1;
                    }
                    "bar" => {
                        if let Some(Tok::Str(s)) = toks.get(i + 1) {
                            v.events.push((v.notes.len(), format!("bar {s}")));
                        }
                        i += 2;
                    }
                    "voiceOne" | "voiceTwo" | "drummode" | "fermata" | "oneVoice" => {
                        if c == "fermata" {
                            if let Some(n) = v.notes.last_mut() {
                                n.articulations.push("fermata".into());
                            }
                        }
                        i += 1;
                    }
                    "arpeggio" => {
                        if let Some(n) = v.notes.last_mut() {
                            n.arpeggio = !n.rest;
                        }
                        i += 1;
                    }
                    "after" => {
                        // \after <duration> <annotation> <event>
                        let mut j = i + 2;
                        let mut annotation: Option<Direction> = None;
                        match toks.get(j) {
                            Some(Tok::Word(w)) if matches!(w.as_str(), "^" | "_" | "-") => {
                                let placement = if w == "_" { "below" } else { "above" };
                                match toks.get(j + 1) {
                                    Some(Tok::Str(text)) => {
                                        annotation = Some(Direction {
                                            offset: 0,
                                            kind: "words".into(),
                                            value: text.clone(),
                                            placement: Some(placement.into()),
                                        });
                                        j += 2;
                                    }
                                    Some(Tok::Cmd(c)) if c == "markup" => {
                                        let (text, end, dynamic) = parse_markup(toks, j + 2);
                                        annotation = Some(Direction {
                                            offset: 0,
                                            kind: if dynamic { "dynamic" } else { "words" }.into(),
                                            value: text,
                                            placement: Some(placement.into()),
                                        });
                                        j = end;
                                    }
                                    Some(Tok::Cmd(c)) if crate::musicxml::DYNAMICS.contains(&c.as_str()) => {
                                        annotation = Some(Direction {
                                            offset: 0,
                                            kind: "dynamic".into(),
                                            value: c.clone(),
                                            placement: (w == "^").then(|| "above".into()),
                                        });
                                        j += 2;
                                    }
                                    Some(Tok::Word(s)) if s.starts_with("#(make-dynamic-script") => {
                                        if let Some(d) = s.split('"').nth(1) {
                                            annotation = Some(Direction {
                                                offset: 0,
                                                kind: "dynamic".into(),
                                                value: d.into(),
                                                placement: (w == "^").then(|| "above".into()),
                                            });
                                        }
                                        j += 2;
                                    }
                                    _ => {}
                                }
                            }
                            Some(Tok::Cmd(c)) if crate::musicxml::DYNAMICS.contains(&c.as_str()) => {
                                annotation = Some(Direction {
                                    offset: 0,
                                    kind: "dynamic".into(),
                                    value: c.clone(),
                                    placement: None,
                                });
                                j += 1;
                            }
                            _ => {}
                        }
                        if let Some(a) = annotation {
                            delayed.push(a);
                            i = j;
                        } else {
                            i += 1;
                        }
                    }
                    "sustainOn" | "sustainOff" | "<" | ">" | "!" | "cr" | "decr" | "endcr" | "enddecr" => {
                        let at = if empty_chord { Some(v.notes.len()) } else { v.notes.len().checked_sub(1) };
                        if let Some(at) = at {
                            match c {
                                "sustainOn" => {
                                    // Only adjacent commands form a pedal change.
                                    let adjacent = i > 0 && matches!(&toks[i - 1], Tok::Cmd(p) if p == "sustainOff");
                                    let change = matches!(
                                        v.directions.last(),
                                        Some((prev, d)) if *prev == at && d.kind == "pedal" && d.value == "stop"
                                    );
                                    if change && adjacent {
                                        v.directions.last_mut().unwrap().1.value = "change".into();
                                    } else {
                                        v.add_direction(at, "pedal", "start", None);
                                    }
                                }
                                "sustainOff" => v.add_direction(at, "pedal", "stop", None),
                                "<" | "cr" | ">" | "decr" => {
                                    let value = if matches!(c, "<" | "cr") { "crescendo" } else { "diminuendo" };
                                    v.add_direction(at, "wedge", value, None);
                                    hairpin = true;
                                }
                                _ => {
                                    let duplicate = v
                                        .directions
                                        .iter()
                                        .rev()
                                        .take_while(|(prev, _)| *prev == at)
                                        .find(|(_, d)| d.kind == "wedge")
                                        .map(|(_, d)| is_hairpin_stop(d))
                                        .unwrap_or(false);
                                    if hairpin || !duplicate {
                                        v.add_direction(at, "wedge", "stop", None);
                                    }
                                    hairpin = false;
                                }
                            }
                        }
                        i += 1;
                    }
                    d if crate::musicxml::DYNAMICS.contains(&d) => {
                        let at = if empty_chord { Some(v.notes.len()) } else { v.notes.len().checked_sub(1) };
                        if let Some(at) = at {
                            if hairpin {
                                v.add_direction(at, "wedge", "stop", None);
                                hairpin = false;
                            }
                            let placement = direction_prefix(toks, i).filter(|p| p == "above");
                            v.add_direction(at, "dynamic", d, placement);
                        }
                        i += 1;
                    }
                    "markup" | "markuplist" => {
                        let (text, end, dynamic) = parse_markup(toks, i + 1);
                        let at = if empty_chord { Some(v.notes.len()) } else { v.notes.len().checked_sub(1) };
                        if let (Some(at), Some(prefix)) = (at, direction_prefix(toks, i)) {
                            if dynamic {
                                if hairpin {
                                    v.add_direction(at, "wedge", "stop", None);
                                    hairpin = false;
                                }
                                let placement = (prefix == "above").then_some(prefix);
                                v.add_direction(at, "dynamic", &text, placement);
                            } else {
                                let placement = if prefix == "below" { "below" } else { "above" };
                                v.add_direction(at, "words", &text, Some(placement.into()));
                            }
                        }
                        i = end;
                    }
                    _ => i += 1,
                }
            }
            Tok::Str(text) if direction_prefix(toks, i).is_some() => {
                let at = if empty_chord { Some(v.notes.len()) } else { v.notes.len().checked_sub(1) };
                if let Some(at) = at {
                    let placement =
                        if direction_prefix(toks, i).as_deref() == Some("below") { "below" } else { "above" };
                    v.add_direction(at, "words", text, Some(placement.into()));
                }
                i += 1;
            }
            Tok::Word(w) if w.starts_with("#(make-dynamic-script") => {
                let at = if empty_chord { Some(v.notes.len()) } else { v.notes.len().checked_sub(1) };
                if let (Some(at), Some(d)) = (at, w.split('"').nth(1)) {
                    if hairpin {
                        v.add_direction(at, "wedge", "stop", None);
                        hairpin = false;
                    }
                    let placement = direction_prefix(toks, i).filter(|p| p == "above");
                    v.add_direction(at, "dynamic", d, placement);
                }
                i += 1;
            }
            Tok::ChordOpen
                if toks.get(i + 1) == Some(&Tok::ChordClose)
                    && !matches!(toks.get(i + 2), Some(Tok::Word(w)) if parse_dur(w).is_some()) =>
            {
                // An empty chord carries directions without taking time.
                empty_chord = true;
                i += 2;
            }
            Tok::ChordOpen => {
                let mut j = i + 1;
                let mut ps = Vec::new();
                while j < toks.len() && toks[j] != Tok::ChordClose {
                    if let Tok::Word(w) = &toks[j] {
                        let tie = w.ends_with('~');
                        let w2 = w.trim_end_matches('~');
                        if let Some((p, _)) = parse_ly_pitch(w2) {
                            ps.push((p, tie, p.midi()));
                        } else if let Some(k) = drum_key(w2) {
                            ps.push((crate::drums::display_pitch(k as u8), tie, k));
                        }
                    }
                    j += 1;
                }
                j += 1;
                let mut len = last_len;
                let mut arts = Vec::new();
                let mut all_tie = false;
                if let Some(Tok::Word(w)) = toks.get(j) {
                    if let Some((l, used)) = parse_dur(w) {
                        len = l;
                        let rest = &w[used..];
                        all_tie = rest.contains('~');
                        arts = parse_arts(rest);
                        j += 1;
                    } else if w.starts_with('~') || w.starts_with('-') {
                        all_tie = w.contains('~');
                        arts = parse_arts(w);
                        j += 1;
                    }
                }
                if all_tie {
                    for p in ps.iter_mut() {
                        p.1 = true;
                    }
                }
                last_len = len;
                let tup = tuplets.last().map(|t| (t.0, t.1));
                let grace = (i < grace_until).then_some(len);
                let len = match tup {
                    Some((a, b)) => mulq(len, b as u64, a as u64),
                    None => len,
                };
                empty_chord = false;
                v.notes.push(LyNote {
                    pitches: ps,
                    rest: false,
                    visible: true,
                    measure_rest: false,
                    len,
                    tuplet: tup,
                    grace,
                    articulations: arts,
                    arpeggio: false,
                });
                i = j;
            }
            Tok::Word(w) => {
                let w = w.as_str();
                let tup = tuplets.last().map(|t| (t.0, t.1));
                if let Some(rest) = w.strip_prefix(['r', 's', 'R']) {
                    let first = w.chars().next().unwrap();
                    if rest.is_empty() || rest.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                        let (len, _) = parse_dur(rest).unwrap_or((last_len, 0));
                        last_len = len;
                        let l = match tup {
                            Some((a, b)) if first != 'R' => mulq(len, b as u64, a as u64),
                            _ => len,
                        };
                        empty_chord = false;
                        v.notes.push(LyNote {
                            pitches: vec![],
                            rest: true,
                            visible: first != 's',
                            measure_rest: first == 'R',
                            len: l,
                            tuplet: if first == 'R' { None } else { tup },
                            grace: (i < grace_until).then_some(len),
                            articulations: vec![],
                            arpeggio: false,
                        });
                        i += 1;
                        continue;
                    }
                }
                let (pitch, used, dk) = if let Some((p, used)) = parse_ly_pitch(w) {
                    (Some(p), used, p.midi())
                } else {
                    // drum names
                    let name: String = w.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
                    match drum_key(&name) {
                        Some(k) => (Some(crate::drums::display_pitch(k as u8)), name.len(), k),
                        None => (None, 0, 0),
                    }
                };
                if let Some(p) = pitch {
                    let rest = &w[used..];
                    let (len, used2) = parse_dur(rest).unwrap_or((last_len, 0));
                    last_len = len;
                    let after = &rest[used2..];
                    let tie = after.contains('~');
                    let arts = parse_arts(after);
                    let l = match tup {
                        Some((a, b)) => mulq(len, b as u64, a as u64),
                        None => len,
                    };
                    empty_chord = false;
                    v.notes.push(LyNote {
                        pitches: vec![(p, tie, dk)],
                        rest: false,
                        visible: true,
                        measure_rest: false,
                        len: l,
                        tuplet: tup,
                        grace: (i < grace_until).then_some(last_len),
                        articulations: arts,
                        arpeggio: false,
                    });
                } else if w.starts_with('~') {
                    if let Some(n) = v.notes.last_mut() {
                        for p in n.pitches.iter_mut() {
                            p.1 = true;
                        }
                    }
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    Ok((v, i))
}

/// Parse the arguments of a tempo command, stopping at the end of that command.
fn parse_tempo(toks: &[Tok], start: usize) -> (Option<String>, Option<f64>, usize) {
    let mut j = start;
    let mut text = None;
    match toks.get(j) {
        Some(Tok::Str(s)) => {
            text = Some(s.clone());
            j += 1;
        }
        Some(Tok::Cmd(c)) if c == "markup" => {
            let (t, end, _) = parse_markup(toks, j + 1);
            text = Some(t);
            j = end;
        }
        _ => {}
    }
    let unit = match toks.get(j) {
        Some(Tok::Word(w)) if w.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) => parse_dur(w),
        Some(Tok::Cmd(c)) if c == "breve" => Some(((8, 1), 0)),
        _ => None,
    };
    let Some(((n, d), used)) = unit else {
        return (text, None, j);
    };
    // The equals sign may be attached to the duration or to the metronome value.
    let attached = match toks.get(j) {
        Some(Tok::Word(w)) => w[used..].to_string(),
        _ => String::new(),
    };
    let mut k = j + 1;
    let value: Option<String>;
    if let Some(rest) = attached.strip_prefix('=') {
        if rest.is_empty() {
            value = match toks.get(k) {
                Some(Tok::Word(w)) => {
                    k += 1;
                    Some(w.clone())
                }
                _ => None,
            };
        } else {
            value = Some(rest.to_string());
        }
    } else if attached.is_empty() {
        match toks.get(k) {
            Some(Tok::Word(w)) if w == "=" => {
                k += 1;
                value = match toks.get(k) {
                    Some(Tok::Word(w)) => {
                        k += 1;
                        Some(w.clone())
                    }
                    _ => None,
                };
            }
            Some(Tok::Word(w)) if w.starts_with('=') => {
                k += 1;
                value = Some(w[1..].to_string());
            }
            _ => return (text, None, j),
        }
    } else {
        return (text, None, j);
    }
    let Some(value) = value else {
        return (text, None, k);
    };
    let (first, range) = match value.split_once('-') {
        Some((a, b)) => (a, Some(b)),
        None => (value.as_str(), None),
    };
    let bpm = first.parse::<f64>().ok().map(|b| b * n as f64 / d as f64);
    if range == Some("") {
        if matches!(toks.get(k), Some(Tok::Word(w)) if w.parse::<f64>().is_ok()) {
            k += 1;
        }
    } else if range.is_none() && matches!(toks.get(k), Some(Tok::Word(w)) if w == "-") {
        if matches!(toks.get(k + 1), Some(Tok::Word(w)) if w.parse::<f64>().is_ok()) {
            k += 2;
        }
    } else if range.is_none() {
        if let Some(Tok::Word(w)) = toks.get(k) {
            if w.strip_prefix('-').map(|r| r.parse::<f64>().is_ok()).unwrap_or(false) {
                k += 1;
            }
        }
    }
    (text, bpm, k)
}

fn flush_delayed(v: &mut LyVoice, delayed: &mut Vec<Direction>, hairpin: &mut bool) {
    let at = v.notes.len();
    for a in delayed.drain(..) {
        if a.kind == "dynamic" && *hairpin {
            v.add_direction(at, "wedge", "stop", None);
            *hairpin = false;
        }
        v.directions.push((at, a));
    }
}

/// Placement indicated by the prefix immediately before a post-event.
fn direction_prefix(toks: &[Tok], i: usize) -> Option<String> {
    let Some(Tok::Word(w)) = i.checked_sub(1).and_then(|j| toks.get(j)) else {
        return None;
    };
    if w.ends_with("-^") || w.ends_with("--") {
        return None;
    }
    match w.chars().last() {
        Some('^') => Some("above".into()),
        Some('-') => Some("neutral".into()),
        Some('_') => Some("below".into()),
        _ => None,
    }
}

/// Read a markup expression: its text, the index after it, and whether it is a dynamic.
fn parse_markup(toks: &[Tok], start: usize) -> (String, usize, bool) {
    let mut j = start;
    let mut dynamic = false;
    // Formatting commands precede the markup they modify.
    while let Some(Tok::Cmd(c)) = toks.get(j) {
        if c == "dynamic" {
            dynamic = true;
        }
        j += 1;
    }
    match toks.get(j) {
        Some(Tok::Open) => {
            let mut depth = 1;
            let mut parts: Vec<String> = Vec::new();
            let mut commands = 0;
            j += 1;
            while j < toks.len() && depth > 0 {
                match &toks[j] {
                    Tok::Open => depth += 1,
                    Tok::Close => depth -= 1,
                    Tok::Str(s) | Tok::Word(s) => parts.push(s.clone()),
                    Tok::Cmd(c) => {
                        commands += 1;
                        if c == "dynamic" && parts.is_empty() {
                            dynamic = true;
                        }
                    }
                    Tok::Bar => parts.push("|".into()),
                    _ => {}
                }
                j += 1;
            }
            let text = parts.join(" ");
            let dynamic = dynamic && commands == 1 && crate::musicxml::DYNAMICS.contains(&text.as_str());
            (text, j, dynamic)
        }
        Some(Tok::Str(s)) | Some(Tok::Word(s)) => {
            let dynamic = dynamic && crate::musicxml::DYNAMICS.contains(&s.as_str());
            (s.clone(), j + 1, dynamic)
        }
        _ => (String::new(), j, false),
    }
}

/// End of the music expression following a grace command.
fn grace_end(toks: &[Tok], start: usize) -> usize {
    match toks.get(start) {
        Some(Tok::Open) | Some(Tok::SimOpen) => {
            let mut depth = 0;
            for (j, t) in toks.iter().enumerate().skip(start) {
                match t {
                    Tok::Open | Tok::SimOpen => depth += 1,
                    Tok::Close | Tok::SimClose => {
                        depth -= 1;
                        if depth == 0 {
                            return j + 1;
                        }
                    }
                    _ => {}
                }
            }
            toks.len()
        }
        Some(Tok::ChordOpen) => toks
            .iter()
            .enumerate()
            .skip(start + 1)
            .find(|(_, t)| **t == Tok::ChordClose)
            .map(|(j, _)| j + 1)
            .unwrap_or(toks.len()),
        Some(Tok::Cmd(c)) if c == "tuplet" || c == "times" => grace_end(toks, start + 2),
        Some(Tok::Cmd(c)) if matches!(c.as_str(), "grace" | "acciaccatura" | "appoggiatura") => {
            grace_end(toks, start + 1)
        }
        Some(_) => start + 1,
        None => start,
    }
}

/// Written type and dots of a grace note's duration in quarter notes.
fn grace_type((n, d): (u64, u64)) -> (&'static str, u8) {
    if n == 8 * d {
        return ("breve", 0);
    }
    if let (Ok(n), Ok(d)) = (u32::try_from(n), u32::try_from(d)) {
        if let Some(t) = type_for(n, d, None) {
            return t;
        }
    }
    ("eighth", 0)
}

fn mulq(l: (u64, u64), n: u64, d: u64) -> (u64, u64) {
    let a = l.0 * n;
    let b = l.1 * d;
    let g = crate::pitch::gcd(a, b);
    (a / g, b / g)
}

fn parse_arts(s: &str) -> Vec<String> {
    let mut v = Vec::new();
    if s.contains("-.") {
        v.push("staccato".into());
    }
    if s.contains("--") {
        v.push("tenuto".into());
    }
    if s.contains("->") {
        v.push("accent".into());
    }
    if s.contains("-^") {
        v.push("marcato".into());
    }
    if s.contains("-!") {
        v.push("staccatissimo".into());
    }
    v
}

#[allow(dead_code)]
fn _types() -> usize {
    TYPES.len() + chords::QUALITIES.len()
}
