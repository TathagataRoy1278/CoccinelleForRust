# Plan to Add `<... ...>` Construct to Coccinelle for Rust

## 1. Lexer Updates (`src/parsing_cocci/lexer.rs`)
We need to add token variants to represent the opening `<...` and closing `...>` sequences.
- Add `LDOTS` and `RDOTS` to the `Token<'input>` enum.
- Update the `Lexer` iterator logic to detect `<...` and yield `Token::LDOTS`.
- Update the `Lexer` iterator logic to detect `...>` and yield `Token::RDOTS`.

## 2. AST Representation (`src/parsing_cocci/smpl_grammar.rs`)
Since this block contains an opening and a closing, and can contain arbitrary patch content (like disjunctions), the easiest representation is to add a new variant to `DisjElem`.
- Update `pub enum DisjElem`:
  ```rust
  pub enum DisjElem {
      Mod(ModType),
      Disj(Option<usize>, Vec<DisjBranch>),
      Nest(Vec<DisjElem>), // New Nest block containing <... ...>
  }
  ```

## 3. Grammar Updates (`src/smpl_grammar.lalrpop`)
We need to wire the new tokens to the LALRPOP parser and create a rule for parsing the inner body.
- Map the new tokens in the `extern` block:
  ```lalrpop
  "LDOTS" => Token::LDOTS,
  "RDOTS" => Token::RDOTS,
  ```
- Define a new parser rule for the nest block (similar to `Disji`):
  ```lalrpop
  Nest: DisjElem = {
      "LDOTS" <g:Glob> "RDOTS" => DisjElem::Nest(g),
  }
  ```
- Add the `Nest` rule directly to the `Glob` or root recursive structure so it can be parsed alongside `Mods` and `Disji`.

## 4. Hooking it Up in parsing/AST mappings (`src/parsing_cocci/ast0.rs` & `src/parsing_cocci/parse_cocci.rs`)
Depending on how the parse tree gets lowered into `Snode`:
- We need to handle `DisjElem::Nest` properly during AST construction, converting it into an appropriate nested sequence of `Snode`s in `parse_cocci.rs` or `ast0.rs`. 
- `Snode` may need a new field or a new nested variant to identify this specific type of construct, or a special metadata entry mimicking disjunctions but marked as a Nest.
