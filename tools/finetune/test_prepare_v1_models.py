"""Small GGUF v3 fixtures for the V1 packaging tool. No model downloads required."""
import hashlib
import json
from pathlib import Path
from struct import pack
import tempfile
import unittest
from unittest.mock import patch

from prepare_v1_models import main, package


def string(text):
    return pack("<Q", len(text)) + text.encode("ascii")


def model(*, split):
    # A row is eight float32 values. The last block of the fused export has no data.
    layers = 24 if split else 25
    data = bytearray()
    records = []
    for block in range(24):
        if block % 4 == 3:
            continue
        shapes = ([("attn_qkv", 3), ("attn_gate", 1), ("ssm_beta", 1), ("ssm_alpha", 1)]
                  if split else [("attn_qkv_gate", 4), ("ssm_beta_alpha", 2)])
        for name, rows in shapes:
            records.append(string(f"blk.{block}.{name}.weight") + pack("<IQQIQ", 2, 8, rows, 0, len(data)))
            for _ in range(rows):
                data.extend(bytes([len(data) // 32]) * 32)
    header = bytearray(pack("<4sIQQ", b"GGUF", 3, len(records), 5))
    for key, value in (("ssm.state_size", 1), ("ssm.time_step_rank", 1),
                       ("block_count", layers), ("nextn_predict_layers", layers - 24)):
        header.extend(string("qwen35." + key) + pack("<II", 4, value))
    header.extend(string("qwen35.attention.recurrent_layers") + pack("<IIQ", 9, 7, layers))
    header.extend(bytes([1, 1, 1, 0] * 6 + [0] * (layers - 24)))
    header.extend(b"".join(records))
    return bytes(header) + bytes(-len(header) % 32) + bytes(data)


class PackagingTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.source = Path(folder.name) / "export.gguf"
        self.out = Path(folder.name) / "v1-split.gguf"
        self.source.write_bytes(model(split=False))
        self.expected = model(split=True)
        self.spec = {"bytes": len(self.expected), "sha256": hashlib.sha256(self.expected).hexdigest()}

    def test_rewrites_metadata_and_offsets_preserving_payload(self):
        receipt = package(self.source, self.out, self.spec)
        self.assertEqual(receipt["native"], {"file": self.out.name, **self.spec})
        self.assertEqual(receipt["export"], {
            "file": self.source.name, "bytes": self.source.stat().st_size,
            "sha256": hashlib.sha256(self.source.read_bytes()).hexdigest(),
        })
        self.assertEqual(self.out.read_bytes(), self.expected)
        self.assertEqual(self.source.read_bytes(), model(split=False))

    def test_catalog_receipt_keeps_browser_and_native_pins_separate(self):
        root = self.source.parent
        browser = root / "apps/web/ui/ask"
        browser.mkdir(parents=True)
        catalog = root / "assets/lists/models.json"
        catalog.parent.mkdir(parents=True)
        models = []
        for i in range(5):
            source = root / f"test-v1-{i}.gguf"
            source.write_bytes(self.source.read_bytes())
            models.append(dict(self.spec, file=f"test-v1-{i}-split.gguf"))
        catalog.write_text(json.dumps({"models": models}))
        for i, name in enumerate(("compact", "release")):
            (browser / (name + ".json")).write_text(json.dumps({
                "artifact": f"test-v1-{i}.gguf", "bytes": self.source.stat().st_size,
                "sha256": hashlib.sha256(self.source.read_bytes()).hexdigest(),
            }))
        destination = root / "check"
        argv = ["prepare_v1_models.py", str(root), str(destination), "--check-browser"]
        with patch("prepare_v1_models.ROOT", root), patch("sys.argv", argv), patch("builtins.print"):
            main()
            with self.assertRaises(FileExistsError):
                main()
            receipt = json.loads((destination / "export.json").read_bytes())
            self.assertEqual(len(receipt["artifacts"]), 5)
            self.assertEqual(receipt["catalog_sha256"], hashlib.sha256(catalog.read_bytes()).hexdigest())
            self.assertNotEqual(receipt["browser"]["compact"]["sha256"], self.spec["sha256"])
            bad = root / "mismatch"
            argv[2] = str(bad)
            (browser / "compact.json").write_text(json.dumps(dict(self.spec, artifact="test-v1-0.gguf")))
            with self.assertRaisesRegex(ValueError, "browser"):
                main()
            self.assertFalse((bad / "export.json").exists())

    def test_refuses_overwrites(self):
        self.out.write_bytes(b"older version")
        with self.assertRaises(FileExistsError):
            package(self.source, self.out, self.spec)
        self.assertEqual(self.out.read_bytes(), b"older version")
        with self.assertRaises(ValueError):
            package(self.source, self.source, self.spec)

    def test_never_installs_unverified_output(self):
        for spec in (dict(self.spec, sha256="0" * 64), dict(self.spec, bytes=0)):
            with self.assertRaisesRegex(ValueError, "differs from the pinned"):
                package(self.source, self.out, spec)
        self.source.write_bytes(self.source.read_bytes()[:32])
        with self.assertRaisesRegex(ValueError, "truncated"):
            package(self.source, self.out, self.spec)
        self.assertEqual(list(self.source.parent.iterdir()), [self.source])
