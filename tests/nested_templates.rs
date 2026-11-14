use glimmerust::scan_content;

// The opening tags that swc's lexer reads as content tags in
// `nested-templates.gjs`, by line, and the line of each one's closing tag.
#[test]
fn nested_templates_file() {
    let source = include_str!("nested-templates.gjs");
    let line_of = |offset: usize| source[..offset].matches('\n').count() + 1;
    let line_start = |line: usize| {
        source
            .split_inclusive('\n')
            .take(line - 1)
            .map(str::len)
            .sum::<usize>()
    };

    for (open_line, close_line) in [(1, 3), (8, 18), (21, 28)] {
        let start = line_start(open_line)
            + source[line_start(open_line)..].find("<template>").unwrap()
            + "<template>".len();
        let end = start + scan_content(&source[start..], "template").unwrap();
        assert_eq!(
            line_of(end),
            close_line,
            "the template on line {open_line} should end on line {close_line}"
        );
        assert!(source[end..].starts_with("</template>"));
    }
}
