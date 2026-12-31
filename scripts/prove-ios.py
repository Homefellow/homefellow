#!/usr/bin/env python3
"""Compare one self-contained XCTest on trusted local commits. Run from the repository root on a Mac."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools/harness"))
import ios_proof


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False,
                                     epilog="Exit 0 for an assertion on base and a pass on candidate, "
                                            "1 for a different completed comparison, 2 for incomplete evidence.")
    parser.add_argument("--base", required=True, help="trusted base commit")
    parser.add_argument("--candidate", default="HEAD", help="trusted candidate commit (default HEAD)")
    parser.add_argument("--test", required=True, help="HomefellowTests/Suite/testMethod or HomefellowUITests/Suite/testMethod")
    parser.add_argument("--source", required=True, action="append", type=Path,
                        help="candidate test Swift file, relative to the repository. Repeat for test helpers.")
    parser.add_argument("--profile", choices=("phone", "tablet"), default="phone")
    parser.add_argument("--warm", action="store_true", help="retain Cargo outputs under .homefellow/ios-proof")
    parser.add_argument("--jobs", type=int, default=3, help="Cargo, Swift and Xcode parallel jobs (default 3)")
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("--jobs must be positive")
    # Even simulator boot messages and XCTest assertion text may contain private data.
    # The only output is a summary of the comparison, never raw child process logs.
    with os.fdopen(os.dup(1), "w") as output, open(os.devnull, "w") as quiet:
        os.dup2(quiet.fileno(), 1)
        os.dup2(quiet.fileno(), 2)
        report = {}
        code = 2
        try:
            code = ios_proof.prove(args, report)
        except ios_proof.ProofError as error:
            report["error"] = str(error)
        except (subprocess.SubprocessError, OSError, RuntimeError, ValueError, KeyError, IndexError):
            report["error"] = "infrastructure-error"
        report["proved"] = code == 0
        print(json.dumps(report, sort_keys=True), file=output)
    return code


if __name__ == "__main__":
    sys.exit(main())
