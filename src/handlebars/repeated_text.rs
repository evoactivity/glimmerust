use std::cell::RefCell;
use std::rc::Rc;

/// The pieces of source text that Jison shows twice in error messages, each
/// as its offset and length. Clones share one list, so that a parser
/// checkpoint does not copy it. Only the first `count` entries belong to
/// this clone. Entries after them were added by a clone that was rewound,
/// and the next push replaces them.
#[derive(Clone, Debug, Default)]
pub(crate) struct RepeatedText {
    shared: Rc<RefCell<SharedList>>,
    count: usize,
}

#[derive(Debug, Default)]
struct SharedList {
    pieces: Vec<(usize, usize)>,
    /// Whether an offset was ever pushed before a smaller one. Lookups then
    /// read the whole list instead of searching it.
    unordered: bool,
}

impl RepeatedText {
    pub(crate) fn push(&mut self, offset: usize, length: usize) {
        let mut shared = self.shared.borrow_mut();
        shared.pieces.truncate(self.count);
        if shared.pieces.last().is_some_and(|&(last, _)| last > offset) {
            shared.unordered = true;
        }
        shared.pieces.push((offset, length));
        self.count += 1;
    }

    /// The pieces whose offsets are from `start` to `end`, both included, in
    /// the order they were pushed.
    pub(crate) fn between(&self, start: usize, end: usize) -> Vec<(usize, usize)> {
        let shared = self.shared.borrow();
        let pieces = &shared.pieces[..self.count];
        let from = if shared.unordered {
            0
        } else {
            pieces.partition_point(|&(offset, _)| offset < start)
        };
        pieces[from..]
            .iter()
            .take_while(|&&(offset, _)| shared.unordered || offset <= end)
            .filter(|&&(offset, _)| (start..=end).contains(&offset))
            .copied()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rewound_clone_replaces_the_pieces_pushed_after_it() {
        let mut lexer = RepeatedText::default();
        lexer.push(1, 3);
        let checkpoint = lexer.clone();
        lexer.push(5, 3);
        assert_eq!(lexer.between(0, 9), [(1, 3), (5, 3)]);

        let mut lexer = checkpoint;
        assert_eq!(lexer.between(0, 9), [(1, 3)]);
        lexer.push(7, 3);
        assert_eq!(lexer.between(0, 9), [(1, 3), (7, 3)]);
        assert_eq!(lexer.between(2, 6), []);
    }

    #[test]
    fn pieces_out_of_order_are_all_found() {
        let mut lexer = RepeatedText::default();
        lexer.push(5, 3);
        lexer.push(1, 3);
        lexer.push(6, 3);
        assert_eq!(lexer.between(0, 5), [(5, 3), (1, 3)]);
    }
}
