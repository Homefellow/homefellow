"""Check candidate prompts against one public release and across households."""

import hashlib
import json
from pathlib import Path
import re
import unicodedata

PUBLIC_QUESTIONS = Path(__file__).resolve().parents[2] / "bench/suites/v1.0/questions.json"


def norm_text(text):
    return " ".join(re.findall(r"[^\W_]+", unicodedata.normalize("NFKC", text).casefold()))


def fingerprints(text):
    words = norm_text(text).split()
    if not words:
        raise ValueError("empty prompt")
    yield tuple(words)
    for start in range(len(words) - 6):
        yield tuple(words[start:start + 7])


def check_overlap(questions):
    """Refuse household, ID, normalized prompt or seven-word collisions.

    No private suite discovery, arbitrary evaluation files or question text in errors.
    """
    public = PUBLIC_QUESTIONS.read_bytes()
    reference = json.loads(public)
    if not reference:
        raise ValueError("empty public reference")
    households = {q["household"].casefold() for q in reference}
    ids = {q["id"].casefold() for q in reference}
    owner = {key: None for q in reference for key in fingerprints(q["question"])}
    for q in questions:
        household, qid = q["household"].casefold(), q["id"].casefold()
        if household in households or qid in ids:
            raise ValueError("public or duplicate identifier")
        ids.add(qid)
        for key in fingerprints(q["question"]):
            if owner.setdefault(key, household) != household:
                raise ValueError("prompt overlap across households or with public suite")
    return hashlib.sha256(public).hexdigest()
