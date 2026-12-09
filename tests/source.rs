//! Tests for `glimmerust::source`. The position tests are ported from
//! `location-test.ts` and `source-boundary-test.ts` in `@glimmer/syntax`.

use glimmerust::source::*;

fn position(line: usize, column: usize) -> Position {
    Position { line, column }
}

fn location(start: (usize, usize), end: (usize, usize)) -> Location {
    Location {
        start: position(start.0, start.1),
        end: position(end.0, end.1),
    }
}

/// A source text, and the cases to check in it.
type Cases<Case> = &'static [(&'static str, &'static [Case])];

// From location-test.ts. Each case is a line, a column and the offset they
// stand for. The upstream cases whose offset is `null` are skipped there, so
// they are left out here too.
const LOCATION_CASES: Cases<(usize, usize, usize)> = &[
    ("hello world", &[(1, 0, 0), (1, 5, 5), (1, 11, 11)]),
    ("hello world\n", &[(1, 0, 0), (1, 5, 5), (1, 11, 11)]),
    (
        "hello world\n\n",
        &[(1, 0, 0), (1, 5, 5), (1, 11, 11), (2, 0, 12)],
    ),
    (
        "hello world\ngoodbye world",
        &[
            (1, 0, 0),
            (1, 5, 5),
            (1, 11, 11),
            (2, 0, 12),
            (2, 7, 19),
            (2, 13, 25),
        ],
    ),
    (
        "hello world\ngoodbye world\n",
        &[
            (1, 0, 0),
            (1, 5, 5),
            (1, 11, 11),
            (2, 0, 12),
            (2, 7, 19),
            (2, 13, 25),
        ],
    ),
];

#[test]
fn positions_and_offsets_match_upstream_location_cases() {
    for (text, cases) in LOCATION_CASES {
        let source = Source::new(*text, None);
        for &(line, column, offset) in *cases {
            assert_eq!(
                source.position_for(offset),
                Some(position(line, column)),
                "{text:?} @ {offset}"
            );
            assert_eq!(
                source.offset_for(line, column).offset(&source),
                Some(offset),
                "{text:?} @ {line}:{column}"
            );
        }
    }
}

#[test]
fn empty_source() {
    let source = Source::new("", None);
    assert_eq!(source.position_for(0), Some(position(1, 0)));
    assert_eq!(source.position_for(1), None);
    assert_eq!(source.offset_for_position(position(1, 0)), Some(0));
    assert_eq!(source.offset_for_position(position(2, 0)), None);
}

#[test]
fn single_character_without_newline() {
    let source = Source::new("a", None);
    assert_eq!(source.position_for(0), Some(position(1, 0)));
    assert_eq!(source.position_for(1), Some(position(1, 1)));
    assert_eq!(source.position_for(2), None);
    assert_eq!(source.offset_for_position(position(1, 0)), Some(0));
    assert_eq!(source.offset_for_position(position(1, 1)), Some(1));
    assert_eq!(source.offset_for_position(position(2, 0)), None);
}

#[test]
fn single_newline() {
    let source = Source::new("\n", None);
    assert_eq!(source.position_for(0), Some(position(1, 0)));
    assert_eq!(source.position_for(1), Some(position(2, 0)));
    assert_eq!(source.position_for(2), None);
    assert_eq!(source.offset_for_position(position(1, 0)), Some(0));
    assert_eq!(source.offset_for_position(position(2, 0)), Some(1));
    assert_eq!(source.offset_for_position(position(3, 0)), None);
}

#[test]
fn multi_line_positions_round_trip_at_boundaries() {
    let cases: Cases<(usize, Option<(usize, usize)>)> = &[
        (
            "a\n",
            &[
                (0, Some((1, 0))),
                (1, Some((1, 1))),
                (2, Some((2, 0))),
                (3, None),
            ],
        ),
        (
            "a\nb",
            &[
                (0, Some((1, 0))),
                (2, Some((2, 0))),
                (3, Some((2, 1))),
                (4, None),
            ],
        ),
        ("a\nb\n", &[(3, Some((2, 1))), (4, Some((3, 0))), (5, None)]),
    ];
    for (text, pairs) in cases {
        let source = Source::new(*text, None);
        for &(offset, expected) in *pairs {
            let expected = expected.map(|(line, column)| position(line, column));
            assert_eq!(source.position_for(offset), expected, "{text:?} @ {offset}");
            if let Some(expected) = expected {
                assert_eq!(
                    source.offset_for_position(expected),
                    Some(offset),
                    "round trip {text:?} @ {offset}"
                );
            }
        }
    }
}

#[test]
fn column_past_the_end_of_a_line_gives_the_end_of_the_line() {
    let source = Source::new("hello\nworld", None);
    assert_eq!(source.offset_for_position(position(1, 99)), Some(5));
    assert_eq!(source.offset_for_position(position(2, 99)), Some(11));
}

#[test]
fn lines_outside_the_source_have_no_offset() {
    let source = Source::new("a\nb\nc", None);
    assert_eq!(source.offset_for_position(position(0, 0)), None);
    assert_eq!(source.offset_for_position(position(4, 0)), None);
}

#[test]
fn offsets_past_the_end_have_no_position() {
    let source = Source::new("abc", None);
    assert_eq!(source.position_for(4), None);
    assert_eq!(source.position_for(100), None);
}

#[test]
fn offset_of_a_newline_is_on_the_line_it_ends() {
    let source = Source::new("ab\ncd", None);
    assert_eq!(source.position_for(2), Some(position(1, 2)));
    assert_eq!(source.position_for(3), Some(position(2, 0)));
}

#[test]
fn a_lone_carriage_return_ends_a_line() {
    // This differs from upstream, whose `Source` only counts `\n`, so that
    // locations agree with the Handlebars parser and the HTML tokenizer.
    let source = Source::new("a\rb\r\nc", None);
    assert_eq!(source.position_for(1), Some(position(1, 1)));
    assert_eq!(source.position_for(2), Some(position(2, 0)));
    assert_eq!(source.offset_for_position(position(2, 0)), Some(2));
    // A `\r\n` is one line break, which ends at the `\n`.
    assert_eq!(source.position_for(4), Some(position(2, 2)));
    assert_eq!(source.position_for(5), Some(position(3, 0)));
    assert_eq!(source.offset_for_position(position(3, 0)), Some(5));
}

#[test]
fn columns_count_utf16_code_units() {
    // "é" is 2 bytes and 1 UTF-16 unit. "😀" is 4 bytes and 2 UTF-16 units.
    let source = Source::new("é😀x\ny", None);
    assert_eq!(source.position_for(2), Some(position(1, 1)));
    assert_eq!(source.position_for(6), Some(position(1, 3)));
    assert_eq!(source.offset_for_position(position(1, 3)), Some(6));
    assert_eq!(source.offset_for_position(position(1, 4)), Some(7));
    assert_eq!(source.offset_for_position(position(2, 0)), Some(8));
}

#[test]
fn offsets_inside_a_character_are_not_valid() {
    let source = Source::new("é😀", None);
    assert!(!source.validate(1));
    assert_eq!(source.position_for(1), None);
    // A column between the two UTF-16 units of "😀" gives the start of "😀".
    assert_eq!(source.offset_for_position(position(1, 2)), Some(2));
}

#[test]
fn module_name_defaults_to_an_unknown_module() {
    assert_eq!(Source::new("", None).module(), "an unknown module");
    assert_eq!(Source::new("", Some("app/foo.hbs")).module(), "app/foo.hbs");
}

#[test]
fn slice_is_empty_when_end_is_before_start() {
    let source = Source::new("hello", None);
    assert_eq!(source.slice(1, 3), "el");
    assert_eq!(source.slice(3, 1), "");
    assert_eq!(source.slice(3, 99), "lo");
}

#[test]
fn span_text_and_location() {
    let source = Source::new("ab\n{{foo}}", None);
    let span = SourceSpan::for_char_positions(3, 10);
    assert_eq!(span.as_string(&source), "{{foo}}");
    assert_eq!(span.loc(&source), location((2, 0), (2, 7)));
    assert_eq!(span.module(&source), "an unknown module");

    let from_lines = source.span_for(location((2, 2), (2, 5)));
    assert_eq!(from_lines.as_string(&source), "foo");
    assert_eq!(from_lines.loc(&source), location((2, 2), (2, 5)));
}

#[test]
fn span_with_a_line_outside_the_source_is_broken() {
    let source = Source::new("abc", None);
    let span = source.span_for(location((1, 0), (5, 0)));
    assert_eq!(span.as_string(&source), "");
    assert_eq!(span.serialize(&source), SerializedSpan::Broken);
    // The given lines and columns are kept.
    assert_eq!(span.loc(&source), location((1, 0), (5, 0)));
}

#[test]
fn slicing_spans() {
    let source = Source::new("{{foo}}", None);
    let span = SourceSpan::for_char_positions(0, 7);
    assert_eq!(span.slice(2, 2, &source).as_string(&source), "foo");
    assert_eq!(
        span.slice_start_chars(2, 1, &source).as_string(&source),
        "f"
    );
    assert_eq!(
        span.collapse_to_start(&source),
        SourceSpan::for_char_positions(0, 0)
    );
    assert_eq!(
        span.collapse_to_end(&source),
        SourceSpan::for_char_positions(7, 7)
    );
}

#[test]
fn slice_end_chars_matches_upstream() {
    let source = Source::new("x{{foo}}x", None);
    let span = SourceSpan::for_char_positions(1, 8);
    // Upstream measures the end back from the span's start, so the end is 0.
    assert_eq!(
        span.slice_end_chars(1, 1, &source),
        SourceSpan::for_char_positions(8, 0)
    );
}

#[test]
fn moving_outside_the_source_is_broken() {
    let source = Source::new("abc", None);
    let start = SourceOffset::Char(1);
    assert_eq!(start.move_by(2, &source), SourceOffset::Char(3));
    assert!(matches!(
        start.move_by(3, &source),
        SourceOffset::Invisible(InvisibleKind::Broken, _)
    ));
    assert!(matches!(
        start.move_by(-2, &source),
        SourceOffset::Invisible(InvisibleKind::Broken, _)
    ));
}

#[test]
fn mixing_lines_and_byte_offsets_gives_byte_offsets() {
    let source = Source::new("ab\ncd", None);
    let span = SourceOffset::Char(1).until(&SourceOffset::Hbs(position(2, 1)), &source);
    assert_eq!(span, SourceSpan::for_char_positions(1, 4));
    let span = SourceOffset::Hbs(position(1, 1)).until(&SourceOffset::Char(4), &source);
    assert_eq!(span, SourceSpan::for_char_positions(1, 4));
    let span = SourceOffset::Hbs(position(9, 0)).until(&SourceOffset::Char(4), &source);
    assert_eq!(span, SourceSpan::broken(BROKEN_LOCATION));
}

#[test]
fn spans_with_an_invisible_end_are_invisible() {
    let source = Source::new("abc", None);
    let synthetic = SourceSpan::synthetic("default");
    let extended = SourceSpan::for_char_positions(0, 1).extend(&synthetic, &source);
    assert!(matches!(
        extended,
        SourceSpan::Invisible {
            kind: InvisibleKind::InternalSynthetic,
            chars: None,
            ..
        }
    ));
    let extended = synthetic.extend(&SourceSpan::for_char_positions(0, 1), &source);
    assert!(extended.is_invisible());
}

#[test]
fn comparing_offsets() {
    let source = Source::new("ab\ncd", None);
    assert!(SourceOffset::Char(3).eql(&SourceOffset::Hbs(position(2, 0)), &source));
    assert!(SourceOffset::Hbs(position(2, 0)).eql(&SourceOffset::Char(3), &source));
    assert!(SourceOffset::Hbs(position(7, 0)).eql(&SourceOffset::Hbs(position(7, 0)), &source));
    assert!(!SourceOffset::Char(3).eql(&SourceOffset::Char(4), &source));
    let invisible = SourceOffset::Invisible(InvisibleKind::Broken, UNKNOWN_POSITION);
    assert!(!invisible.eql(&invisible, &source));
}

#[test]
fn serialising_and_loading_spans() {
    let source = Source::new("abc", None);
    let cases = [
        (
            SourceSpan::for_char_positions(1, 1),
            SerializedSpan::Collapsed(1),
        ),
        (
            SourceSpan::for_char_positions(0, 3),
            SerializedSpan::Range(0, 3),
        ),
        (
            SourceSpan::synthetic("default"),
            SerializedSpan::Synthetic("default".into()),
        ),
        (SourceSpan::non_existent(), SerializedSpan::NonExistent),
        (SourceSpan::broken(BROKEN_LOCATION), SerializedSpan::Broken),
    ];
    for (span, serialized) in cases {
        assert_eq!(span.serialize(&source), serialized);
        assert_eq!(SourceSpan::load(serialized), span);
    }
    // A span from lines and columns serialises as byte offsets.
    let span = source.span_for(location((1, 1), (1, 3)));
    assert_eq!(span.serialize(&source), SerializedSpan::Range(1, 3));
}

#[test]
fn invisible_spans() {
    let source = Source::new("abc", Some("app/foo.hbs"));
    let synthetic = SourceSpan::synthetic("default");
    assert_eq!(synthetic.as_string(&source), "default");
    assert_eq!(synthetic.loc(&source), BROKEN_LOCATION);
    assert_eq!(synthetic.module(&source), "an unknown module");
    assert_eq!(SourceSpan::non_existent().as_string(&source), "");
}

#[test]
fn slices() {
    let source = Source::new("{{foo}}", None);
    let slice = SourceSpan::for_char_positions(2, 5).to_slice(None, &source);
    assert_eq!(slice.chars, "foo");
    assert_eq!(
        slice.serialize(&source),
        ("foo".to_owned(), SerializedSpan::Range(2, 5))
    );
    assert_eq!(SourceSlice::load("foo", SerializedSpan::Range(2, 5)), slice);
    assert_eq!(
        SourceSlice::synthetic("this").loc,
        SourceSpan::synthetic("this")
    );
}

#[test]
fn range_of_spans() {
    let source = Source::new("abcdef", None);
    let spans = [
        SourceSpan::for_char_positions(1, 2),
        SourceSpan::for_char_positions(2, 3),
        SourceSpan::for_char_positions(4, 5),
    ];
    assert_eq!(
        SourceSpan::range(&spans, SourceSpan::non_existent(), &source),
        SourceSpan::for_char_positions(1, 5)
    );
    assert_eq!(
        SourceSpan::range(&[], SourceSpan::non_existent(), &source),
        SourceSpan::non_existent()
    );
}
