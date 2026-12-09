//! Whitespace control, a port of `lib/whitespace-control.js` in
//! `@handlebars/parser`. It takes whitespace off content next to a `~`, and
//! takes off the rest of the line around a "standalone" block, comment or
//! partial, one that is alone on its line.

use super::ast::*;
use super::lexer::is_js_whitespace;

/// What a statement asks of the content around it.
#[derive(Default)]
struct Strip {
    open: bool,
    close: bool,
    open_standalone: bool,
    close_standalone: bool,
    inline_standalone: bool,
}

pub(crate) fn strip_whitespace(program: &mut Program, ignore_standalone: bool) {
    let mut control = WhitespaceControl {
        do_standalone: !ignore_standalone,
        root_seen: false,
    };
    control.program(program);
}

struct WhitespaceControl {
    do_standalone: bool,
    root_seen: bool,
}

impl WhitespaceControl {
    fn program(&mut self, program: &mut Program) {
        let is_root = !self.root_seen;
        self.root_seen = true;
        let body = &mut program.body;

        for index in 0..body.len() {
            let Some(strip) = self.statement(&mut body[index]) else {
                continue;
            };

            let prev_whitespace = is_prev_whitespace(body, Some(index), is_root);
            let next_whitespace = is_next_whitespace(body, Some(index), is_root);
            let open_standalone = strip.open_standalone && prev_whitespace;
            let close_standalone = strip.close_standalone && next_whitespace;
            let inline_standalone = strip.inline_standalone && prev_whitespace && next_whitespace;

            if strip.close {
                omit_right(body, Some(index), true);
            }
            if strip.open {
                omit_left(body, Some(index), true);
            }

            if self.do_standalone && inline_standalone {
                omit_right(body, Some(index), false);
                if omit_left(body, Some(index), false) {
                    // Keep the indent of a standalone partial.
                    if let Statement::Content(previous) = &body[index - 1] {
                        let indent = trailing_spaces_and_tabs(&previous.original).to_owned();
                        if let Statement::Partial(partial) = &mut body[index] {
                            partial.indent = indent;
                        }
                    }
                }
            }
            if self.do_standalone && open_standalone {
                if let Some(program) = primary_program(&mut body[index]) {
                    omit_right(&mut program.body, None, false);
                }
                omit_left(body, Some(index), false);
            }
            if self.do_standalone && close_standalone {
                omit_right(body, Some(index), false);
                if let Some(program) = last_program(&mut body[index]) {
                    omit_left(&mut program.body, None, false);
                }
            }
        }
    }

    fn statement(&mut self, statement: &mut Statement) -> Option<Strip> {
        match statement {
            Statement::Mustache(mustache) => Some(Strip {
                open: mustache.strip.open,
                close: mustache.strip.close,
                ..Strip::default()
            }),
            Statement::Block(block) => Some(self.block(
                &mut block.program,
                &mut block.inverse,
                block.open_strip,
                block.inverse_strip.unwrap_or_default(),
                block.close_strip.unwrap_or_default(),
            )),
            Statement::PartialBlock(block) => {
                let mut program = Some(std::mem::replace(&mut block.program, empty_program()));
                let strip = self.block(
                    &mut program,
                    &mut None,
                    block.open_strip,
                    StripFlags::default(),
                    block.close_strip,
                );
                block.program = program.expect("the program was put back");
                Some(strip)
            }
            Statement::Partial(PartialStatement { strip, .. })
            | Statement::Comment(CommentStatement { strip, .. }) => Some(Strip {
                open: strip.open,
                close: strip.close,
                inline_standalone: true,
                ..Strip::default()
            }),
            Statement::Content(_) => None,
            // Invalid text is not whitespace, and it has no `~`.
            Statement::Invalid(_) => Some(Strip::default()),
        }
    }

    fn block(
        &mut self,
        program: &mut Option<Program>,
        inverse: &mut Option<Program>,
        open_strip: StripFlags,
        inverse_strip: StripFlags,
        close_strip: StripFlags,
    ) -> Strip {
        if let Some(program) = program {
            self.program(program);
        }
        if let Some(inverse) = inverse {
            self.program(inverse);
        }

        // `main` is `block.program || block.inverse`, and `inverse` is
        // `block.program && block.inverse`.
        let (main, inverse) = match (program.as_mut(), inverse.as_mut()) {
            (Some(program), inverse) => (program, inverse),
            (None, Some(inverse)) => (inverse, None),
            (None, None) => return Strip::default(),
        };

        // In an `{{else if}}` chain, the program of the first `{{else if}}`
        // block. Upstream also looks for the last inverse of the chain, but
        // the way it walks the chain always gives this same program.
        let first_inverse = inverse.map(|inverse| {
            if inverse.chained {
                first_chained_program(inverse)
            } else {
                inverse
            }
        });

        let strip = Strip {
            open: open_strip.open,
            close: close_strip.close,
            open_standalone: is_next_whitespace(&main.body, None, false),
            close_standalone: is_prev_whitespace(
                &first_inverse.as_deref().unwrap_or(main).body,
                None,
                false,
            ),
            inline_standalone: false,
        };

        if open_strip.close {
            omit_right(&mut main.body, None, true);
        }

        if let Some(first_inverse) = first_inverse {
            if inverse_strip.open {
                omit_left(&mut main.body, None, true);
            }
            if inverse_strip.close {
                omit_right(&mut first_inverse.body, None, true);
            }
            if close_strip.open {
                omit_left(&mut first_inverse.body, None, true);
            }

            // A standalone `{{else}}`.
            if self.do_standalone
                && is_prev_whitespace(&main.body, None, false)
                && is_next_whitespace(&first_inverse.body, None, false)
            {
                omit_left(&mut main.body, None, false);
                omit_right(&mut first_inverse.body, None, false);
            }
        } else if close_strip.open {
            omit_left(&mut main.body, None, true);
        }

        strip
    }
}

/// The program of the block in a chained program.
fn first_chained_program(chain: &mut Program) -> &mut Program {
    match chain.body.first_mut() {
        Some(Statement::Block(BlockStatement {
            program: Some(program),
            ..
        })) => program,
        _ => unreachable!("a chained program holds one block with a program"),
    }
}

fn empty_program() -> Program {
    Program {
        body: Vec::new(),
        block_params: None,
        chained: false,
        loc: None,
    }
}

/// `current.program || current.inverse`
fn primary_program(statement: &mut Statement) -> Option<&mut Program> {
    match statement {
        Statement::Block(block) => block.program.as_mut().or(block.inverse.as_mut()),
        Statement::PartialBlock(block) => Some(&mut block.program),
        _ => None,
    }
}

/// `current.inverse || current.program`
fn last_program(statement: &mut Statement) -> Option<&mut Program> {
    match statement {
        Statement::Block(block) => block.inverse.as_mut().or(block.program.as_mut()),
        Statement::PartialBlock(block) => Some(&mut block.program),
        _ => None,
    }
}

fn content_original(statement: Option<&Statement>) -> Option<&str> {
    match statement {
        Some(Statement::Content(content)) => Some(&content.original),
        _ => None,
    }
}

fn trailing_whitespace(text: &str) -> &str {
    &text[text.trim_end_matches(is_js_whitespace).len()..]
}

fn leading_whitespace(text: &str) -> &str {
    &text[..text.len() - text.trim_start_matches(is_js_whitespace).len()]
}

fn trailing_spaces_and_tabs(text: &str) -> &str {
    &text[text.trim_end_matches([' ', '\t']).len()..]
}

/// Whether the statement before `index` (or the last statement) is content
/// that ends with a newline and whitespace.
fn is_prev_whitespace(body: &[Statement], index: Option<usize>, is_root: bool) -> bool {
    let index = index.unwrap_or(body.len());
    let Some(previous) = index.checked_sub(1).and_then(|i| body.get(i)) else {
        return is_root;
    };
    let has_sibling = index >= 2;
    let Some(original) = content_original(Some(previous)) else {
        return false;
    };
    let whitespace = trailing_whitespace(original);
    if has_sibling || !is_root {
        // /\r?\n\s*?$/
        whitespace.contains('\n')
    } else {
        // /(^|\r?\n)\s*?$/
        whitespace.contains('\n') || whitespace.len() == original.len()
    }
}

/// Whether the statement after `index` (or the first statement) is content
/// that starts with whitespace and a newline.
fn is_next_whitespace(body: &[Statement], index: Option<usize>, is_root: bool) -> bool {
    let next_index = index.map_or(0, |i| i + 1);
    let Some(next) = body.get(next_index) else {
        return is_root;
    };
    let has_sibling = body.len() > next_index + 1;
    let Some(original) = content_original(Some(next)) else {
        return false;
    };
    let whitespace = leading_whitespace(original);
    if has_sibling || !is_root {
        // /^\s*?\r?\n/
        whitespace.contains('\n')
    } else {
        // /^\s*?(\r?\n|$)/
        whitespace.contains('\n') || whitespace.len() == original.len()
    }
}

/// Takes whitespace off the start of the content after `index`, or of the
/// first statement. With `multiple`, all of it; otherwise spaces and tabs and
/// one line break.
fn omit_right(body: &mut [Statement], index: Option<usize>, multiple: bool) {
    let target = index.map_or(0, |i| i + 1);
    let Some(Statement::Content(content)) = body.get_mut(target) else {
        return;
    };
    if !multiple && content.right_stripped {
        return;
    }
    let value = &content.value;
    let stripped = if multiple {
        value.trim_start_matches(is_js_whitespace)
    } else {
        // /^[ \t]*\r?\n?/
        let rest = value.trim_start_matches([' ', '\t']);
        let rest = rest.strip_prefix('\r').unwrap_or(rest);
        rest.strip_prefix('\n').unwrap_or(rest)
    };
    let changed = stripped.len() != value.len();
    content.value = stripped.to_owned();
    content.right_stripped = changed;
}

/// Takes whitespace off the end of the content before `index`, or of the
/// last statement. With `multiple`, all of it; otherwise spaces and tabs.
/// Returns whether anything was taken off.
fn omit_left(body: &mut [Statement], index: Option<usize>, multiple: bool) -> bool {
    let target = match index {
        Some(index) => index.checked_sub(1),
        None => body.len().checked_sub(1),
    };
    let Some(Statement::Content(content)) = target.and_then(|target| body.get_mut(target)) else {
        return false;
    };
    if !multiple && content.left_stripped {
        return false;
    }
    let value = &content.value;
    let stripped = if multiple {
        value.trim_end_matches(is_js_whitespace)
    } else {
        value.trim_end_matches([' ', '\t'])
    };
    let changed = stripped.len() != value.len();
    content.value = stripped.to_owned();
    content.left_stripped = changed;
    changed
}
