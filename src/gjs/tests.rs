use super::*;

fn find(source: &str, kind: FileKind) -> Vec<(TagKind, &str, &str)> {
    let (tags, _) = find_template_tags(source, kind);
    tags.iter()
        .map(|tag| {
            (
                tag.kind,
                &source[tag.start..tag.end],
                &source[tag.content_start..tag.content_end],
            )
        })
        .collect()
}

#[test]
fn finds_tags_in_both_positions() {
    let source = "const a = <template>a</template>;\nclass B {\n  <template>{{b}}</template>\n}\n";
    assert_eq!(
        find(source, FileKind::Gjs),
        vec![
            (TagKind::Expression, "<template>a</template>", "a"),
            (TagKind::ClassMember, "<template>{{b}}</template>", "{{b}}"),
        ]
    );
}

#[test]
fn finds_tags_in_typescript() {
    let source = "const a: number = 1;\nexport default <template>x</template>\n";
    assert_eq!(
        find(source, FileKind::Gts),
        vec![(TagKind::Expression, "<template>x</template>", "x")]
    );
}

#[test]
fn keeps_finding_tags_after_a_javascript_error() {
    let source = "let x = ;\nconst a = <template>a</template>;\n";
    let (tags, errors) = find_template_tags(source, FileKind::Gjs);
    assert_eq!(tags.len(), 1);
    assert!(tags[0].closed);
    assert_eq!(errors.len(), 1);
    assert_eq!(&source[errors[0].start..errors[0].end], ";");
}

#[test]
fn marks_a_tag_with_no_closing_tag() {
    let source = "const a = <template>{{a}}";
    let (tags, errors) = find_template_tags(source, FileKind::Gjs);
    assert_eq!(tags.len(), 1);
    assert!(!tags[0].closed);
    assert_eq!(tags[0].end, source.len());
    assert!(!errors.is_empty());
}

#[test]
fn parses_each_template_with_recovery() {
    let source = "<template><div></template>\nconst b = <template>{{b}}</template>;\n";
    let parsed = parse_file(source, FileKind::Gjs);
    assert_eq!(parsed.templates.len(), 2);
    let first_errors = parsed.templates[0].errors.as_ref().map_or(0, Vec::len);
    assert_eq!(first_errors, 1);
    assert_eq!(parsed.templates[1].body.len(), 1);
    assert_eq!(parsed.find_tag(parsed.tags[1].start), Some(1));
    assert!(parsed.errors.is_empty());
}

#[test]
fn chooses_the_kind_from_the_file_name() {
    for name in ["a/b.gjs", "b.js", "b.mjs", "b.cjs"] {
        assert_eq!(
            FileKind::for_filename(Some(name)),
            Ok(FileKind::Gjs),
            "{name}"
        );
    }
    for name in ["a/b.gts", "b.ts", "b.mts", "b.cts"] {
        assert_eq!(
            FileKind::for_filename(Some(name)),
            Ok(FileKind::Gts),
            "{name}"
        );
    }
    assert_eq!(FileKind::for_filename(Some("a/b.hbs")), Ok(FileKind::Hbs));
}

#[test]
fn parses_an_hbs_file_as_one_template() {
    let source = "<p>{{a}}</p>\nconst x = 1;";
    let parsed = parse_file(source, FileKind::Hbs);
    assert!(parsed.errors.is_empty());
    assert_eq!(parsed.tags.len(), 1);
    assert_eq!(
        (parsed.tags[0].start, parsed.tags[0].end),
        (0, source.len())
    );
    assert_eq!(
        (parsed.tags[0].content_start, parsed.tags[0].content_end),
        (0, source.len())
    );
    assert_eq!(parsed.templates[0].body.len(), 2);
}

#[test]
fn rejects_other_and_missing_file_names() {
    for name in ["image.jpg", "Makefile", ""] {
        let error = FileKind::for_filename(Some(name)).unwrap_err();
        assert_eq!(error.filename.as_deref(), Some(name));
        let message = error.to_string();
        assert!(message.contains(".gjs, .js, .mjs or .cjs"), "{message}");
        assert!(message.contains(".gts, .ts, .mts or .cts"), "{message}");
        assert!(message.contains(".hbs"), "{message}");
        assert!(message.ends_with(&format!("got {name:?}")), "{message}");
    }
    let error = FileKind::for_filename(None).unwrap_err();
    assert!(error.to_string().ends_with("got no filename"));
}
