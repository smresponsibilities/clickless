#!/usr/bin/env python3
"""Retain a bounded combined Cargo test transcript without masking a failure."""

import argparse
from collections import deque
from pathlib import Path
import subprocess


CHUNK_BYTES = 8 * 1024
HEAD_BYTES = 64 * 1024
TAIL_BYTES = 384 * 1024
DIAGNOSTIC_BYTES = 64 * 1024
COMPLETE_BYTES = HEAD_BYTES + TAIL_BYTES


class Transcript:
    def __init__(self):
        self.total = 0
        self.head = bytearray()
        self.tail = deque()
        self.tail_size = 0
        self.diagnostics = bytearray()

    def add(self, chunk):
        self.total += len(chunk)
        head_end = min(len(chunk), HEAD_BYTES - len(self.head))
        self.head.extend(chunk[:head_end])
        remainder = chunk[head_end:]
        if remainder:
            self.tail.append(remainder)
            self.tail_size += len(remainder)
            while self.tail_size > TAIL_BYTES:
                self.tail_size -= len(self.tail.popleft())

        line = chunk.lstrip()
        if (
            line.startswith((b"error:", b"error[", b"test result:", b"failures:"))
            or line.startswith(b"test ") and line.rstrip().endswith(b" ... FAILED")
            or b" panicked at " in line
        ):
            if len(self.diagnostics) + len(chunk) <= DIAGNOSTIC_BYTES:
                self.diagnostics.extend(chunk)

    def save(self, path, exit_code):
        with path.open("wb") as handle:
            evidence = "truncated" if self.total > COMPLETE_BYTES else "complete"
            metadata = (
                f"Cargo exit: {exit_code}; stdout + stderr: {self.total} bytes; "
                f"transcript: {evidence}\n"
            )
            handle.write(metadata.encode("ascii"))
            handle.write(self.head)
            if evidence == "truncated":
                handle.write(b"\n--- retained failure markers (may repeat) ---\n")
                handle.write(self.diagnostics)
                handle.write(b"\n--- retained end of transcript ---\n")
            for chunk in self.tail:
                handle.write(chunk)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("cargo_args", nargs=argparse.REMAINDER)
    args = parser.parse_args()

    result = Transcript()
    try:
        # Avoid shell pipelines: Bash and PowerShell get the same Cargo exit code.
        with subprocess.Popen(
            ["cargo", "test", "--color", "never", "--no-fail-fast", *args.cargo_args],
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
        ) as process:
            while chunk := process.stdout.readline(CHUNK_BYTES):
                result.add(chunk)
            status = process.wait()
    except OSError as error:
        result.add(f"error: cannot run Cargo tests: {error}\n".encode(errors="replace"))
        status = 127
    # POSIX Popen returns negative signal numbers: keep a terminated test failing.
    status = 128 - status if status < 0 else status
    result.save(args.output, status)
    print(
        f"Workspace Test: Cargo exit {status}; "
        f"{result.total} diagnostic bytes observed. See the workspace Test artifact."
    )
    return status


if __name__ == "__main__":
    raise SystemExit(main())
