"""Compares the pushed tag with the version of the package.

Reads the output of `cargo metadata --no-deps --format-version 1` from stdin,
and the tag from the variable TAG. Prints the version if both fit together.
"""

import json
import os
import sys

tag = os.environ["TAG"]
version = json.load(sys.stdin)["packages"][0]["version"]

if tag != f"v{version}":
    sys.exit(
        f"The tag is {tag}, but the package version in Cargo.toml is {version}, "
        f"which needs the tag v{version}. Nothing was published. See RELEASING.md."
    )
print(version)
