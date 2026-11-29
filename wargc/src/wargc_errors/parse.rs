use std::path::PathBuf;
use colored::{ColoredString, Colorize};
use crate::wargc_ast::lexer::Token;
use crate::wargc_errors::error::Error;

pub struct ParseError<'src> {
    pub src: &'src str,
    pub file_path: PathBuf,
    pub line: usize,
    pub char: usize,
    pub length: usize,
    pub kind: ParseErrorKind<'src>,
}

pub enum ParseErrorKind<'src> {
    NumberLiteralNotParsable,
    UnknownCharacterEscape(char),
    UnknownToken(&'src Token),
    UnexpectedToken(&'src Token),
    ExpectedToken(&'src str),
    IncompleteExpression,
    ExpressionNotConstructable,
    InvalidImportPlacement,
    ForbiddenName(&'src str),
}

impl<'src> Error for ParseError<'src> {
    fn throw(&self) -> ! {
        let err_line_content: String = self.src
            .lines()
            .nth(self.line)
            .unwrap_or("")
            .to_string();

        let underline = " ".repeat(self.char + 7) + "-" + &"^".repeat(self.length) + "-";

        eprintln!("\n{} ~ {:0>2}:{:0>2}", self.file_path.display(), self.line + 1, self.char + 1);
        eprintln!("{:0>5} | {err_line_content}", self.line + 1);
        eprintln!("{}", underline.bright_red());

        let msg = match &self.kind {
            ParseErrorKind::UnknownCharacterEscape(char) => {
                format!("{}: unknown character escape: '{char}'", error_label())
            },

            ParseErrorKind::InvalidImportPlacement => {
                format!("{}: an import declaration can only be used at the top level of a module.", error_label())
            }

            ParseErrorKind::ExpressionNotConstructable => {
                format!("{}: keyword 'new' used with an unconstructable expression", error_label())
            },

            ParseErrorKind::NumberLiteralNotParsable => {
                format!("{}: number literal not parsable", error_label())
            },

            ParseErrorKind::UnknownToken(token) => {
                format!("{}: unknown token '{}'", error_label(), token.original_slice(self.src))
            },

            ParseErrorKind::UnexpectedToken(token) => {
                format!("{}: unexpected token: '{}'", error_label(), token.original_slice(self.src))
            },

            ParseErrorKind::ExpectedToken(str) => {
                format!("{}: expected token: '{}'", error_label(), str)
            },

            ParseErrorKind::IncompleteExpression => {
                format!("{}: incomplete expression", error_label())
            },

            ParseErrorKind::ForbiddenName(name) => {
                format!("{}: '{}' cannot be used as as a self-declared symbol name", error_label(), name)
            }
        };

        eprintln!("{msg}");
        std::process::exit(16);

        fn error_label() -> ColoredString {
            "error".bold().red()
        }
    }
}

