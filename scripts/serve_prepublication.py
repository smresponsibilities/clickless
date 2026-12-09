#!/usr/bin/env python3
"""Serve only the validated archive over runner-local HTTP."""
import argparse
from functools import partial
from http.server import ThreadingHTTPServer, SimpleHTTPRequestHandler
from pathlib import Path

p = argparse.ArgumentParser()
p.add_argument("directory", type=Path)
a = p.parse_args()
if not a.directory.is_dir() or len(list(a.directory.iterdir())) != 1:
    raise SystemExit("Expected isolated archive directory")
with ThreadingHTTPServer(("127.0.0.1", 8765), partial(SimpleHTTPRequestHandler, directory=str(a.directory))) as server:
    server.serve_forever()
