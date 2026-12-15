# Coccinelle for Rust

**Write a code transformation once. Apply it across an entire Rust codebase.**

Coccinelle for Rust (`cfr`) is a source-to-source program matching and transformation tool for Rust. It uses the Semantic Patch Language (SmPL) to describe code changes as reusable, generalized patches.

Unlike text-based search and replacement, semantic patches match the structure of Rust code. A single patch can capture expressions, preserve surrounding code, and coordinate multiple related edits.

Use Coccinelle for Rust to migrate APIs, automate repetitive refactoring, find unwanted code patterns, and propagate changes across large projects.

The project builds on [Coccinelle](https://coccinelle.gitlabpages.inria.fr/website/), originally developed for large-scale maintenance of C code in the Linux kernel, and brings its approach to Rust.

[Installation](#installation) · [Quick start](#quick-start) · [Semantic patches](#writing-semantic-patches) · [Documentation](#documentation)

## See it in action

Suppose a codebase contains calls to `extend()` with an unnecessary explicit conversion to an iterator. For types where `extend()` already accepts an `IntoIterator`, we can simplify these calls with one semantic patch.

```diff
- items.extend(other.into_iter());
+ items.extend(other);

- self.entries.extend(load_entries().into_iter());
+ self.entries.extend(load_entries());
```

Instead of writing a separate patch for each occurrence, describe the common pattern in `simplify_extend.cocci`:

```diff
@@
expression x, y;
@@
- x.extend(y.into_iter())
+ x.extend(y)
```

Here, `x` and `y` are **metavariables** that can match different Rust expressions at each occurrence. Their matched values are reused in the replacement.

Preview the changes across a project:

```sh
cfr -c simplify_extend.cocci path/to/project/src/
```

Once you have reviewed the diff, add `--apply` to update the files in place.

## Features

- **Structural matching:** match Rust syntax rather than raw strings.
- **Metavariables:** capture identifiers and expressions and reuse them in replacements.
- **Context-sensitive patterns:** require surrounding code, skip intervening code with `...`, and express alternative patterns with disjunctions.
- **Multi-rule transformations:** pass matched values between rules to coordinate related changes.
- **Python scripting:** filter matches and perform custom computations on captured values.

## Installation

### Requirements

- Rust and Cargo via [rustup](https://rustup.rs/). The repository specifies the stable toolchain and `rustfmt`.
- Python 3 and the development libraries needed by PyO3.
- A C linker and standard command-line tools, including Git and `diff`.

### Build from source

```sh
git clone https://github.com/TathagataRoy1278/CoccinelleForRust.git
cd CoccinelleForRust
cargo build --release
```

The executable is created at `target/release/cfr`.

## Quick start

### 1. Create a Rust file

Save the following as `example.rs`:

```rust
fn main() {
    let mut numbers = vec![1, 2];
    let more = vec![3, 4];
    numbers.extend(more.into_iter());
}
```

### 2. Create a semantic patch

Save the `simplify_extend.cocci` patch from [the example above](#see-it-in-action) in the same directory.

### 3. Preview the transformation

```sh
cfr -c simplify_extend.cocci example.rs
```

The expected change is:

```diff
-    numbers.extend(more.into_iter());
+    numbers.extend(more);
```

### 4. Apply the transformation

```sh
cfr -c simplify_extend.cocci --apply example.rs
```

To process a project instead of a single file, pass its source directory as the target.

```sh
cfr -c simplify_extend.cocci path/to/project/src/
```

Review changes before applying them. For a Cargo project, validate the resulting code with `cargo check` and `cargo test`.

## Writing semantic patches

A semantic patch consists of declarations followed by a Rust-like pattern:

```diff
@@
expression e;
@@
- old_api(e)
+ new_api(e)
```

| Syntax | Meaning |
| --- | --- |
| `@@` | Separates rule declarations from the pattern |
| `identifier name;` | Captures an identifier |
| `expression e;` | Captures a Rust expression |
| `-` | Removes matched code |
| `+` | Inserts replacement code |
| Unmarked code | Required matching context, left unchanged |
| `...` | Allows intervening code |
| Disjunction (`\|`) | Matches alternative patterns |

### Beyond simple replacements

Named rules can share metavariables, allowing a transformation to update related code rather than isolated expressions. Python rules can also inspect captured values and accept or reject individual matches.

For syntax, examples and troubleshooting, see the [User Guide](USER_GUIDE.TXT).

<!--## Real-world examples

The [examples directory](examples/) demonstrates transformations inspired by actual changes to [Stratis](https://github.com/stratis-storage/stratisd), a Rust storage management project. Examples include simplifying iterator conversions, migrating array allocations to boxed slices, and using multiple rules or Python scripts to coordinate and constrain transformations.

To explore the Stratis examples, initialize the included submodule:

```sh
git submodule update --init examples/stratisd
```

Follow the [User Guide](USER_GUIDE.TXT) and [example Makefile](examples/Makefile) for the relevant revisions. The Makefile changes the submodule checkout and may discard local changes, so use a clean example checkout.-->

## Command-line reference

```text
cfr [OPTIONS] -c <COCCIFILE> <TARGETPATH>
```

`COCCIFILE` is the semantic patch; `TARGETPATH` is a Rust file or directory.

| Option | Description |
| --- | --- |
| `-c`, `--coccifile <FILE>` | Select the semantic patch |
| `--apply` | Write changes in place |
| `-o`, `--output <FILE>` | Write transformed code to a separate file (use with a single input file) |
| `-i`, `--ignore <TEXT>` | Skip paths containing the specified text |
| `--suppress-diff` | Do not print the diff |
| `--suppress-formatting` | Skip automatic formatting |
| `-r`, `--rustfmt-config <FILE>` | Use a custom rustfmt configuration |
| `--show-fmt-errors` | Display rustfmt errors |
| `--no-parallel` | Disable parallel processing |
| `--worth-trying <STRATEGY>` | Select a file prefilter: `no-scanner`, `grep`, `git-grep`, or `cocci-grep` (default) |
| `--import-pyfile <FILE>` | Load an external Python file for scripting |
| `--verbose` | Show files being processed |
| `-d`, `--debug` | Enable debugging output |
| `-h`, `--help` | Display command help |

Run `cfr --help` for the complete list of options.

## Current limitations

Coccinelle for Rust is under development. The current CLI supports syntax-based transformations; transformations requiring type inference are not yet implemented. A semantic patch does not guarantee that the resulting code compiles or preserves behavior. Macros and formatting can also require manual review.

Always preview the diff, run patches from a clean version-controlled checkout, and compile and test the result. Only execute semantic patches containing Python code from sources you trust.

## Documentation

- [User Guide](USER_GUIDE.TXT) — worked examples, syntax and troubleshooting.

## Contributing

Contributions to this project are very welcome. Feel free to submit issues or pull requests to Github or Codeberg.


Contributions must be signed off under the [Developer Certificate of Origin (DCO), version 1.1](https://developercertificate.org/). If you can certify the DCO, commit with your real name and email using:

```sh
git commit -s -m "Describe your change"
```

Also feel free to drop by the [CoccinelleForRust Zulip](https://coccinelleforrust.zulipchat.com/) if you have any doubts or need help with anything.

## License

Coccinelle for Rust is distributed under the [GNU General Public License, version 2](license.txt).
