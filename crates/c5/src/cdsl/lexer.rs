use crate::error::{Error, ErrorKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Indent,
    Dedent,
    Newline,
    Eof,
    Word(String),
    Quoted(String),
    Desc(String),
    LBracket,
    RBracket,
    LParen,
    RParen,
    Colon,
    Comma,
    Hash,
    Star,
    ReluctantStar,
    Plus,
    Minus,
    Arrow,
    RemoveArrow,
    ArchetypeArrow(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub line: usize,
    pub start: usize,
    pub end: usize,
}

pub fn tokenize(input: &str) -> Result<Vec<Token>, Error> {
    let mut tokens = Vec::new();
    let mut indent_stack: Vec<usize> = vec![0];
    let mut indent_char: Option<char> = None;

    let mut offset = 0usize;
    let stripped = input.strip_prefix('\u{feff}').map_or(input, |rest| {
        offset = '\u{feff}'.len_utf8();
        rest
    });

    let mut line_num = 0usize;
    for raw_line in stripped.split('\n') {
        line_num += 1;
        let line_start = offset;
        let line_len = raw_line.len();
        offset += line_len + 1;

        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let line_end = line_start + line.len();

        let (indent, content_rel, kind_char) = measure_indent(line, line_num)?;
        let content = &line[content_rel..];
        if content.is_empty() || content.starts_with("//") {
            continue;
        }

        if let Some(ch) = kind_char {
            if let Some(prev) = indent_char {
                if prev != ch {
                    return Err(Error::new(
                        ErrorKind::InvalidIndentation,
                        line_num,
                        content,
                        "mixed tabs and spaces across lines",
                    ));
                }
            } else {
                indent_char = Some(ch);
            }
        }

        let current_indent = *indent_stack.last().unwrap_or(&0);
        if indent > current_indent {
            indent_stack.push(indent);
            tokens.push(Token {
                kind: TokenKind::Indent,
                line: line_num,
                start: line_start,
                end: line_start + content_rel,
            });
        } else if indent < current_indent {
            while let Some(&top) = indent_stack.last() {
                if top > indent {
                    indent_stack.pop();
                    tokens.push(Token {
                        kind: TokenKind::Dedent,
                        line: line_num,
                        start: line_start,
                        end: line_start + content_rel,
                    });
                } else {
                    break;
                }
            }
            if indent_stack.last().copied() != Some(indent) {
                return Err(Error::new(
                    ErrorKind::InvalidIndentation,
                    line_num,
                    content,
                    "inconsistent indentation level",
                ));
            }
        }

        lex_line(
            input,
            line_start + content_rel,
            line_end,
            line_num,
            &mut tokens,
        )?;
        tokens.push(Token {
            kind: TokenKind::Newline,
            line: line_num,
            start: line_end,
            end: line_end,
        });
    }

    let eof_pos = input.len();
    let eof_line = line_num.max(1);
    while indent_stack.len() > 1 {
        indent_stack.pop();
        tokens.push(Token {
            kind: TokenKind::Dedent,
            line: eof_line,
            start: eof_pos,
            end: eof_pos,
        });
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        line: eof_line,
        start: eof_pos,
        end: eof_pos,
    });

    Ok(tokens)
}

fn measure_indent(line: &str, line_num: usize) -> Result<(usize, usize, Option<char>), Error> {
    let mut count = 0usize;
    let mut char_kind: Option<char> = None;

    for (idx, ch) in line.char_indices() {
        match ch {
            ' ' | '\t' => {
                if let Some(prev) = char_kind {
                    if prev != ch {
                        return Err(Error::new(
                            ErrorKind::InvalidIndentation,
                            line_num,
                            line.trim(),
                            "mixed tabs and spaces on the same line",
                        ));
                    }
                } else {
                    char_kind = Some(ch);
                }
                count += 1;
            }
            _ => return Ok((count, idx, char_kind)),
        }
    }

    Ok((count, line.len(), char_kind))
}

fn lex_line(
    input: &str,
    start: usize,
    end: usize,
    line_num: usize,
    tokens: &mut Vec<Token>,
) -> Result<(), Error> {
    let bytes = input.as_bytes();
    let mut pos = start;
    let mut after_space = true;

    while pos < end {
        let b = bytes[pos];
        if b == b' ' || b == b'\t' {
            pos += 1;
            after_space = true;
            continue;
        }

        if after_space && pos + 1 < end && bytes[pos] == b'/' && bytes[pos + 1] == b'/' {
            break;
        }

        if b == b'|' {
            let desc_start = pos + 1;
            let text = input[desc_start..end].trim().to_owned();
            tokens.push(Token {
                kind: TokenKind::Desc(text),
                line: line_num,
                start: pos,
                end,
            });
            break;
        }

        if b == b'"' {
            let (quoted, next_pos) = lex_quoted(input, pos, end, line_num)?;
            tokens.push(Token {
                kind: TokenKind::Quoted(quoted),
                line: line_num,
                start: pos,
                end: next_pos,
            });
            pos = next_pos;
            after_space = false;
            continue;
        }

        if b == b'-'
            && let Some((kind, next_pos)) = lex_arrow(input, pos, end)
        {
            tokens.push(Token {
                kind,
                line: line_num,
                start: pos,
                end: next_pos,
            });
            pos = next_pos;
            after_space = false;
            continue;
        }

        let prev_is_sign = matches!(
            tokens.last().map(|t| &t.kind),
            Some(TokenKind::Plus | TokenKind::Minus)
        );
        if b == b'#' && (after_space || prev_is_sign) {
            tokens.push(Token {
                kind: TokenKind::Hash,
                line: line_num,
                start: pos,
                end: pos + 1,
            });
            pos += 1;
            after_space = false;
            continue;
        }

        if after_space && b == b'*' {
            if pos + 1 < end && bytes[pos + 1] == b'?' {
                tokens.push(Token {
                    kind: TokenKind::ReluctantStar,
                    line: line_num,
                    start: pos,
                    end: pos + 2,
                });
                pos += 2;
            } else {
                tokens.push(Token {
                    kind: TokenKind::Star,
                    line: line_num,
                    start: pos,
                    end: pos + 1,
                });
                pos += 1;
            }
            after_space = false;
            continue;
        }

        if after_space && b == b'+' {
            tokens.push(Token {
                kind: TokenKind::Plus,
                line: line_num,
                start: pos,
                end: pos + 1,
            });
            pos += 1;
            after_space = false;
            continue;
        }

        if after_space && b == b'-' {
            tokens.push(Token {
                kind: TokenKind::Minus,
                line: line_num,
                start: pos,
                end: pos + 1,
            });
            pos += 1;
            after_space = false;
            continue;
        }

        let single = match b {
            b'[' => Some(TokenKind::LBracket),
            b']' => Some(TokenKind::RBracket),
            b'(' => Some(TokenKind::LParen),
            b')' => Some(TokenKind::RParen),
            b':' => Some(TokenKind::Colon),
            b',' => Some(TokenKind::Comma),
            _ => None,
        };
        if let Some(kind) = single {
            tokens.push(Token {
                kind,
                line: line_num,
                start: pos,
                end: pos + 1,
            });
            pos += 1;
            after_space = false;
            continue;
        }

        let word_start = pos;
        let mut in_url = false;
        while pos < end {
            let cur = bytes[pos];
            if !cur.is_ascii() {
                pos += utf8_char_len(input, pos, end);
                continue;
            }
            if cur == b' ' || cur == b'\t' || cur == b'|' || cur == b']' || cur == b')' {
                break;
            }
            if !in_url {
                if cur == b'"' || cur == b'[' || cur == b'(' || cur == b',' {
                    break;
                }
                if cur == b':' {
                    if pos + 2 < end && bytes[pos + 1] == b'/' && bytes[pos + 2] == b'/' {
                        in_url = true;
                        pos += 3;
                        continue;
                    }
                    break;
                }
                if cur == b'-' && lex_arrow(input, pos, end).is_some() {
                    break;
                }
            }
            pos += 1;
        }

        if pos == word_start {
            return Err(Error::new(
                ErrorKind::UnexpectedToken,
                line_num,
                &input[pos..end],
                "unexpected character",
            ));
        }

        tokens.push(Token {
            kind: TokenKind::Word(input[word_start..pos].to_owned()),
            line: line_num,
            start: word_start,
            end: pos,
        });
        after_space = false;
    }

    Ok(())
}

fn lex_quoted(
    input: &str,
    start: usize,
    end: usize,
    line_num: usize,
) -> Result<(String, usize), Error> {
    let mut out = String::new();
    let mut chars = input[start + 1..end].char_indices();

    while let Some((idx, ch)) = chars.next() {
        match ch {
            '"' => return Ok((out, start + 1 + idx + 1)),
            '\\' => {
                let Some((_, escaped)) = chars.next() else {
                    return Err(Error::new(
                        ErrorKind::UnterminatedString,
                        line_num,
                        &input[start..end],
                        "unterminated escape sequence in string",
                    ));
                };
                match escaped {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    '\\' => out.push('\\'),
                    '"' => out.push('"'),
                    other => out.push(other),
                }
            }
            other => out.push(other),
        }
    }

    Err(Error::new(
        ErrorKind::UnterminatedString,
        line_num,
        &input[start..end],
        "unterminated string literal",
    ))
}

fn utf8_char_len(input: &str, pos: usize, end: usize) -> usize {
    input[pos..end].chars().next().map_or(1, char::len_utf8)
}

fn lex_arrow(input: &str, pos: usize, end: usize) -> Option<(TokenKind, usize)> {
    if pos >= end || input.as_bytes()[pos] != b'-' {
        return None;
    }
    let rest = &input[pos..end];
    if rest.starts_with("->") {
        return Some((TokenKind::Arrow, pos + 2));
    }
    if rest.starts_with("-/>") {
        return Some((TokenKind::RemoveArrow, pos + 3));
    }
    if let Some(after_dashes) = rest.strip_prefix("--")
        && let Some(arrow_offset) = after_dashes.find("->")
    {
        let candidate = &after_dashes[..arrow_offset];
        if is_valid_ident(candidate) {
            return Some((
                TokenKind::ArchetypeArrow(candidate.to_owned()),
                pos + 2 + arrow_offset + 2,
            ));
        }
    }
    None
}

pub fn is_valid_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}
