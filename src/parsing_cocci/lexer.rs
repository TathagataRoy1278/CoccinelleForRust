use std::str::CharIndices;

use crate::commons::info::MINUS_DOTS;

#[derive(Clone, Debug)]
pub enum Token<'input> {
    AT(usize), //@ (line number)
    COMMA,
    DOT,       //.
    DOTS,      //...
    MinusDots, // - ...
    CommaDots, // ... , or , ... 
    LBLOCKDOT, // <..
    RBLOCKDOT, // ..>
    PIPE,
    LINEFEED,
    SEMICOLON,
    DISJLparen,
    DISJRparen,
    TWOLEFT,
    COLON,
    CODE(&'input str),
    WORD(&'input str),
}

pub type Spanned<Tok, Loc, Err> = Result<(Loc, Tok, Loc), Err>;

pub struct CocciLexer<'input> {
    stream: &'input str,
    stream_len: usize,
    code: CharIndices<'input>,
    // code: CharIndices<'input>,
    line: usize,
    col: usize,

    last: usize,

    in_header: usize,
    curr_token: Option<Token<'input>>,

    end_of_stream: bool,
}

impl<'input> CocciLexer<'input> {
    pub fn new(t: &'input str) -> CocciLexer<'input> {
        CocciLexer {
            stream: t,
            stream_len: t.len(),
            code: t.char_indices(),

            line: 0,
            col: 0,

            last: 0,

            in_header: 4,
            curr_token: None,

            end_of_stream: false,
        }
    }
}

impl<'input> Iterator for CocciLexer<'input> {
    type Item = Spanned<Token<'input>, (usize, usize), String>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.in_header > 0 {
            // Means in header
            let mut inword: bool = false;
            loop {
                self.col += 1;
                match self.code.next() {
                    Some((bytes, '@')) => {
                        self.last = bytes + 1;
                        self.in_header -= 1;
                        // if self.in_header == 0 {
                        //     let (_, ch) = self.code.next().expect("Empty Patch");
                        //     if !ch.is_whitespace() {
                        //         syntaxerror!(self.line, "No newline");
                        //     }
                        //     self.line += 1;
                        //     self.col = 0;
                        // }
                        return Some(Ok((
                            (self.line, self.col),
                            Token::AT(self.line),
                            (self.line, self.col),
                        )));
                    }
                    Some((_, ',')) => {
                        return Some(Ok(((self.line, self.col), Token::COMMA, (self.line, self.col))))
                    }
                    Some((_, '.')) => {
                        return Some(Ok(((self.line, self.col), Token::DOT, (self.line, self.col))))
                    }
                    Some((_, ';')) => {
                        return Some(Ok((
                            (self.line, self.col),
                            Token::SEMICOLON,
                            (self.line, self.col),
                        )))
                    }
                    Some((_, ':')) => {
                        return Some(Ok(((self.line, self.col), Token::COLON, (self.line, self.col))))
                    }
                    Some((bytes, '<')) if self.stream.as_bytes()[bytes + 1] as char == '<' => {
                        self.next();
                        return Some(Ok(((self.line, self.col), Token::TWOLEFT, (self.line, self.col))));
                    }
                    Some((_, '\n')) => {
                        self.col = 0;
                        self.line += 1;
                        continue;
                        // return Some(Ok((
                        //     (self.line, self.col),
                        //     Token::LINEFEED,
                        //     (self.line, self.col),
                        // )));
                    }
                    Some((_, ' ')) | Some((_, '\t')) => {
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
                        }

                        let c = self.stream.as_bytes()[bytes + 1] as char;
                        if c == ' '
                            || c == '\t'
                            || c == '@'
                            || c == ';'
                            || c == ','
                            || c == '\n'
                            || c == '.'
                            || c == ':'
                            || c == '<'
                        {
                            return Some(Ok((
                                (self.line, self.col),
                                Token::WORD(&self.stream[self.last..bytes + 1]),
                                (self.line, self.col),
                            )));
                        }
                    }
                    _ => return None,
                }
            }
        } else {
            // In actual rule, outside header
            loop {
                match &self.curr_token {
                    None => {}
                    Some(Token::DOTS) => {
                        self.code.next(); //removes .
                        self.code.next(); //removes .
                        self.col += 2;
                        self.curr_token = None;
                        return Some(Ok(((self.line, self.col), Token::DOTS, (self.line, self.col))));
                    }
                    Some(Token::RBLOCKDOT) => {
                        self.code.next(); //removes .
                        self.code.next(); //removes >
                        self.col += 2;
                        self.curr_token = None;
                        return Some(Ok(((self.line, self.col), Token::RBLOCKDOT, (self.line, self.col))));
                    }
                    Some(Token::LBLOCKDOT) => {
                        self.code.next(); //removes .
                        self.code.next(); //removes .
                        self.col += 2;
                        self.curr_token = None;
                        return Some(Ok(((self.line, self.col), Token::LBLOCKDOT, (self.line, self.col))));
                    }
                    Some(Token::MinusDots) => {
                        self.code.next(); //removes -
                        self.code.next(); //removes .
                        self.code.next(); //removes .
                        self.code.next(); //removes .
                        self.col += 4;
                        self.curr_token = None;
                        return Some(Ok((
                            (self.line, self.col),
                            Token::MinusDots,
                            (self.line, self.col),
                        )));
                    }
                    Some(Token::PIPE) => {
                        self.code.next(); //removes |
                        self.code.next(); //removes \n
                        self.col += 2;
                        self.curr_token = None;
                        return Some(Ok(((self.line, self.col), Token::PIPE, (self.line, self.col))));
                    }
                    Some(Token::DISJLparen) | Some(Token::DISJRparen) => {
                        self.code.next(); // removes ( or )
                        self.code.next(); // removes \n
                        self.col = 0;
                        let tmp = self.curr_token.as_ref().unwrap().clone();
                        self.curr_token = None;
                        return Some(Ok(((self.line, self.col), tmp, (self.line, self.col))));
                    }
                    // Some(Token::DOT) => {
                    //     self.code.next(); // removes .
                    //     self.col = 1;
                    //     self.curr_token = None;
                    //     return Some(Ok(((self.line, self.col), Token::DOT, (self.line, self.col))));
                    // }
                    _ => {
                        panic!("Should not be set to anything else")
                    }
                }

                self.col += 1;
                match self.code.next() {
                    Some((bytes, '\n')) => {
                        self.line += 1;
                        self.col = 0;

                        if bytes + 3 > self.stream_len {
                            self.end_of_stream = true;
                            return Some(Ok((
                                (self.line, self.col),
                                Token::CODE(&self.stream[self.last..]),
                                (self.line, self.col),
                            )));
                        }

                        if &self.stream[bytes..bytes + 3] == "\n(\n" {
                            let tmp = self.last;
                            self.last = bytes + 3;
                            self.curr_token = Some(Token::DISJLparen);
                            return Some(Ok((
                                (self.line, self.col),
                                Token::CODE(&self.stream[tmp..bytes]),
                                (self.line, self.col),
                            )));
                        } else if &self.stream[bytes..bytes + 3] == "\n)\n" {
                            let tmp = self.last;
                            self.last = bytes + 3;
                            self.curr_token = Some(Token::DISJRparen);
                            return Some(Ok((
                                (self.line, self.col),
                                Token::CODE(&self.stream[tmp..bytes]),
                                (self.line, self.col),
                            )));
                        } else if &self.stream[bytes..bytes + 3] == "\n|\n" {
                            let tmp = self.last;
                            self.last = bytes + 3;
                            self.curr_token = Some(Token::PIPE);
                            return Some(Ok((
                                (self.line, self.col),
                                Token::CODE(&self.stream[tmp..bytes]),
                                (self.line, self.col),
                            )));
                        } else if &self.stream[bytes..bytes + 2] == "\n@" {
                            // This delimits the next rule
                            // And goes to the loop above this one
                            // Thats why curr_token is not set
                            let tmp = self.last;
                            self.in_header = 4;
                            return Some(Ok((
                                (self.line, self.col),
                                Token::CODE(&self.stream[tmp..bytes]),
                                (self.line, self.col),
                            )));
                        }
                        // checking for - ...
                        // else {
                        //     if let Some(line) = self.stream[bytes..].lines().nth(1) {
                        //         if line == MINUS_DOTS {
                        //             let tmp = self.last;
                        //             self.last = bytes + 1 + line.len(); // \n + line
                        //             self.curr_token = Some(Token::MinusDots);
                        //             return Some(Ok((
                        //                 (self.line, self.col),
                        //                 Token::CODE(&self.stream[tmp..bytes]),
                        //                 (self.line, self.col),
                        //             )));
                        //         } else {
                        //             continue;
                        //         }
                        //     } else {
                        //         continue;
                        //     }

                        //     // let line = self.stream[bytes..].lines().next().unwrap();
                        //     // let mut split = line.split_whitespace();
                        //     // if let Some(minus) = split.next() {
                        //     //     if let Some(dots) = split.next() {
                        //     //         // Sadly let chains are still unstable
                        //     //         if !(minus == "-" && dots == "...") {
                        //     //             continue;
                        //     //         }
                        //     //         let tmp = self.last;
                        //     //         self.last = bytes + 2 + line.len(); // \n + line + \n
                        //     //         self.curr_token = Some(Token::MinusDots);
                        //     //         return Some(Ok((
                        //     //             (self.line, self.col),
                        //     //             Token::CODE(&self.stream[tmp..bytes]),
                        //     //             (self.line, self.col),
                        //     //         )));
                        //     //     } else {
                        //     //         continue;
                        //     //     }
                        //     // } else {
                        //     //     continue;
                        //     // }
                        // }
                    }
                    Some((bytes, '.')) => {
                        if bytes + 3 > self.stream_len {
                            self.end_of_stream = true;
                            return Some(Ok((
                                (self.line, self.col),
                                Token::CODE(&self.stream[self.last..]),
                                (self.line, self.col),
                            )));
                        }

                        if &self.stream[bytes..bytes + 3] == "..." {
                            let tmp = self.last;
                            self.last = bytes + 3;

                            self.curr_token = Some(Token::DOTS);
                            return Some(Ok((
                                (self.line, self.col),
                                Token::CODE(&self.stream[tmp..bytes]),
                                (self.line, self.col),
                            )));
                        } if &self.stream[bytes..bytes + 3] == "..>" {
                            let tmp = self.last;
                            self.last = bytes + 3;

                            self.curr_token = Some(Token::RBLOCKDOT);
                            return Some(Ok((
                                (self.line, self.col),
                                Token::CODE(&self.stream[tmp..bytes]),
                                (self.line, self.col),
                            )));
                        } else {
                            continue;
                        }
                    }
                    Some((bytes, '<')) => {
                        if bytes + 3 > self.stream_len {
                            self.end_of_stream = true;
                            return Some(Ok((
                                (self.line, self.col),
                                Token::CODE(&self.stream[self.last..]),
                                (self.line, self.col),
                            )));
                        }

                        if &self.stream[bytes..bytes + 3] == "<.." {
                            let tmp = self.last;
                            self.last = bytes + 3;

                            self.curr_token = Some(Token::LBLOCKDOT);
                            return Some(Ok((
                                (self.line, self.col),
                                Token::CODE(&self.stream[tmp..bytes]),
                                (self.line, self.col),
                            )));
                        } else {
                            continue;
                        }
                    }
                    Some((bytes, '-')) => {
                        if bytes + 4 > self.stream_len {
                            self.end_of_stream = true;
                            return Some(Ok((
                                (self.line, self.col),
                                Token::CODE(&self.stream[self.last..]),
                                (self.line, self.col),
                            )));
                        }

                        if &self.stream[bytes..bytes + 4] == MINUS_DOTS {
                            let tmp = self.last;
                            self.last = bytes + 4;
                            self.curr_token = Some(Token::MinusDots);
                            return Some(Ok((
                                (self.line, self.col),
                                Token::CODE(&self.stream[tmp..bytes]),
                                (self.line, self.col),
                            )));
                        } else {
                            continue;
                        }
                    }
                    Some((_, _)) => {
                        continue;
                    }
                    None => {
                        if !self.end_of_stream {
                            let ret = Some(Ok((
                                (self.line, self.col),
                                Token::CODE(&self.stream[self.last..]),
                                (self.line, self.col),
                            )));
                            self.end_of_stream = true;
                            return ret;
                        } else {
                            return None;
                        }
                    }
                }
            }
        }
    }
}
