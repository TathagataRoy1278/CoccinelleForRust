use std::str::CharIndices;

pub enum Token<'input> {
    AT, //@
    COMMA,
    DOT,  //.
    DOTS, //...
    PIPE,
    LINEFEED,
    SEMICOLON,
    DISJLparen,
    DISJRparen,
    CODE(&'input str),
    WSPACE(&'input str),
    WORD(&'input str),
}

pub type Spanned<Tok, Loc, Err> = Result<(Tok, Loc), Err>;

pub static SPECIAL_CHARS: [u8] = ['@', ',', '.', '|', ';'];

pub struct CocciLexer<'input> {
    stream: &'input str,
    code: std::iter::Peekable<CharIndices<'input>>,
    // code: CharIndices<'input>,
    line: usize,
    col: usize,

    last: usize,

    in_header: usize,
}

impl<'input> CocciLexer<'input> {
    pub fn new(t: &'input str) -> CocciLexer<'input> {
        CocciLexer {
            stream: t,
            code: t.char_indices().peekable(),

            line: 0,
            col: 0,

            last: 0,

            in_header: 4,
        }
    }
}

impl<'input> Iterator for CocciLexer<'input> {
    type Item = Spanned<Token<'input>, (usize, usize), String>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.in_header > 0 {
            let inword: bool = false;
            loop {
                self.col += 1;
                match self.code.next() {
                    Some((bytes, '@')) => {
                        self.last = bytes + 1;
                        self.in_header -= 1;
                        return Some(Ok((Token::AT, (self.line, self.col))));
                    }
                    Some((_, ',')) => return Some(Ok((Token::COMMA, (self.line, self.col)))),
                    Some((_, ';')) => return Some(Ok((Token::SEMICOLON, (self.line, self.col)))),
                    Some((bytes, ' ')) | Some((_, '\t')) => {
                        continue;
                        // if self.code.peek().unwrap_or((0, 'a')).1.is_alphanumeric() {
                        //     let token = Token::WSPACE(&self.stream[self.last..bytes + 1]);
                        //     self.last = bytes + 1;
                        //     return Some(Ok((token, (self.line, self.col))));
                        // }

                        // continue;
                    }
                    Some((bytes, _)) => {
                        if !inword {
                            self.last = bytes;
                            inword = true;
                            continue;
                        }

                        let c = self.code.peek().unwrap_or((0, '@')).1;
                        if SPECIAL_CHARS.contains(c) || c == ' ' || c == '\t' {
                            inword = false;
                            return Some(Ok((Token::WORD(&self.stream[self.last..bytes + 1]))));
                        }
                    }
                    _ => return None,
                }
            }
        } else {
            loop {
                self.col += 1;
                match self.code.next() {
                    Some((bytes, '\n')) => {
                        self.line += 1;
                        self.col = 0;
                        let next_peek = self.code.peek();
                        if next_peek.is_none() {
                            return Some(Ok((Token::CODE(&self.stream[last..]), (self.line, self.col))));
                        } else {
                            let next_peek = next_peek.unwrap().1;
                            if next_peek == '(' {
                                self.last = bytes + 2;
                                return Some(Ok((Token::DISJLparen, (self.line, 0))));
                            } else if next_peek == ')' {
                                self.last = bytes + 2;
                                return Some(Ok((Token::DISJRparen, (self.line, 0))));
                            } else {
                                continue;
                                // return Some(Ok((Token::LINEFEED, (self.line, self.col))));
                            }
                        }
                    }
                    Some((bytes, '.')) => {
                        if let Some((_, peeked)) = self.code.peek() {
                            if peeked == '.' {
                                self.code.next();
                                self.col += 1;
                                if let Some((b2, peeked)) = self.code.peek() {
                                    if peeked == '.' {
                                        self.code.next();
                                        self.last = bytes+1;
                                        return Some(Ok((Token::DOtS, (self.line))));
                                    }
                                    else {
                                        continue;
                                    }
                                }
                                else {
                                    return Some(Ok((Token::CODE(&self.stream[last..]), (self.line, self.col))));
                                }
                            } else {
                                continue;
                            }
                        }
                        else {
                            return Some(Ok((Token::CODE(&self.stream[last..]), (self.line, self.col))));
                        }
                    }
                    Some((bytes, ch)) => {
                        continue;
                    }
                }
            }
        }
    }
}
