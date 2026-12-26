#!/usr/bin/env python3
"""Compares the voices in crates/ai/src/providers/openai.rs with OpenAI's published API, given on stdin (docs/release.md)."""

import pathlib
import re
import sys

SOURCE = pathlib.Path(__file__).parent.parent / "crates/ai/src/providers/openai.rs"
SPEECH_VOICES = re.compile(r"Supported built-in\s+voices are (.+?)\.", re.DOTALL)


def read_published(text: str) -> set[str]:
    request = text.split("CreateSpeechRequest:", 1)[-1]
    found = SPEECH_VOICES.search(request)
    return set(re.findall(r"`(\w+)`", found.group(1))) if found else set()


def read_ours() -> set[str]:
    table = SOURCE.read_text().split("const VOICES", 1)[1].split("];", 1)[0]
    return set(re.findall(r'\("(\w+)",', table))


def main() -> int:
    published, ours = read_published(sys.stdin.read()), read_ours()
    if not published:
        print("OpenAI's voices weren't found in its API document: check them by hand.")
        return 1
    if published == ours:
        print(f"OpenAI: all {len(ours)} voices match.")
        return 0
    print(f"OpenAI: add {sorted(published - ours)}, remove {sorted(ours - published)} in {SOURCE.name}.")
    return 1


if __name__ == "__main__":
    sys.exit(main())
