use std::ops::Range;

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Position {
    pub char: usize,
    pub line: usize
}

impl Position {
    pub fn from_span(source: &str, span: &Range<usize>) -> Position {
        let mut char_c = 0;
        let mut line_c = 0;

        for (byte_idx, char) in source.char_indices() {
            if byte_idx < span.start {
                if char == '\n' {
                    line_c += 1;
                    char_c = 0;
                } else {
                    char_c += 1;
                }
            } else {
                break;
            }
        }

        Position {
            line: line_c,
            char: char_c,
        }
    }
}