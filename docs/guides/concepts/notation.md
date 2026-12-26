# Notation and solfa

`ferraus score` turns audio or MIDI into notation and `ferraus score read` / `score perform`
go the other way. MusicXML is the hub format. Readable inputs: MusicXML (`.musicxml`, `.xml`,
`.mxl`), MEI, ABC, LilyPond, MIDI, and the ferraus score JSON; outputs add SVG, PDF, and PNG
pages (through the `ferraus-engrave` helper or LilyPond) and sol-fa text or Markdown.
Printed music (PDF, PNG, JPEG) goes through optical music recognition (`score read`): oemer's
segmentation networks (MIT, downloaded once) and ferraus's own reconstruction read clean
printed scores; see [Perform a sheet-music file](../tutorials/perform-sheet-music.md#5-from-printed-sheet-music)
for what is and is not read.

* **Lead sheet**: melody on a treble staff, chord symbols above, lyrics below.
* **Grand staff**: treble and bass clefs for piano, with a hand split (`--split auto` or a note
  such as `C4`).
* **Drum score**: percussion clef with the standard drum map (kick in the bottom space, snare
  in the third space, hi-hat and cymbals as x noteheads above the staff).
* **Solfa**: tonic sol-fa with movable do (`d r m f s l t`), octave marks, and Curwen rhythm
  punctuation; `--solfa on` prints syllables under the staff, `--solfa only` writes sol-fa text
  and no staff, `--solfa fixed` uses fixed do (do = C). A minor key is written with its
  relative major's doh, so the tonic is `l` (lah). From `ferraus score melody.mid --solfa only`:

  ```text
  Key: Doh is C (A minor, lah is A)
  Time: 4/4
  Tempo: 100 bpm

  |m :r :d :r |m :m :m :d |d :t, :l, :t, |d :d :l, :l, ||
  ```

  `:` separates beats, `|` bars, and a comma after a syllable (`t,`) puts it an octave below.
* **Chord symbols**: `C`, `Am7`, `G/B` (slash chords carry the bass); `--chords diagrams` adds
  guitar fretboard diagrams.

## Score JSON notation marks

* **Arpeggios**: set `"arpeggio": true` on a note or chord event. MusicXML and LilyPond
  read and write this mark. It is omitted from the JSON when false.

* **Grace notes**: set `"grace": true` and `"duration": 0` on an event, with its written
  `type` and `dots`. MusicXML and LilyPond read and write grace notes. LilyPond writes
  consecutive grace notes as `\grace { ... }`, using an eighth note when no type is given.

* **Sustain pedal**: add a direction to a measure with `"kind": "pedal"` and a `value` of
  `"start"`, `"stop"`, or `"change"`. MusicXML reads and writes these as pedal bracket lines,
  placed below the staff unless `placement` specifies otherwise. LilyPond reads and writes them as
  bracket lines using `\sustainOn` and `\sustainOff`.

* **Hairpins**: add a direction with `"kind": "wedge"` and a `value` of `"crescendo"`,
  `"diminuendo"`, or `"stop"`. LilyPond reads and writes these as `\<`, `\>`, and `\!`. When reading LilyPond, a dynamic
  also ends an active hairpin.

* **Dynamics and text**: add a direction with `"kind": "dynamic"` and a dynamic such as
  `"mf"`, or `"kind": "words"` and the text to print. MusicXML and LilyPond read and write
  both. Text is placed above the staff unless `placement` is `"below"`. Other direction kinds
  are written as text.

* **Tempo marks**: add entries to a measure's `tempo` list with an `offset`, a `bpm` in
  quarter notes per minute, and optional `text`. MusicXML and LilyPond read and write every
  tempo mark, including changes within a measure. LilyPond writes the metronome value as a
  whole number of quarter notes per minute.

LilyPond attaches each direction and tempo mark to the principal event at its offset, or to
the beginning of the event containing it, on the first available voice of the staff. A mark at
the end of a measure moves to the first event of the next measure.

Every note carries a confidence and every measure an aggregate; low-confidence measures are
listed with the reason so you (or an agent) know which bars to check.

Walkthroughs: [Make a score](../tutorials/make-a-score.md) and
[Perform a sheet-music file](../tutorials/perform-sheet-music.md).
