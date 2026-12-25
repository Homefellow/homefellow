#!/usr/bin/env python3
"""Package the fused V1 Qwen3.5 exports for Homefellow's embedded GGUF reader.

Only the tensor directory and layer metadata change. Each concatenated projection is
two contiguous row ranges with the same quantization. Copy the payload verbatim.
Never upload, train, quantize again, overwrite an input, or accept a digest mismatch.
"""
import argparse
import hashlib
import io
import json
from pathlib import Path
import struct
import tempfile

ROOT = Path(__file__).resolve().parents[2]
PREFIX = 16 * 1024 * 1024  # V1 tokenizer and tensor directory fit in 11 MB.
U32, U64 = struct.Struct("<I"), struct.Struct("<Q")
# GGUF primitive widths. Strings (8) and arrays (9) have variable length.
WIDTH = {0: 1, 1: 1, 2: 2, 3: 2, 4: 4, 5: 4, 6: 4, 7: 1, 10: 8, 11: 8, 12: 8}


def need(condition, message):
    if not condition:
        raise ValueError(message)


def directory(source):
    data = io.BytesIO(source.read(PREFIX))

    def read(n):
        need(n <= PREFIX, "unsupported header length")
        result = data.read(n)
        need(len(result) == n, "truncated V1 header")
        return result

    def u32():
        return U32.unpack(read(4))[0]

    def u64():
        return U64.unpack(read(8))[0]

    def string():
        return read(u64())

    def skip(kind):
        if kind == 8:
            string()
        elif kind == 9:
            element, count = u32(), u64()
            if element == 8:
                for _ in range(count):
                    string()
            else:
                read(WIDTH[element] * count)
        else:
            read(WIDTH[kind])

    need(read(8) == b"GGUF\x03\0\0\0", "expected GGUF v3")
    tensors, metadata = u64(), u64()
    offsets = {}
    for _ in range(metadata):
        name, kind = string().decode(), u32()
        offsets[name] = (data.tell(), kind)
        skip(kind)

    header = bytearray(data.getvalue()[:data.tell()])

    def field(name):
        pos, kind = offsets[name]
        need(kind == 4, f"expected u32 for {name}")
        return U32.unpack_from(header, pos)[0]

    alignment = field("general.alignment") if "general.alignment" in offsets else 32
    need(alignment == 32, "unexpected GGUF alignment")
    value_dim = field("qwen35.ssm.state_size") * field("qwen35.ssm.time_step_rank")
    layers = field("qwen35.block_count")
    extra = field("qwen35.nextn_predict_layers")
    need(extra == 1 and layers in (25, 33), "expected a V1 export with one unpopulated prediction layer")
    # These exports count a prediction layer but contain no tensors for it.
    U32.pack_into(header, offsets["qwen35.block_count"][0], layers - extra)
    U32.pack_into(header, offsets["qwen35.nextn_predict_layers"][0], 0)
    pos, kind = offsets["qwen35.attention.recurrent_layers"]
    need(kind == 9 and U32.unpack_from(header, pos)[0] == 7, "expected recurrent layer flags")
    need(U64.unpack_from(header, pos + 4)[0] == layers, "wrong recurrent layer count")
    U64.pack_into(header, pos + 4, layers - extra)
    del header[pos + 12 + layers - extra:pos + 12 + layers]

    records = []
    for _ in range(tensors):
        name = string().decode()
        dims = [u64() for _ in range(u32())]
        records.append((name, dims, u32(), u64()))
    base = (data.tell() + alignment - 1) // alignment * alignment
    source.seek(0, 2)
    boundaries = sorted(row[3] for row in records) + [source.tell() - base]
    ends = dict(zip(boundaries, boundaries[1:]))
    count = 0
    names = set()

    def emit(name, dims, kind, start):
        nonlocal count
        need(name not in names and start % alignment == 0, "duplicate or unaligned projection")
        names.add(name)
        raw = name.encode()
        header.extend(U64.pack(len(raw)) + raw + U32.pack(len(dims)))
        for dim in dims:
            header.extend(U64.pack(dim))
        header.extend(U32.pack(kind) + U64.pack(start))
        count += 1

    for name, dims, kind, start in records:
        if name.startswith("blk."):
            need(int(name.split(".")[1]) < layers - extra, "cannot discard prediction tensors")
        if name.endswith(".attn_qkv_gate.weight"):
            left, right, cut = "attn_qkv", "attn_gate", dims[1] - value_dim
        elif name.endswith(".ssm_beta_alpha.weight"):
            left, right, cut = "ssm_beta", "ssm_alpha", dims[1] // 2
        else:
            emit(name, dims, kind, start)
            continue
        width, rows = dims
        span = ends[start] - start
        need(0 < cut < rows and span > 0 and span % rows == 0, "cannot split tensor rows")
        prefix = name.rsplit(".", 2)[0]
        emit(f"{prefix}.{left}.weight", [width, cut], kind, start)
        emit(f"{prefix}.{right}.weight", [width, rows - cut], kind, start + cut * (span // rows))
    need(count == tensors + 2 * ((layers - extra) * 3 // 4), "unexpected number of fused projections")
    U64.pack_into(header, 8, count)
    header.extend(bytes(-len(header) % alignment))
    original = data.getvalue()[:base]
    need(len(original) == base, "truncated V1 directory")
    source.seek(base)
    return header, hashlib.sha256(original)


def package(source, out, spec):
    need(source.resolve() != out.resolve(), "output would overwrite the source")
    with source.open("rb") as src, tempfile.NamedTemporaryFile(dir=out.parent) as tmp:
        head, source_digest = directory(src)
        digest = hashlib.sha256(head)
        tmp.write(head)
        while part := src.read(4 * 1024 * 1024):
            source_digest.update(part)
            digest.update(part)
            tmp.write(part)
        need((tmp.tell(), digest.hexdigest()) == (spec["bytes"], spec["sha256"]),
             f"{out.name} differs from the pinned V1 model")
        tmp.flush()
        # Link only a fully verified file. Existing releases cannot be overwritten.
        out.hardlink_to(tmp.name)
        return {
            "export": {"file": source.name, "bytes": src.tell(), "sha256": source_digest.hexdigest()},
            "native": {"file": out.name, "bytes": tmp.tell(), "sha256": digest.hexdigest()},
        }


def browser_evidence(records):
    """Check fused input bytes independently from the native split outputs."""
    exports = {r["export"]["file"]: r["export"] for r in records}
    pins = {}
    for size in ("compact", "release"):
        data = (ROOT / "apps/web/ui/ask" / (size + ".json")).read_bytes()
        spec = json.loads(data)
        name = spec["artifact"]
        need(exports.get(name) == {"file": name, "bytes": spec["bytes"], "sha256": spec["sha256"]},
             f"fused export differs from the pinned browser {size} model")
        pins[size] = {"manifest_sha256": hashlib.sha256(data).hexdigest(), **exports[name]}
    return pins


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exports", type=Path)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--check-browser", action="store_true",
                        help="Also check the fused browser releases against the browser manifests")
    args = parser.parse_args()
    catalog = (ROOT / "assets/lists/models.json").read_bytes()
    models = json.loads(catalog)["models"]
    v1 = [m for m in models if "-v1-" in m["file"] and m["file"].endswith("-split.gguf")]
    names = [m["file"] for m in v1]
    need(len(v1) == len(set(names)) == 5, "expected five different V1 downloads")
    for name in names:
        need(Path(name).name == name, "expected a download filename")
        need((args.exports / name.replace("-split.gguf", ".gguf")).is_file(), "missing fused export")
    args.destination.mkdir(parents=True, mode=0o700)
    records = []
    for model in v1:
        name = model["file"]
        source = args.exports / name.replace("-split.gguf", ".gguf")
        records.append(package(source, args.destination / name, model))
        print(f"Verified {name}", flush=True)
    evidence = {"schema_version": 1, "kind": "v1-native",
                "catalog_sha256": hashlib.sha256(catalog).hexdigest(),
                "packager_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
                "artifacts": records,
                "browser": browser_evidence(records) if args.check_browser else None}
    with (args.destination / "export.json").open("x", encoding="utf-8") as out:
        json.dump(evidence, out, sort_keys=True, indent=2)
        out.write("\n")


if __name__ == "__main__":
    main()
