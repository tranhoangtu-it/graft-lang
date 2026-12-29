//! Read-only data: text literals, lists and other words that constants are made of.

use std::collections::HashMap;

use crate::ir::Cell;

/// The data of one function or table, each piece only once.
#[derive(Default)]
pub(crate) struct Data {
    pub(crate) bytes: Vec<u8>,
    /// Words in `bytes` that hold addresses, and how far into `bytes` they point.
    pub(crate) pointers: Vec<(usize, usize)>,
    /// Offset in `bytes` of each text object already emitted.
    texts: HashMap<String, usize>,
    /// The same for lists and other words.
    objects: HashMap<Cell, usize>,
}

impl Data {
    /// Offset in the data of the text object for `text`, emitted on
    /// first use.
    pub(crate) fn text_object(&mut self, text: &str) -> usize {
        if let Some(&at) = self.texts.get(text) {
            return at;
        }
        // The word before it is the room a `string` has: none, so it is never
        // written to.
        self.bytes.extend_from_slice(&[0; 8]);
        let at = self.bytes.len();
        push_text(&mut self.bytes, text);
        self.texts.insert(text.to_string(), at);
        at
    }

    /// Offset in the data of what a cell is the address of, emitted
    /// on first use.
    pub(crate) fn object(&mut self, cell: &Cell) -> usize {
        if let Some(&at) = self.objects.get(cell) {
            return at;
        }
        let at = match cell {
            Cell::Text(t) => return self.text_object(t),
            Cell::List(len, cells) => {
                // Like a text it has no room, so nobody writes to it or frees it.
                let head = [Cell::Word(0), Cell::Word(*len)];
                self.words(&[&head, cells.as_slice()]) + 8
            }
            Cell::Words(cells) => self.words(&[cells]),
            Cell::Word(v) => self.words(&[&[Cell::Word(*v)]]),
        };
        self.objects.insert(cell.clone(), at);
        at
    }

    /// Emits words one after the other, after what they point to.
    fn words(&mut self, parts: &[&[Cell]]) -> usize {
        let words: Vec<Result<i64, usize>> = parts
            .iter()
            .flat_map(|p| p.iter())
            .map(|c| match c {
                Cell::Word(v) => Ok(*v),
                other => Err(self.object(other)),
            })
            .collect();
        let at = self.bytes.len();
        for word in words {
            if let Err(target) = word {
                self.pointers.push((self.bytes.len(), target));
            }
            self.bytes
                .extend_from_slice(&word.unwrap_or(0).to_le_bytes());
        }
        at
    }
}

/// Appends a text object: the length, the bytes, zeros up to a multiple of 8.
pub(crate) fn push_text(data: &mut Vec<u8>, text: &str) {
    data.extend_from_slice(&(text.len() as u64).to_le_bytes());
    data.extend_from_slice(text.as_bytes());
    data.resize(data.len().next_multiple_of(8), 0);
}
