#!/usr/bin/env python3
"""Writes stdlib/ai/classes.hsy, the Unicode letter and number ranges the tokenizers split text by.

The ranges come from Python's own Unicode data, so they follow its version:
    python3 tools/unicode_classes.py > stdlib/ai/classes.hsy
"""
import unicodedata


def spans(test):
    out, start = [], None
    for c in range(0x110000):
        inside = test(chr(c))
        if inside and start is None:
            start = c
        if not inside and start is not None:
            out.append((start, c - 1))
            start = None
    if start is not None:
        out.append((start, 0x10FFFF))
    return out


def table(name, pairs):
    flat = [v for p in pairs for v in p]
    lines = []
    for i in range(0, len(flat), 8):
        lines.append("    " + ", ".join(f"0x{v:X}" for v in flat[i:i + 8]))
    return f"comptime {name}: array[u32, {len(flat)}] = [\n" + ",\n".join(lines) + "\n]\n"


letters = spans(lambda ch: unicodedata.category(ch).startswith("L"))
numbers = spans(lambda ch: unicodedata.category(ch).startswith("N"))
print(f"""# ai.classes: whether a character is a letter (\\p{{L}}) or a number (\\p{{N}}), as the tokenizers
# of language models split text. Written by `tools/unicode_classes.py`, from Unicode {unicodedata.unidata_version}.

# Whether `code` falls in a range of `table`, written as first and last code points.
priv manual fn within[N: size](table: &array[u32, N], code: u32) -> bool:
    mut low: size = 0
    mut high: size = N // 2
    while low < high:
        const middle: size = (low + high) // 2
        if code < table[middle * 2]:
            high = middle
        elif code > table[middle * 2 + 1]:
            low = middle + 1
        else:
            return True
    return False

manual fn is_letter(code: u32) -> bool:
    if code < 128:
        return (code >= 65 and code <= 90) or (code >= 97 and code <= 122)
    return within(&LETTERS, code)

manual fn is_number(code: u32) -> bool:
    if code < 128:
        return code >= 48 and code <= 57
    return within(&NUMBERS, code)

{table("LETTERS", letters)}
{table("NUMBERS", numbers)}""", end="")
