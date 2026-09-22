// SPDX-License-Identifier: GPL-2.0

use ra_ide::Edition;
use ra_parser::SyntaxKind;

#[derive(Clone, PartialEq)]
pub struct PositionInfo {
    pub line_start: usize,
    pub line_end: usize,
    pub logical_start: usize,
    pub logical_end: usize,
    pub column: usize,
    pub offset: usize,
}

impl PositionInfo {
    pub fn new(
        line_start: usize,
        line_end: usize,
        logical_start: usize,
        logical_end: usize,
        column: usize,
        offset: usize,
    ) -> PositionInfo {
        PositionInfo {
            line_start: line_start,
            line_end: line_end,
            logical_start: logical_start,
            logical_end: logical_end,
            column: column,
            offset: offset,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct ParseInfo {
    str: String,
    pub charstart: usize,
    pub charend: usize,

    pub sline: usize,
    pub eline: usize,
    column: usize,
    file: String,
}

impl ParseInfo {
    pub fn new(
        str: String,
        charstart: usize,
        charend: usize,
        sline: usize,
        eline: usize,
        col: usize,
        file: String,
    ) -> ParseInfo {
        ParseInfo {
            str: str,
            charstart: charstart,
            charend: charend,
            sline: sline,
            eline: eline,
            column: col,
            file: file,
        }
    }

    pub fn getempty() -> ParseInfo {
        ParseInfo {
            str: String::new(),
            charstart: 0,
            charend: 0,
            sline: 0,
            eline: 0,
            column: 0,
            file: String::new(),
        }
    }

    pub fn subtract(&mut self, info: &Self) {
        self.charstart -= info.charstart;
        self.charend -= info.charstart;
        self.sline -= info.sline;
        self.eline -= info.sline;
    }

    pub fn add(&mut self, info: &Self) {
        self.charstart += info.charstart;
        self.charend += info.charstart;
        self.sline += info.sline;
        self.eline += info.sline;
    }

    pub fn set(&mut self, info: &Self) {
        self.charstart = info.charstart;
        self.charend = info.charend;
        self.sline = info.sline;
        self.eline = info.eline;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Modkind {
    Minus,
    Plus,
    Star,
    Context,
    FakeMod, // For FakeData::ModFake s
}

impl Modkind {
    pub fn is_context(&self) -> bool {
        match self {
            Modkind::Minus | Modkind::Plus | Modkind::Star | Modkind::FakeMod => false,
            Modkind::Context => true,
        }
    }
}

pub enum ParseError {
    TARGETERROR(String, String),
    //This means there has been an error in parsing the target file
    //It contains the error, the unparsed file
    RULEERROR(String, String, String), //This means there is an error after transformation
                                       //It contains the rulename, error, the unparsed file
}

pub const MINUS_MOD_START: &str = "/*_COCCI_-s_COCCI_*/";
pub const MINUS_MOD_END: &str = "/*_COCCI_-e_COCCI_*/";

pub const PLUS_MOD_START: &str = "/*_COCCI_+s_COCCI_*/";
pub const PLUS_MOD_END: &str = "/*_COCCI_+e_COCCI_*/";

pub const WILDCARD_NAME: &str = "COCCI_DOT_DOT_DOTS";
pub const WILDCARD: &str = "/*COCCI_DOT_DOT_DOTS*/";
pub const MINUS_DOTS: &str = "-...";

pub const COCCI_DISJ_NAME: &str = "__COCCI_DISJ__!";
pub const COCCI_DISJ_ID: &str = "__COCCI_DISJ__";
pub const COCCI_DISJ_DELIM: &str = "_COCCI___DELIM___COCCI_";

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Unknown;

pub const L_BROS: [SyntaxKind; 4] = [
    SyntaxKind::L_BRACK,
    SyntaxKind::L_ANGLE,
    SyntaxKind::L_CURLY,
    SyntaxKind::L_PAREN,
];

pub const R_BROS: [SyntaxKind; 4] = [
    SyntaxKind::R_BRACK,
    SyntaxKind::R_ANGLE,
    SyntaxKind::R_CURLY,
    SyntaxKind::R_PAREN,
];

pub const EDITION: Edition = Edition::Edition2024;

#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum DebugInfo {
    off,
    concise,
    all
}