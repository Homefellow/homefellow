"""Pair graded alternatives only when both trajectories start with the same request."""


def pair(chosen, rejected):
    meta = chosen["meta"]
    for field in ("question_id", "household", "policy", "asking", "tier", "category", "suite_id", "suite_sha256",
                  "harness_sha256", "read_only_device", "small_guidance"):
        if meta[field] != rejected["meta"][field]:
            raise ValueError("mismatched preference context")
    if (chosen["tools"] != rejected["tools"]
            or chosen["messages"][:2] != rejected["messages"][:2]
            or chosen["messages"] == rejected["messages"]):
        raise ValueError("expected distinct trajectories under the same prompt and tools")
    return {"chosen": chosen, "rejected": rejected,
            "meta": {**meta, "student_model": rejected["meta"]["teacher_model"]}}
