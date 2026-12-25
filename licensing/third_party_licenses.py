#!/usr/bin/env python3
"""Write THIRD-PARTY-LICENSES.txt: the licence texts of everything inside the released programs.

Usage:  python3 licensing/third_party_licenses.py OUTPUT

The release workflow packs the file with the programs, and release/publish.sh runs this script
before a release, so a library that cannot be covered is found before the tag exists.

The libraries are the ones Cargo links into gui4blockMesh on the released systems, without test
and build tools. Their licence files are copied word for word from the packages Cargo downloaded,
each text once. A library that ships no licence file gets the standard text of its licence, if
that text is complete without a copyright line (licensing/standard); otherwise the script stops.
Which licences are allowed at all is decided in deny.toml.
"""

import html
import json
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
STANDARD_TEXTS = Path(__file__).resolve().parent / "standard"
PROGRAM = "gui4blockmesh"
RELEASED_TARGETS = ("x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc")

LICENCE_FILE = re.compile(
    r"^((un)?licen[cs]e|copying|copyright|notice|ofl|ufl)|licen[cs]e", re.IGNORECASE
)
TEXT_SUFFIXES = {"", ".txt", ".md", ".lib", ".html"}
FOLDERS_NOT_IN_THE_PROGRAM = {"tests", "examples", "benches", "target"}
PROTOCOL_NOTICE = re.compile(r"<copyright>(.*?)</copyright>", re.DOTALL)
RULE = "=" * 80


def output_of(*command):
    """Run a command in the repository and return what it prints."""
    result = subprocess.run(
        command, cwd=ROOT, check=True, stdout=subprocess.PIPE, encoding="utf-8"
    )
    return result.stdout


def linked_libraries():
    """Return the packages linked into the program on any released system, by name and version."""
    metadata = json.loads(output_of("cargo", "metadata", "--locked", "--format-version", "1"))
    downloaded = {
        (package["name"], package["version"]): package
        for package in metadata["packages"]
        if package["source"] is not None
    }
    linked = {}
    for target in RELEASED_TARGETS:
        tree = output_of(
            "cargo", "tree", "--locked", "--package", PROGRAM, "--target", target,
            "--edges", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}",
        )
        for line in filter(None, tree.splitlines()):
            name, version = line.split()[:2]
            key = (name, version.removeprefix("v"))
            if key in downloaded:
                linked[key] = downloaded[key]
    return [linked[key] for key in sorted(linked)]


def is_licence_file(path, folder):
    """Tell whether a file of a package holds a licence text of something in the program."""
    parents = path.relative_to(folder).parts[:-1]
    if FOLDERS_NOT_IN_THE_PROGRAM.intersection(parents):
        return False
    if path.suffix.lower() not in TEXT_SUFFIXES:
        return False
    is_font_notice = "fonts" in parents and path.suffix.lower() == ".txt"
    return is_font_notice or LICENCE_FILE.search(path.name) is not None


def texts_of(package):
    """Return the licence texts a package ships, and whether one of them is for its own code.

    Texts in subfolders belong to parts the package bundles, such as fonts or the Wayland
    protocols, whose notices are inside the XML files.
    """
    folder = Path(package["manifest_path"]).parent
    texts = []
    covers_own_code = False
    for path in sorted(folder.rglob("*")):
        if not path.is_file():
            continue
        if is_licence_file(path, folder):
            texts.append(path.read_text(encoding="utf-8", errors="replace"))
            covers_own_code = covers_own_code or path.parent == folder
        elif path.suffix.lower() == ".xml":
            notices = PROTOCOL_NOTICE.findall(path.read_text(encoding="utf-8", errors="replace"))
            texts.extend(html.unescape(without_indent(notice)) for notice in notices)
    return [text for text in map(tidy, texts) if text], covers_own_code


def without_indent(text):
    """Remove the indentation of a text inside an XML file."""
    plain = text.replace("<![CDATA[", "").replace("]]>", "")
    return "\n".join(line.strip() for line in plain.splitlines())


def tidy(text):
    """Use one kind of line ending, without trailing blanks or empty lines around the text."""
    lines = [line.rstrip() for line in text.replace("\f", "\n").splitlines()]
    return "\n".join(lines).strip("\n")


def standard_text_of(package, ships_texts):
    """Return the standard text for a package's own code, or None if there is none.

    Where several licences apply together (AND), the others must come with texts of their own.
    """
    expression = package["license"] or ""
    if " AND " in expression and not ships_texts:
        return None
    for choice in re.split(r"\s+(?:OR|AND)\s+|/", re.sub(r"[()]", "", expression)):
        path = STANDARD_TEXTS / f"{choice.strip()}.txt"
        if path.is_file():
            return tidy(path.read_text(encoding="utf-8"))
    return None


def rust_library_notices():
    """Return the notices of Rust's standard library, which every Rust program contains."""
    sysroot = Path(output_of("rustc", "--print", "sysroot").strip())
    page = (sysroot / "share/doc/rust/COPYRIGHT-library.html").read_text(encoding="utf-8")
    page = re.sub(r"<(head|style|script)\b.*?</\1>", "", page, flags=re.DOTALL)
    plain = html.unescape(re.sub(r"<[^>]+>", "", page))
    lines = [line.rstrip() for line in plain.splitlines()]
    return re.sub(r"\n{3,}", "\n\n", "\n".join(lines)).strip()


def document(libraries):
    """Put the whole file together, or stop if a library has no usable licence text."""
    users = defaultdict(list)
    uncovered = []
    for package in libraries:
        label = f"{package['name']} {package['version']}"
        texts, covers_own_code = texts_of(package)
        if not covers_own_code:
            standard = standard_text_of(package, bool(texts))
            if standard is None:
                uncovered.append(f"  {label} ({package['license']}) {package['repository']}")
                continue
            texts.append(standard)
        for text in dict.fromkeys(texts):
            users[text].append(label)
    if uncovered:
        sys.exit("error: no licence text found for:\n" + "\n".join(uncovered))

    parts = [
        "Third-party licences",
        "",
        "gui4blockMesh itself is under the GPL-3.0-only, see LICENSE. The program also contains",
        "the libraries and fonts listed here, under their own licences. The list covers the Linux",
        "and the Windows program. Each licence text follows once, under the libraries that ship it.",
        "Where a library offers a choice of licences, any one of them may be used.",
        "",
        "Libraries:",
        "",
    ]
    for package in libraries:
        source = package["repository"] or f"https://crates.io/crates/{package['name']}"
        licence = package["license"] or "see its licence text"
        parts.append(f"  {package['name']} {package['version']}: {licence}, {source}")
    parts.append("  Rust standard library: MIT OR Apache-2.0, https://github.com/rust-lang/rust")
    for text, labels in sorted(users.items(), key=lambda entry: (entry[1][0], entry[0])):
        parts += ["", RULE, "Used by: " + ", ".join(labels), RULE, "", text]
    parts += ["", RULE, "Rust standard library", RULE, "", rust_library_notices(), ""]
    return "\n".join(parts)


def main():
    """Write the file named on the command line and say what it covers."""
    if len(sys.argv) != 2:
        sys.exit(__doc__.split("\n\n")[1])
    libraries = linked_libraries()
    Path(sys.argv[1]).write_text(document(libraries), encoding="utf-8", newline="\n")
    print(f"{sys.argv[1]}: licence texts of {len(libraries)} libraries")


if __name__ == "__main__":
    main()
