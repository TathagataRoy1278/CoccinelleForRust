# Needs $rustcoccinelle to point to the repo root
alias buildcfr='cd $rustcoccinelle && cargo build --release && cp target/release/cfr ~/.local/bin && cd -'
alias buildcfrdbg='cd $rustcoccinelle && cargo build && cp target/debug/cfr ~/.local/bin/cfr_dbg && cd -'

# For running a specific test number
run_cocci() {
  RUST_BACKTRACE=1 cfr -c test$1.cocci test$1.rs
}

# For opening test and expected files along with their diff
show_cocci() {
  nvim -O test"${1}".* "expected${1}.rs" \
    -c 'botright 12new' \
    -c 'file TestDiff' \
    -c 'call setline(1, systemlist("diff -u -- " . shellescape(argv(1)) . " " . shellescape(argv(2))))' \
    -c 'setlocal buftype=nofile noswapfile ft=diff nomodified'
}

#show_cocci() {
  # nvim -O test${1}.* expected${1}.rs
#}

# copying generated files from a folder to the main repo
copy_test() {
  # 1=startdir 2=receiving_dir 3=testno
  python $rustcoccinelle/tools/copy_tests.py "$@"
}
