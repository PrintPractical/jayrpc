"""Decides from an answer of the crates.io index whether to publish a version.

Usage: read_index.py CRATE VERSION STATUS FILE

STATUS is the HTTP status of the answer, and FILE holds its body. Prints "skip"
if the version is there already, and "publish" if only the version is missing.
Everything else ends with an error, so that it is never taken for "missing".
"""

import json
import sys

crate, version, status, path = sys.argv[1:]


def stop(why):
    sys.exit(f"{why} Nothing was published. See RELEASING.md.")


if status == "404":
    stop(
        f"The crate {crate} is not on crates.io yet. "
        'The first version is published by hand, see "The first version".'
    )
if status != "200":
    stop(f"The crates.io index gave an unexpected answer, with the status {status}.")

# The index has one line of JSON for each version, also for a yanked one.
versions = set()
try:
    with open(path, encoding="utf-8") as answer:
        for line in answer:
            entry = json.loads(line)
            if entry["name"] != crate:
                raise ValueError("another crate")
            versions.add(entry["vers"])
except (ValueError, KeyError, TypeError):
    versions.clear()
if not versions:
    stop("The crates.io index gave an answer that cannot be understood.")

print("skip" if version in versions else "publish")
