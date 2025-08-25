#!/usr/bin/env python3
import argparse
import os
import re
import shutil
from collections import defaultdict

NAME_RE = re.compile(r'^(test|expected)(\d+)\.(cocci|rs)$')  # test12.cocci, test12.rs, expected12.rs

def iter_numbered_files(folder):
    """Yield (kind, num:int, ext, path, name) for files that match our pattern in folder."""
    for name in os.listdir(folder):
        m = NAME_RE.match(name)
        if not m:
            continue
        kind, num, ext = m.group(1), int(m.group(2)), m.group(3)
        yield kind, num, ext, os.path.join(folder, name), name

def highest_number(folder):
    """Return the highest N found in folder, or 0 if none."""
    hi = 0
    for _, num, _, _, _ in iter_numbered_files(folder):
        if num > hi:
            hi = num
    return hi

def group_source_by_number(src_folder):
    """
    Return:
      - numbers: sorted list of unique N found in src
      - files_by_num: dict N -> list of dicts: {kind, ext, src_path, src_name}
    """
    files_by_num = defaultdict(list)
    nums = set()
    for kind, num, ext, path, name in iter_numbered_files(src_folder):
        nums.add(num)
        files_by_num[num].append({
            "kind": kind, "ext": ext, "src_path": path, "src_name": name
        })
    return sorted(nums), files_by_num

def ensure_dir_exists(path):
    if not os.path.isdir(path):
        raise FileNotFoundError(f"Destination folder does not exist: {path}")

def parse_ranges(spec):
    """
    Parse a range spec like '1-3,5,8-10' into a set of ints.
    Whitespace is allowed. Raises ValueError for malformed pieces.
    """
    selected = set()
    spec = spec.strip()
    if not spec:
        return selected
    for chunk in spec.split(','):
        chunk = chunk.strip()
        if not chunk:
            continue
        if '-' in chunk:
            a, b = chunk.split('-', 1)
            a, b = a.strip(), b.strip()
            if not a.isdigit() or not b.isdigit():
                raise ValueError(f"Invalid range segment: '{chunk}'")
            start, end = int(a), int(b)
            if end < start:
                raise ValueError(f"Range start > end in segment: '{chunk}'")
            selected.update(range(start, end + 1))
        else:
            if not chunk.isdigit():
                raise ValueError(f"Invalid number segment: '{chunk}'")
            selected.add(int(chunk))
    return selected

def copy_with_renumbering(src_folder, dst_folder, start_after=None, only_numbers=None, dry_run=False):
    """
    only_numbers: Optional[set[int]] – if provided, copy only those source-number groups.
    """
    ensure_dir_exists(dst_folder)
    if not os.path.isdir(src_folder):
        raise FileNotFoundError(f"Source folder does not exist: {src_folder}")

    last = highest_number(dst_folder) if start_after is None else int(start_after)
    all_nums, files_by_num = group_source_by_number(src_folder)

    if not all_nums:
        print("No matching files found in source. Nothing to do.")
        return

    # Filter by requested numbers (if provided)
    if only_numbers:
        filtered = [n for n in all_nums if n in only_numbers]
        missing = sorted(n for n in only_numbers if n not in files_by_num)
        if not filtered:
            print("No matching numbers from the given range were found in the source. Nothing to do.")
            return
        if missing:
            print(f"Note: the following numbers from the requested range were not found in source and will be ignored: {missing}")
        nums = filtered
    else:
        nums = all_nums

    # Map each chosen source N (ascending) to new numbers starting at last+1
    mapping = {}
    next_n = last + 1
    for n in nums:
        mapping[n] = next_n
        next_n += 1

    actions = []  # list of (src_path, dst_path)

    # Build copy plan
    for old_n in nums:
        new_n = mapping[old_n]
        for entry in files_by_num[old_n]:
            kind, ext = entry["kind"], entry["ext"]
            src_path = entry["src_path"]
            new_name = f"{kind}{new_n}.{ext}"
            dst_path = os.path.join(dst_folder, new_name)
            if os.path.exists(dst_path):
                raise FileExistsError(
                    f"Refusing to overwrite existing file: {dst_path}\n"
                    f"(destination already has {new_name})"
                )
            actions.append((src_path, dst_path))

    # Execute
    for src_path, dst_path in actions:
        rel_src = os.path.relpath(src_path, src_folder)
        rel_dst = os.path.relpath(dst_path, dst_folder)
        if dry_run:
            print(f"DRY RUN: {rel_src}  ->  {rel_dst}")
        else:
            shutil.copy2(src_path, dst_path)
            print(f"Copied: {rel_src}  ->  {rel_dst}")

    # Summary
    count = len(actions)
    which = f"numbers {nums}" if only_numbers else "all numbers"
    if dry_run:
        print(f"\nDRY RUN ONLY. Would create {count} file(s), starting after {last}, from {which}.")
    else:
        print(f"\nDone. Created {count} file(s), starting after {last}, from {which}.")

def main():
    p = argparse.ArgumentParser(
        description="Copy test/expected files from SRC to DST, renumbering after the last number in DST."
    )
    p.add_argument("src", help="Source folder containing files like testN.cocci, testN.rs, expectedN.rs")
    p.add_argument("dst", help="Destination folder already containing similar files")
    p.add_argument("--start-after", type=int,
                   help="Override: pretend the last existing number is this value")
    p.add_argument("--range", dest="range_spec", type=str,
                   help="Only copy these source numbers, e.g. '1-3,7,10-12'. If omitted, copies all.")
    p.add_argument("--dry-run", action="store_true",
                   help="Show what would happen without copying")
    args = p.parse_args()

    only_numbers = None
    if args.range_spec is not None:
        try:
            only_numbers = parse_ranges(args.range_spec)
        except ValueError as e:
            raise SystemExit(f"Error parsing --range: {e}")

    copy_with_renumbering(
        args.src,
        args.dst,
        start_after=args.start_after,
        only_numbers=only_numbers,
        dry_run=args.dry_run,
    )

if __name__ == "__main__":
    main()
