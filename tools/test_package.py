"""Verify the assembled CLI and reject altered or ambiguous distribution inputs."""
import io
import json
import os
from pathlib import Path
import tempfile
import unittest
import zipfile

import package


class Distribution(unittest.TestCase):
    def test_real_archive_rebuild_and_tamper(self):
        binary = Path(os.environ.get("AXIOVEN_BIN", "target/distribution/release/axioven")).resolve()
        name, files = package.contents(binary)
        first = package.archive(name, files)
        rebuilt = package.archive(name, dict(reversed(list(files.items()))))
        self.assertEqual(package.sha(first), package.sha(rebuilt))
        package.verify(first, name, files)
        self.assertEqual(json.loads(files["release.json"])["executableSha256"],
                         package.sha(binary.read_bytes()))
        self.assertIn("examples/bank/axioven.toml", files)
        for member in ("examples/web/web.axv", "examples/web/specs/login.spec.md",
                       "examples/rest/rest.axv", "examples/rest/specs/tasks.spec.axv"):
            self.assertEqual(files[member], (package.ROOT / member).read_bytes())
        self.assertIn(b"web serve", files["README.md"])
        self.assertIn(b"rest serve", files["README.md"])
        for project in ("verified", "rejections"):
            companion = f"examples/{project}/specs/transfer.spec.md"
            self.assertEqual(files[companion], (package.ROOT / companion).read_bytes())
        self.assertNotIn("examples/bank/target/axioven/app", files)
        changed = dict(files, LICENSE=b"changed")
        with self.assertRaisesRegex(ValueError, "contents changed"):
            package.verify(package.archive(name, changed), name, files)
        with self.assertRaisesRegex(ValueError, "Unexpected file list"):
            package.verify(package.archive(name, dict(files, extra=b"")), name, files)

    def test_no_traversal_or_overwrite(self):
        for name in ("../escape", "/absolute", "a//b", "a/./b", "a\\b", ".git/config"):
            with self.subTest(name=name), self.assertRaises(ValueError):
                package.archive("root", {name: b""})
        with tempfile.TemporaryDirectory() as output:
            binary = Path(os.environ.get("AXIOVEN_BIN", "target/distribution/release/axioven")).resolve()
            with self.assertRaises(FileExistsError):
                package.assemble(binary, None, Path(output))
            self.assertEqual(list(Path(output).iterdir()), [])

    def test_editor_rejects_mismatches_and_bundled_compilers(self):
        def bundle(version, extra=None):
            data = io.BytesIO()
            with zipfile.ZipFile(data, "w") as z:
                z.writestr("extension/package.json", json.dumps({
                    "name": "axioven", "version": version, "publisher": "ktoyou"}))
                z.writestr("extension.vsixmanifest",
                           f'<Package><Identity Id="axioven" Publisher="ktoyou" Version="{version}"/></Package>')
                z.writestr("[Content_Types].xml", "<Types/>")
                z.writestr("extension/extension.cjs", "")
                z.writestr("extension/node_modules/vscode-languageclient/node.js", "")
                if extra:
                    z.writestr(extra, "")
            return data
        with self.assertRaisesRegex(ValueError, "mismatch"):
            package.editor(bundle("0.0.0"))
        for name in ("extension/bin/axioven", "extension/test/secrets", "extension/../secrets"):
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, "member"):
                package.editor(bundle(package.VERSION, name))
        self.assertEqual(package.editor(bundle(package.VERSION)), package.editor(bundle(package.VERSION)))


if __name__ == "__main__":
    unittest.main()
