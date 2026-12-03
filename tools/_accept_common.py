"""Shared implementation for manual CFR test promotion (Python 3, POSIX)."""
import argparse
import fcntl
import os
from pathlib import Path
import re
import shutil
import stat
import sys

PATTERN = re.compile(r'(?:test(\d+)\.(?:cocci|rs)|(?:correct_)?expected(\d+)\.rs)\Z')


def positive(value):
    try:
        number = int(value)
    except ValueError:
        raise argparse.ArgumentTypeError('expected a positive test number')
    if number < 1:
        raise argparse.ArgumentTypeError('expected a positive test number')
    return number


def names(n, false_failure):
    result = [f'test{n}.cocci', f'test{n}.rs', f'expected{n}.rs']
    if false_failure:
        result.append(f'correct_expected{n}.rs')
    return result


def plan(source, destination, numbers, false_failure):
    if source == destination:
        raise ValueError('source and destination must be different directories')
    if not source.is_dir() or not destination.is_dir():
        raise ValueError('source and destination must both be existing directories')
    if len(set(numbers)) != len(numbers):
        raise ValueError('duplicate source test numbers')
    occupied = set()
    for entry in destination.iterdir():
        match = PATTERN.fullmatch(entry.name)
        if match:
            occupied.add(int(match.group(1) or match.group(2)))
    result = []
    next_number = 1
    for old in numbers:
        if not false_failure and os.path.lexists(source / f'correct_expected{old}.rs'):
            raise ValueError(f'test{old} has a corrected expectation; use accept_false_failure.py')
        for name in names(old, false_failure):
            path = source / name
            if not path.is_file() or path.is_symlink():
                raise ValueError(f'missing or non-regular source file: {path}')
        while next_number in occupied:
            next_number += 1
        occupied.add(next_number)
        result.append((old, next_number))
    return result


def copy_batch(source, destination, mappings, false_failure):
    created = []
    try:
        for old, new in mappings:
            for src_name, dst_name in zip(names(old, false_failure), names(new, false_failure)):
                src, dst = source / src_name, destination / dst_name
                # Refuse symlinks even if a source changes after preflight.
                fd = os.open(src, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
                with os.fdopen(fd, 'rb') as inp:
                    if not stat.S_ISREG(os.fstat(inp.fileno()).st_mode):
                        raise ValueError(f'not a regular file: {src}')
                    with dst.open('xb') as out:
                        info = os.fstat(out.fileno())
                        created.append((dst, info.st_dev, info.st_ino))
                        shutil.copyfileobj(inp, out)
    except BaseException:
        for path, dev, ino in reversed(created):
            try:
                info = path.lstat()
                if (info.st_dev, info.st_ino) == (dev, ino):
                    path.unlink()
                else:
                    print(f'Rollback skipped changed file: {path}', file=sys.stderr)
            except OSError as exc:
                print(f'Rollback could not remove {path}: {exc}', file=sys.stderr)
        raise


def main(false_failure=False):
    parser = argparse.ArgumentParser(description='Copy reviewed CFR ' + ('false failures (four files)' if false_failure else 'tests (three files)') + ' into an explicitly selected destination, filling numbering gaps.')
    parser.add_argument('source', type=Path, help='directory containing the original numbered files')
    parser.add_argument('destination', type=Path, help='existing destination directory')
    parser.add_argument('tests', nargs='+', type=positive, help='one or more source test numbers')
    parser.add_argument('--dry-run', action='store_true', help='show planned copies without writing anything')
    args = parser.parse_args()
    try:
        source, destination = args.source.resolve(strict=True), args.destination.resolve(strict=True)
        if not destination.is_dir():
            raise ValueError('destination must be an existing directory')
        # Directory lock serializes cooperating promotion tools without a lock file.
        fd = os.open(destination, os.O_RDONLY | os.O_DIRECTORY)
        try:
            fcntl.flock(fd, fcntl.LOCK_SH if args.dry_run else fcntl.LOCK_EX)
            mappings = plan(source, destination, args.tests, false_failure)
            print(f'Source:      {source}\nDestination: {destination}')
            for old, new in mappings:
                print(f'  test{old} -> test{new}')
                for a, b in zip(names(old, false_failure), names(new, false_failure)):
                    print(f'    {a} -> {b}')
            if args.dry_run:
                print('Dry run: no files written.')
            else:
                copy_batch(source, destination, mappings, false_failure)
                print(f'Copied {len(mappings)} test(s); source files unchanged.')
        finally:
            os.close(fd)
    except (OSError, ValueError, RuntimeError) as exc:
        print(f'Error: {exc}', file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        print('Interrupted.', file=sys.stderr)
        return 130
    return 0
