//! Checks that parse time grows linearly with template size. Each template
//! is parsed at two sizes, eight times apart. Linear time gives a ratio near
//! 8, and quadratic time a ratio near 64, so the limit of 24 leaves room for
//! timing noise.

use std::time::{Duration, Instant};

use glimmerust::parser::{preprocess, Mode, PreprocessOptions};

const SMALL_BYTES: usize = 16_000;
const SIZE_RATIO: usize = 8;
const TIME_RATIO_LIMIT: f64 = 24.0;

fn options(mode: Mode, recover: bool) -> PreprocessOptions {
    PreprocessOptions {
        mode,
        recover,
        ..Default::default()
    }
}

/// The shortest of three parses, to keep noise down.
fn parse_time(template: &str, options: &PreprocessOptions) -> Duration {
    (0..3)
        .map(|_| {
            let start = Instant::now();
            let _ = preprocess(template, options);
            start.elapsed()
        })
        .min()
        .unwrap_or_default()
}

/// `piece` repeated to about `bytes` bytes, between `before` and `after`.
fn build(before: &str, piece: &str, after: &str, bytes: usize) -> String {
    format!("{before}{}{after}", piece.repeat(bytes / piece.len() + 1))
}

fn assert_linear(name: &str, before: &str, piece: &str, after: &str, options: &PreprocessOptions) {
    let small = build(before, piece, after, SMALL_BYTES);
    let large = build(before, piece, after, SMALL_BYTES * SIZE_RATIO);
    let small_time = parse_time(&small, options);
    let large_time = parse_time(&large, options);
    // Below a millisecond the ratio is mostly noise, and the parse is fast
    // whatever the ratio.
    let small_seconds = small_time.as_secs_f64().max(0.001);
    let ratio = large_time.as_secs_f64() / small_seconds;
    assert!(
        ratio < TIME_RATIO_LIMIT,
        "{name}: {} bytes took {small_time:?} and {} bytes took {large_time:?}",
        small.len(),
        large.len()
    );
}

#[test]
fn elements_on_one_line_parse_in_linear_time() {
    for mode in [Mode::Precompile, Mode::Codemod] {
        for recover in [false, true] {
            assert_linear(
                "one line",
                "",
                "<p a=\"b\">{{x}}\u{e9}</p>",
                "",
                &options(mode, recover),
            );
        }
    }
}

#[test]
fn a_long_attribute_value_parses_in_linear_time() {
    assert_linear(
        "attribute value",
        "<svg><path d=\"",
        "M10 10 L20 20 \u{1f600} ",
        "\"/></svg>",
        &options(Mode::Precompile, false),
    );
}

#[test]
fn many_errors_parse_in_linear_time_when_recovering() {
    let recovering = options(Mode::Codemod, true);
    let cases = [
        ("parse errors after comments", "{{!-- c --}}{{a b=}}\n"),
        ("invalid paths", "{{a.this}}"),
        ("unclosed mustaches", "{{a}"),
        ("comments in start tags", "<div {{!-- x --}} a"),
        ("stray end tags in unclosed elements", "<div>/></script>"),
        (
            "stray closing tags in unclosed blocks",
            "{{~#if a~}}\r\n{{/each}}",
        ),
    ];
    // Unclosed elements and blocks nest, and the tree builder recurses once
    // for each level, which needs more than the default test stack.
    std::thread::Builder::new()
        .stack_size(1 << 30)
        .spawn(move || {
            for (name, piece) in cases {
                assert_linear(name, "", piece, "", &recovering);
            }
        })
        .and_then(|thread| thread.join().map_err(|_| std::io::Error::other("failed")))
        .expect("the cases run in linear time");
}
