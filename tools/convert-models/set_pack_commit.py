#!/usr/bin/env python
"""Puts the commit of a Hugging Face upload into the catalog urls that still carry the placeholder commit (forty zeros).

    python set_pack_commit.py <40-digit commit> [--repo owll-language-packs | --repo owll-dictionaries]

New packs are added to `models/catalog.json` before they are uploaded, with the placeholder commit in their urls (a url must
be pinned to a commit, and the commit exists only after the upload). After `hf upload ...` printed the commit, run this once per
repository. Every url of that repository that has the placeholder gets the real commit; nothing else is touched.
"""
import argparse
import json
import re
from pathlib import Path

CATALOG = Path(__file__).resolve().parent.parent.parent / "models" / "catalog.json"
PLACEHOLDER = "0" * 40


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("commit")
    ap.add_argument("--repo", default="owll-language-packs", choices=["owll-language-packs", "owll-dictionaries", "owll-quality-packs"])
    args = ap.parse_args()
    if not re.fullmatch(r"[0-9a-f]{40}", args.commit) or args.commit == PLACEHOLDER:
        raise SystemExit("the commit must be the 40-digit hash the upload printed")
    old = f"/{args.repo}/resolve/{PLACEHOLDER}/"
    new = f"/{args.repo}/resolve/{args.commit}/"
    text = CATALOG.read_text(encoding="utf-8")
    count = text.count(old)
    CATALOG.write_text(text.replace(old, new), encoding="utf-8", newline="")
    json.loads(CATALOG.read_text(encoding="utf-8"))
    print(f"{count} url(s) in {args.repo} now point at {args.commit}")
    left = text.count(PLACEHOLDER) - count
    if left:
        print(f"{left} placeholder(s) of other repositories are still in the catalog")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
