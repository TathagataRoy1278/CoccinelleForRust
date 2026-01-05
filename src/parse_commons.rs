// Common parsing utilities and types

use crate::parsing_cocci::ast0::Snode;

/// Attempts to parse a macro invocation from a string
/// macro_str: The string containing the macro invocation
/// delims: The delimiters used in the macro in order of precedence
pub fn try_parse_macro(macro_str: &str, delims: &[&str]) -> Snode {
    // If this function has been called it means that we cannot parse the
    // macro as a normal expression. We will try to split it by the
    // delimiters and parse the parts separately.

    for delim in delims {
        let substring_parts = macro_str.split(delim);
        
    }
    todo!("Macro parsing not yet implemented")
}

