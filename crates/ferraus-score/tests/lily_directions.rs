//! Directions and tempo marks in LilyPond.

mod common;
use common::*;
use ferraus_score::model::*;
use ferraus_score::{lily, musicxml};

fn dir(offset: u32, kind: &str, value: &str) -> Direction {
    Direction { offset, kind: kind.into(), value: value.into(), placement: None }
}

fn flat(l: &str) -> String {
    l.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn dump(name: &str, l: &str) {
    if let Some(dir) = std::env::var_os("FERRAUS_SCORE_DUMP") {
        std::fs::write(std::path::Path::new(&dir).join(format!("{name}.ly")), l).unwrap();
    }
}

#[test]
fn lilypond_writes_pedals_and_hairpins_across_measures() {
    let mut s = score(
        KeySig::major(0),
        TimeSig::new(3, 4),
        true,
        &[&["C4:q"], &["D4:h", "E4:e3", "F4:e3", "G4:e3"], &["A4:h."]],
    );
    let ms = &mut s.parts[0].staves[0].measures;
    ms[0].directions = vec![dir(0, "pedal", "start"), dir(0, "wedge", "crescendo"), dir(DIV, "wedge", "stop")];
    ms[1].directions =
        vec![dir(DIV * 3, "wedge", "stop"), dir(DIV * 2, "wedge", "diminuendo"), dir(DIV, "pedal", "change")];
    ms[2].directions = vec![dir(0, "wedge", "crescendo"), dir(DIV * 3, "pedal", "stop"), dir(DIV * 3, "wedge", "stop")];
    let mut g = ev("C4:e");
    g.grace = true;
    g.duration = 0;
    ms[1].voices[0].events.insert(0, g);
    ms[2].barline = Some("light-heavy".into());

    let l = lily::write(&s);
    let f = flat(&l);
    assert!(f.contains("\\set Staff.pedalSustainStyle = #'bracket"), "{l}");
    assert!(f.contains("c'4\\sustainOn\\< |"), "{l}");
    assert!(f.contains("\\grace { c'8 } d'2\\!\\sustainOff\\sustainOn"), "{l}");
    assert!(f.contains("\\tuplet 3/2 { e'8\\> f'8 g'8 } |"), "{l}");
    assert!(f.contains("a'2.\\!\\< <>\\sustainOff\\! \\bar \"|.\" |"), "{l}");
    dump("directions-write", &l);
}

#[test]
fn lilypond_writes_directions_once_on_an_available_voice() {
    let mut s = score_with(
        KeySig::major(0),
        TimeSig::new(4, 4),
        false,
        vec![
            (Clef::treble(), measures(&[&["C5:w"], &["D5:w"]])),
            (Clef::bass(), measures(&[&["C3:h", "D3:h"], &["E3:h", "F3:h"]])),
        ],
    );
    let st = &mut s.parts[0].staves;
    st[0].measures[0].voices.push(Voice { number: 2, events: vec![ev("E4:w")] });
    st[0].measures[0].directions = vec![dir(0, "wedge", "diminuendo"), dir(DIV * 4, "wedge", "stop")];
    st[1].measures[0].voices = vec![Voice { number: 2, events: vec![ev("C3:h"), ev("D3:h")] }];
    st[1].measures[1].voices.push(Voice { number: 2, events: vec![ev("G2:w")] });
    st[1].measures[0].directions = vec![dir(0, "pedal", "start")];
    st[1].measures[1].directions =
        vec![dir(DIV * 2, "wedge", "crescendo"), dir(DIV * 4, "pedal", "stop"), dir(DIV * 4, "wedge", "stop")];

    let l = lily::write(&s);
    let f = flat(&l);
    assert!(f.contains("c''1\\> | d''1\\! |"), "{l}");
    assert!(f.contains("\\time 4/4 c2\\sustainOn d2 |"), "{l}");
    assert!(f.contains("e2 f2\\< <>\\sustainOff\\! |"), "{l}");
    assert_eq!(l.matches("\\sustainOn").count(), 1, "{l}");
    assert_eq!(l.matches("\\sustainOff").count(), 1, "{l}");
    assert_eq!(l.matches("pedalSustainStyle").count(), 1, "{l}");
    dump("directions-voices-write", &l);
}

#[test]
fn lilypond_ends_hairpins_before_starting_new_ones() {
    let mut s = score(KeySig::major(0), TimeSig::new(4, 4), false, &[&["C4:h", "D4:h"], &["E4:h"]]);
    let ms = &mut s.parts[0].staves[0].measures;
    ms[0].directions =
        vec![dir(0, "wedge", "crescendo"), dir(DIV * 2, "wedge", "diminuendo"), dir(DIV * 2, "wedge", "stop")];
    ms[1].directions = vec![dir(DIV * 2, "wedge", "stop")];
    let l = lily::write(&s);
    let f = flat(&l);
    assert!(f.contains("c'2\\< d'2\\!\\> | e'2 <>\\! \\bar \"\" |"), "{l}");
    dump("directions-incomplete-write", &l);
}

fn direction_summary(s: &Score, staff: usize) -> Vec<(usize, u32, String, String)> {
    let mut out = Vec::new();
    for (mi, m) in s.parts[0].staves[staff].measures.iter().enumerate() {
        for d in &m.directions {
            out.push((mi, d.offset * DIV / s.divisions, d.kind.clone(), d.value.clone()));
        }
    }
    out
}

fn ds(mi: usize, beats: u32, kind: &str, value: &str) -> (usize, u32, String, String) {
    (mi, beats * DIV, kind.into(), value.into())
}

#[test]
fn lilypond_pedals_and_hairpins_round_trip_and_convert() {
    let mut s = score_with(
        KeySig::major(0),
        TimeSig::new(3, 4),
        true,
        vec![
            (Clef::treble(), measures(&[&["C5:q"], &["D5:h", "E5:q"], &["F5+A5:h."]])),
            (Clef::bass(), measures(&[&["C3:q"], &["D3:h."], &["E3:h."]])),
        ],
    );
    let st = &mut s.parts[0].staves;
    st[0].measures[0].directions =
        vec![dir(0, "pedal", "start"), dir(0, "wedge", "crescendo"), dir(DIV, "wedge", "stop")];
    let mut g = ev("C5:e");
    g.grace = true;
    g.duration = 0;
    st[0].measures[1].voices[0].events.insert(0, g);
    st[0].measures[1].directions = vec![dir(0, "pedal", "change"), dir(DIV * 2, "wedge", "diminuendo")];
    st[0].measures[2].directions =
        vec![dir(DIV, "pedal", "change"), dir(DIV * 3, "wedge", "stop"), dir(DIV * 3, "pedal", "stop")];
    st[1].measures[0].voices = vec![Voice { number: 2, events: vec![ev("C3:q")] }];
    st[1].measures[1].voices.push(Voice { number: 2, events: vec![ev("A2:h.")] });
    st[1].measures[0].directions = vec![dir(0, "pedal", "start")];
    st[1].measures[1].directions = vec![dir(0, "pedal", "stop")];

    let l = lily::write(&s);
    let back = lily::read(&l).unwrap();
    let expected = vec![
        ds(0, 0, "pedal", "start"),
        ds(0, 0, "wedge", "crescendo"),
        ds(1, 0, "wedge", "stop"),
        ds(1, 0, "pedal", "change"),
        ds(1, 2, "wedge", "diminuendo"),
        ds(2, 0, "pedal", "change"),
        ds(2, 3, "wedge", "stop"),
        ds(2, 3, "pedal", "stop"),
    ];
    assert_eq!(direction_summary(&back, 0), expected, "{l}");
    assert_eq!(direction_summary(&back, 1), vec![ds(0, 0, "pedal", "start"), ds(1, 0, "pedal", "stop")], "{l}");
    assert!(back.parts[0].staves[0].measures[0].implicit);
    assert_eq!(back.parts[0].staves[0].measures.len(), 3);
    assert!(ferraus_score::check::check(&back, &[]).ok);

    let (x, unsupported) = musicxml::read(&musicxml::write(&s)).unwrap();
    assert!(unsupported.is_empty(), "{unsupported:?}");
    let xl = lily::read(&lily::write(&x)).unwrap();
    assert_eq!(direction_summary(&xl, 0), expected);
    assert_eq!(direction_summary(&xl, 1), direction_summary(&back, 1));

    let (lx, unsupported) = musicxml::read(&musicxml::write(&back)).unwrap();
    assert!(unsupported.is_empty(), "{unsupported:?}");
    assert_eq!(direction_summary(&lx, 0), expected);
    assert_eq!(direction_summary(&lx, 1), direction_summary(&back, 1));
    dump("directions-roundtrip", &l);
}

#[test]
fn lilypond_dynamics_end_hairpins_without_duplicate_stops() {
    let s = lily::read(
        r#"{ \time 3/4 \partial 4 c'4\< | d'4\f e'4\> f'4\!\p |
             g'4\< a'4\mf\! b'4\p\< | c''2 <>\! | }"#,
    )
    .unwrap();
    assert_eq!(
        direction_summary(&s, 0),
        vec![
            ds(0, 0, "wedge", "crescendo"),
            ds(1, 0, "wedge", "stop"),
            ds(1, 1, "wedge", "diminuendo"),
            ds(1, 2, "wedge", "stop"),
            ds(2, 0, "wedge", "crescendo"),
            ds(2, 1, "wedge", "stop"),
            ds(2, 2, "wedge", "crescendo"),
            ds(3, 2, "wedge", "stop"),
        ]
    );
    assert_eq!(s.parts[0].staves[0].measures.len(), 4);
}

fn placed(offset: u32, kind: &str, value: &str, placement: &str) -> Direction {
    Direction { placement: Some(placement.into()), ..dir(offset, kind, value) }
}

#[test]
fn lilypond_dynamics_and_words_round_trip_and_convert() {
    let mut s = score(KeySig::major(0), TimeSig::new(4, 4), false, &[&["C4:q", "D4:q", "E4:q", "F4:q"], &["G4:w"]]);
    let ms = &mut s.parts[0].staves[0].measures;
    ms[0].voices[0].events[0].dynamic = Some("p".into());
    let special = r#"dolce "sempre" | con % cura \ { a b }"#;
    ms[0].directions = vec![
        dir(0, "dynamic", "p"),
        placed(0, "words", special, "above"),
        dir(0, "wedge", "crescendo"),
        dir(DIV, "dynamic", "sfz"),
        placed(DIV, "words", "sotto voce", "below"),
        dir(DIV * 2, "dynamic", "sffz"),
        dir(DIV * 3, "rehearsal", "A"),
    ];
    ms[1].voices[0].events = vec![Event { visible: false, ..Event::rest(DIV) }, Event::rest(DIV * 3)];
    ms[1].directions = vec![
        dir(0, "dynamic", "pppp"),
        dir(DIV, "words", "a very long expression marking that extends across the usual line width of the output"),
        dir(DIV * 4, "words", "fine"),
        dir(DIV * 4, "dynamic", "f"),
    ];

    let l = lily::write(&s);
    let f = flat(&l);
    assert!(f.contains("c'4\\p"), "{l}");
    assert!(!f.contains("c'4\\p\\p"), "{l}");
    assert!(f.contains("\\sfz"), "{l}");
    assert!(f.contains("_\\markup { \"sotto voce\" }"), "{l}");
    assert!(f.contains("^\\markup { \"A\" }"), "{l}");

    let check = |back: &Score| {
        let ms = &back.parts[0].staves[0].measures;
        let evs = &ms[0].voices[0].events;
        assert_eq!(evs[0].dynamic.as_deref(), Some("p"), "{l}");
        assert_eq!(evs[1].dynamic.as_deref(), Some("sfz"), "{l}");
        assert_eq!(evs[2].dynamic.as_deref(), Some("sffz"), "{l}");
        assert_eq!(
            direction_summary(back, 0),
            vec![
                ds(0, 0, "words", special),
                ds(0, 0, "wedge", "crescendo"),
                ds(0, 1, "wedge", "stop"),
                ds(0, 1, "words", "sotto voce"),
                ds(0, 3, "words", "A"),
                ds(1, 0, "dynamic", "pppp"),
                ds(
                    1,
                    1,
                    "words",
                    "a very long expression marking that extends across the usual line width of the output"
                ),
                ds(1, 4, "words", "fine"),
                ds(1, 4, "dynamic", "f"),
            ],
            "{l}"
        );
        assert_eq!(ms[0].directions[0].placement.as_deref(), Some("above"));
        let below = ms[0].directions.iter().find(|d| d.value == "sotto voce").unwrap();
        assert_eq!(below.placement.as_deref(), Some("below"));
    };
    let back = lily::read(&l).unwrap();
    check(&back);

    let (x, unsupported) = musicxml::read(&musicxml::write(&s)).unwrap();
    assert!(unsupported.is_empty(), "{unsupported:?}");
    check(&lily::read(&lily::write(&x)).unwrap());
    let (mut lx, unsupported) = musicxml::read(&musicxml::write(&back)).unwrap();
    assert!(unsupported.is_empty(), "{unsupported:?}");
    // MusicXML appends dynamics that are not attached to an event after the other directions.
    for m in &mut lx.parts[0].staves[0].measures {
        m.directions.sort_by_key(|d| d.offset);
    }
    check(&lx);
    dump("dynamics-words", &l);
}

#[test]
fn lilypond_reads_all_musicxml_dynamics_and_preserves_voices() {
    let dynamics = [
        "pppppp", "ppppp", "pppp", "ppp", "pp", "p", "mp", "mf", "f", "ff", "fff", "ffff", "fffff", "ffffff", "sf",
        "sfz", "sffz", "sfp", "fp", "rf", "rfz", "fz", "pf", "sfpp", "n",
    ];
    let mut s = score(KeySig::major(0), TimeSig::new(4, 4), false, &[&["C4:w"]]);
    let template = s.parts[0].staves[0].measures[0].clone();
    s.parts[0].staves[0].measures.clear();
    for (i, dy) in dynamics.iter().enumerate() {
        let mut m = template.clone();
        m.number = i as u32 + 1;
        if i > 0 {
            m.tempo.clear();
        }
        m.voices.push(Voice { number: 2, events: vec![Event { dynamic: Some((*dy).into()), ..ev("C3:w") }] });
        if i % 2 == 1 {
            m.voices[1].events[0].dynamic = None;
            m.directions.push(dir(0, "dynamic", dy));
        }
        s.parts[0].staves[0].measures.push(m);
    }
    let l = lily::write(&s);
    let back = lily::read(&l).unwrap();
    for (i, m) in back.parts[0].staves[0].measures.iter().enumerate() {
        let voice = if i % 2 == 1 { 0 } else { 1 };
        assert_eq!(m.voices[voice].events[0].dynamic.as_deref(), Some(dynamics[i]), "{l}");
        assert_eq!(m.voices[1 - voice].events[0].dynamic, None, "{l}");
        assert!(m.directions.is_empty(), "{l}");
    }
    dump("all-dynamics", &l);
}

fn tempo(beats: u32, bpm: f64, text: Option<&str>) -> TempoMark {
    TempoMark { offset: beats * DIV, bpm, text: text.map(str::to_string) }
}

fn tempo_summary(s: &Score, staff: usize) -> Vec<(usize, TempoMark)> {
    let mut out = Vec::new();
    for (mi, m) in s.parts[0].staves[staff].measures.iter().enumerate() {
        for t in &m.tempo {
            out.push((mi, TempoMark { offset: t.offset * DIV / s.divisions, ..t.clone() }));
        }
    }
    out
}

#[test]
fn lilypond_tempos_round_trip_and_convert() {
    let mut s = score_with(
        KeySig::major(0),
        TimeSig::new(3, 4),
        true,
        vec![
            (
                Clef::treble(),
                measures(&[&["C5:q"], &["D5:h", "E5:e3", "F5:e3", "G5:e3"], &["A5:q", "B5:q", "C6:q"], &["D6:h."]]),
            ),
            (Clef::bass(), measures(&[&["C3:q"], &["D3:h."], &["E3:h."], &["F3:h."]])),
        ],
    );
    let special = r#"Allegro "con brio" | % \ sempre"#;
    let long = "Andante cantabile con molto espressione e sempre dolce, senza rallentare fino alla fine";
    let ms = &mut s.parts[0].staves[0].measures;
    ms[0].tempo = vec![tempo(0, 120.0, Some(special))];
    let mut g = ev("C5:e");
    g.grace = true;
    g.duration = 0;
    ms[1].voices[0].events.insert(0, g);
    ms[1].tempo = vec![tempo(0, 90.0, None), tempo(2, 100.0, Some("Più mosso")), tempo(3, 80.0, Some("Lento"))];
    ms[2].voices = vec![Voice { number: 2, events: vec![ev("A4:q"), ev("B4:q"), ev("C5:q")] }];
    ms[2].tempo = vec![tempo(1, 70.0, Some(long))];
    ms[3].voices.push(Voice { number: 2, events: vec![ev("A4:h.")] });
    ms[3].tempo = vec![tempo(1, 60.0, Some("Adagio"))];

    let l = lily::write(&s);
    let f = flat(&l);
    assert!(f.contains("\\tempo 4 = 90 \\grace { c''8 } d''2"), "{l}");
    assert!(f.contains("\\tempo \"Più mosso\" 4 = 100 \\tuplet 3/2 {"), "{l}");
    assert_eq!(l.matches("\\tempo").count(), 6, "{l}");

    let expected = vec![
        (0, tempo(0, 120.0, Some(special))),
        (1, tempo(0, 90.0, None)),
        (1, tempo(2, 100.0, Some("Più mosso"))),
        (2, tempo(0, 80.0, Some("Lento"))),
        (2, tempo(1, 70.0, Some(long))),
        (3, tempo(0, 60.0, Some("Adagio"))),
    ];
    let back = lily::read(&l).unwrap();
    assert_eq!(tempo_summary(&back, 0), expected, "{l}");
    assert!(tempo_summary(&back, 1).is_empty());
    assert_eq!(flat_notes(&back, 0, 0), flat_notes(&s, 0, 0));

    let (x, unsupported) = musicxml::read(&musicxml::write(&s)).unwrap();
    assert!(unsupported.is_empty(), "{unsupported:?}");
    assert_eq!(tempo_summary(&x, 0), tempo_summary(&s, 0));
    assert_eq!(tempo_summary(&lily::read(&lily::write(&x)).unwrap(), 0), expected);

    let (lx, unsupported) = musicxml::read(&musicxml::write(&back)).unwrap();
    assert!(unsupported.is_empty(), "{unsupported:?}");
    assert_eq!(tempo_summary(&lx, 0), expected);
    dump("tempos", &l);
}

#[test]
fn lilypond_reads_tempo_syntax_without_consuming_following_notes() {
    let s = lily::read(
        r#"{ \time 4/4
          \tempo 4=120 c'8 d'8 \tempo 8 = 100 e'8 f'8
          \tempo \markup { \bold "Andante" } 4. = 60 g'8 a'8
          \tempo "Allegro" 2 = 80 - 100 b'8 c''8 |
          \tempo "Calmo" d''4 \tempo 4 =72 e''4
          \tempo \breve = 10 f''4 \tempo 4 = 90 g''4 | }"#,
    )
    .unwrap();
    let at = |mi: usize, eighths: u32, bpm: f64, text: Option<&str>| {
        (mi, TempoMark { offset: eighths * DIV / 2, bpm, text: text.map(str::to_string) })
    };
    assert_eq!(
        tempo_summary(&s, 0),
        vec![
            at(0, 0, 120.0, None),
            at(0, 2, 50.0, None),
            at(0, 4, 90.0, Some("Andante")),
            at(0, 6, 160.0, Some("Allegro")),
            at(1, 2, 72.0, None),
            at(1, 4, 80.0, None),
            at(1, 6, 90.0, None),
        ]
    );
    assert_eq!(direction_summary(&s, 0), vec![ds(1, 0, "words", "Calmo")]);
    assert_eq!(s.parts[0].staves[0].measures.len(), 2);
    assert_eq!(s.parts[0].staves[0].measures[0].voices[0].events.len(), 8);
    assert_eq!(s.parts[0].staves[0].measures[1].voices[0].events.len(), 4);

    let lower = lily::read(
        r#"\new PianoStaff <<
          \new Staff { c'1 | d'1 }
          \new Staff { c1 | e2 \tempo "Largo" 4 = 50 f2 }
        >>"#,
    )
    .unwrap();
    assert_eq!(tempo_summary(&lower, 0), vec![(1, tempo(2, 50.0, Some("Largo")))]);
    assert!(tempo_summary(&lower, 1).is_empty());
}
