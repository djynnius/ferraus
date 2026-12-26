//! Notation marks in MusicXML and LilyPond.

mod common;
use common::*;
use ferraus_score::model::*;
use ferraus_score::{lily, musicxml};

fn events(s: &Score) -> Vec<&Event> {
    s.parts[0].staves[0].measures.iter().flat_map(|m| m.voices.iter()).flat_map(|v| v.events.iter()).collect()
}

#[test]
fn arpeggios_round_trip_and_convert_between_formats() {
    let mut s = score(KeySig::major(0), TimeSig::new(4, 4), false, &[&["C4+E4+G4:h", "r:q", "D4:q"], &["F4+A4+C5:w"]]);
    let evs = &mut s.parts[0].staves[0].measures[0].voices[0].events;
    evs[0].arpeggio = true;
    evs[0].articulations.push("accent".into());
    evs[0].dynamic = Some("f".into());
    evs[1].arpeggio = true;
    evs[2].arpeggio = true;
    s.parts[0].staves[0].measures[0]
        .voices
        .push(Voice { number: 2, events: vec![Event { arpeggio: true, ..ev("C3+G3:w") }] });

    let x = musicxml::write(&s);
    assert_eq!(x.matches("<arpeggiate/>").count(), 6, "{x}");
    let l = lily::write(&s);
    assert!(l.contains("<c' e' g'>2->\\arpeggio\\f"), "{l}");
    assert_eq!(l.matches("\\arpeggio").count(), 3, "{l}");

    let (sx, unsupported) = musicxml::read(&x).unwrap();
    assert!(unsupported.is_empty(), "{unsupported:?}");
    let sl = lily::read(&l).unwrap();
    let flags = |s: &Score| events(s).iter().map(|e| e.arpeggio).collect::<Vec<_>>();
    let expected = vec![true, false, true, true, false];
    assert_eq!(flags(&sx), expected);
    assert_eq!(flags(&sl), expected);
    assert_eq!(flags(&lily::read(&lily::write(&sx)).unwrap()), expected);
    assert_eq!(flags(&musicxml::read(&musicxml::write(&sl)).unwrap().0), expected);
    assert_eq!(musicxml::write(&sx), x);
}

#[test]
fn musicxml_arpeggio_on_one_chord_note_marks_the_chord() {
    let s = score(KeySig::major(0), TimeSig::new(4, 4), false, &[&["C4+E4+G4:w"]]);
    let x = musicxml::write(&s);
    let last = x.rfind("      </note>").unwrap();
    let x = format!("{}        <notations><arpeggiate direction=\"up\"/></notations>\n{}", &x[..last], &x[last..]);
    let (back, unsupported) = musicxml::read(&x).unwrap();
    assert!(unsupported.is_empty());
    assert!(events(&back)[0].arpeggio);
    assert_eq!(musicxml::write(&back).matches("<arpeggiate/>").count(), 3);
}

#[test]
fn lilypond_arpeggio_applies_to_the_start_of_a_split_note() {
    let s = lily::read("{ c'2 <e' g'>1\\arpeggio d'2 | }").unwrap();
    let evs = events(&s);
    assert_eq!(evs.iter().map(|e| e.arpeggio).collect::<Vec<_>>(), vec![false, true, false, false]);
    assert!(evs[2].notes[0].tie_stop);
}

#[test]
fn arpeggio_json_is_compatible_with_older_scores() {
    let mut e = ev("C4+E4:q");
    let old = serde_json::to_value(&e).unwrap();
    assert!(old.get("arpeggio").is_none());
    let back: Event = serde_json::from_value(old.clone()).unwrap();
    assert!(!back.arpeggio);
    assert_eq!(serde_json::to_value(&back).unwrap(), old);

    e.arpeggio = true;
    let j = serde_json::to_value(&e).unwrap();
    assert_eq!(j["arpeggio"], true);
    assert_eq!(serde_json::from_value::<Event>(j).unwrap(), e);
    assert_eq!(SCORE_JSON_VERSION, 1);
}

fn grace(spec: &str, ty: Option<&str>, dots: u8) -> Event {
    let mut e = ev(spec);
    e.duration = 0;
    e.grace = true;
    e.note_type = ty.map(str::to_string);
    e.dots = dots;
    e
}

fn grace_summary(s: &Score) -> Vec<(usize, String, u32, Option<String>, u8)> {
    let mut out = Vec::new();
    for (mi, m) in s.parts[0].staves[0].measures.iter().enumerate() {
        for e in &m.voices[0].events {
            if e.grace {
                let names = e.notes.iter().map(|n| n.pitch.name()).collect::<Vec<_>>().join("+");
                out.push((mi, names, e.duration, e.note_type.clone(), e.dots));
            }
        }
    }
    out
}

#[test]
fn lilypond_grace_notes_round_trip_without_taking_time() {
    let mut s = score(
        KeySig::major(0),
        TimeSig::new(3, 4),
        true,
        &[&["C4:q"], &["D4:e3", "E4:e3", "F4:e3", "G4:h"], &["A4:h."]],
    );
    let ms = &mut s.parts[0].staves[0].measures;
    ms[0].voices[0].events.insert(0, grace("B3:e", None, 0));
    ms[1].voices[0].events.insert(0, grace("C4:s", Some("16th"), 0));
    ms[1].voices[0].events.insert(1, grace("D4+F4:s", Some("16th"), 1));
    ms[2].voices[0].events.insert(0, grace("G4:q", Some("quarter"), 0));
    ms[1].repeat_start = true;
    ms[2].repeat_end = Some(2);

    let l = lily::write(&s);
    assert!(l.contains("\\grace { b8 } c'4"), "{l}");
    assert!(l.contains("\\grace { c'16 <d' f'>16. } \\tuplet 3/2 {"), "{l}");
    let back = lily::read(&l).unwrap();
    let expected = vec![
        (0, "B3".to_string(), 0, Some("eighth".to_string()), 0),
        (1, "C4".to_string(), 0, Some("16th".to_string()), 0),
        (1, "D4+F4".to_string(), 0, Some("16th".to_string()), 1),
        (2, "G4".to_string(), 0, Some("quarter".to_string()), 0),
    ];
    assert_eq!(grace_summary(&back), expected, "{l}");
    let ms = &back.parts[0].staves[0].measures;
    assert_eq!(ms.len(), 3);
    assert!(ms[0].implicit);
    assert!(ms[1].repeat_start);
    assert_eq!(ms[2].repeat_end, Some(2));
    assert!(ferraus_score::check::check(&back, &[]).ok);

    let (x, unsupported) = musicxml::read(&musicxml::write(&back)).unwrap();
    assert!(unsupported.is_empty());
    assert_eq!(grace_summary(&x), expected);
    assert_eq!(grace_summary(&lily::read(&lily::write(&x)).unwrap()), expected);
    if let Some(dir) = std::env::var_os("FERRAUS_SCORE_DUMP") {
        std::fs::write(std::path::Path::new(&dir).join("grace.ly"), &l).unwrap();
    }
}

#[test]
fn lilypond_reads_single_and_grouped_grace_notes() {
    let s = lily::read(
        r#"{ \grace c'8 d'4 \acciaccatura <e' g'>16\arpeggio f'4
             \appoggiatura a'4 g'4 \grace { { b'16 c'' } } d''4 | }"#,
    )
    .unwrap();
    let evs = events(&s);
    assert_eq!(
        evs.iter().map(|e| e.grace).collect::<Vec<_>>(),
        vec![true, false, true, false, true, false, true, true, false]
    );
    assert!(evs[2].arpeggio);
    assert_eq!(evs[7].note_type.as_deref(), Some("16th"));
    assert_eq!(s.parts[0].staves[0].measures.len(), 1);
}

#[test]
fn lilypond_grace_notes_nest_inside_tuplets_and_keep_lyrics() {
    let mut s = score(KeySig::major(0), TimeSig::new(4, 4), false, &[&["C4:e3", "D4:e3", "E4:e3", "F4:q", "G4:h"]]);
    let evs = &mut s.parts[0].staves[0].measures[0].voices[0].events;
    let mut g = grace("B3:e", Some("eighth"), 0);
    g.tuplet = Some(Tuplet { actual: 3, normal: 2, start: false, stop: false });
    evs.insert(1, g);
    for (e, text) in evs.iter_mut().zip(["one", "two", "three", "four", "five", "six"]) {
        e.lyrics.push(Lyric { text: text.into(), syllabic: "single".into(), verse: 1 });
    }
    let l = lily::write(&s);
    let flat = l.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains("\\tuplet 3/2 { c'8 \\grace { b8 } d'8 e'8 }"), "{l}");
    assert!(l.contains("{ one two three four five six }"), "{l}");
    let back = lily::read(&l).unwrap();
    let evs = events(&back);
    assert!(evs[1].grace);
    assert_eq!(evs[1].note_type.as_deref(), Some("eighth"));
    assert!(evs[0].tuplet.unwrap().start);
    assert!(!evs[0].tuplet.unwrap().stop);
    assert!(evs[3].tuplet.unwrap().stop);
    if let Some(dir) = std::env::var_os("FERRAUS_SCORE_DUMP") {
        std::fs::write(std::path::Path::new(&dir).join("grace-tuplet.ly"), &l).unwrap();
    }
}

fn pedal(offset: u32, value: &str, placement: Option<&str>) -> Direction {
    Direction { offset, kind: "pedal".into(), value: value.into(), placement: placement.map(str::to_string) }
}

#[test]
fn musicxml_sustain_pedals_round_trip_across_staves_and_measures() {
    let mut s = score_with(
        KeySig::major(0),
        TimeSig::new(4, 4),
        false,
        vec![(Clef::treble(), measures(&[&["C5:w"], &["D5:w"]])), (Clef::bass(), measures(&[&["C3:w"], &["D3:w"]]))],
    );
    let staves = &mut s.parts[0].staves;
    staves[0].measures[0].directions.push(pedal(0, "start", Some("above")));
    staves[0].measures[0].directions.push(pedal(DIV * 4, "stop", None));
    staves[1].measures[0].directions.push(pedal(DIV, "start", None));
    staves[1].measures[0].directions.push(pedal(DIV * 3, "change", None));
    staves[1].measures[1].directions.push(pedal(DIV * 4, "stop", None));
    staves[1].measures[0].voices.push(Voice { number: 2, events: vec![ev("G2:w")] });

    let x = musicxml::write(&s);
    assert_eq!(x.matches("<pedal ").count(), 5, "{x}");
    assert!(x.contains("<pedal type=\"start\" line=\"yes\"/>"), "{x}");
    assert!(x.contains("<pedal type=\"change\" line=\"yes\"/>"), "{x}");
    assert!(x.contains("<pedal type=\"stop\" line=\"yes\"/>"), "{x}");
    let (back, unsupported) = musicxml::read(&x).unwrap();
    assert!(unsupported.is_empty(), "{unsupported:?}");
    let dirs = |st: usize, mi: usize| back.parts[0].staves[st].measures[mi].directions.clone();
    let d = s.divisions;
    let scale = |o: u32| o * back.divisions / d;
    assert_eq!(dirs(0, 0), vec![pedal(0, "start", Some("above")), pedal(scale(DIV * 4), "stop", Some("below"))]);
    assert_eq!(
        dirs(1, 0),
        vec![pedal(scale(DIV), "start", Some("below")), pedal(scale(DIV * 3), "change", Some("below"))]
    );
    assert_eq!(dirs(1, 1), vec![pedal(scale(DIV * 4), "stop", Some("below"))]);
    assert_eq!(musicxml::write(&back), x);
}

#[test]
fn musicxml_reads_other_sustain_pedal_types() {
    let mut s = score(KeySig::major(0), TimeSig::new(4, 4), false, &[&["C4:q", "D4:q", "E4:q", "F4:q"]]);
    s.parts[0].staves[0].measures[0].directions =
        vec![pedal(0, "start", None), pedal(DIV, "start", None), pedal(DIV * 2, "stop", None)];
    let x = musicxml::write(&s)
        .replacen("type=\"start\" line=\"yes\"", "type=\"continue\" line=\"yes\"", 1)
        .replacen("type=\"start\" line=\"yes\"", "type=\"resume\" line=\"yes\"", 1)
        .replacen("type=\"stop\" line=\"yes\"", "type=\"discontinue\" line=\"yes\"", 1);
    let (back, unsupported) = musicxml::read(&x).unwrap();
    assert!(unsupported.is_empty());
    let values: Vec<_> =
        back.parts[0].staves[0].measures[0].directions.iter().map(|d| (d.kind.as_str(), d.value.as_str())).collect();
    assert_eq!(values, vec![("pedal", "start"), ("pedal", "start"), ("pedal", "stop")]);
}
