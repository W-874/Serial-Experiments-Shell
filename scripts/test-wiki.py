"""Safety and conversion tests. Uses a disposable Git checkout, never a network."""
from pathlib import Path
import tempfile
import unittest

import wiki


class Safety(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name).resolve()
        self.home = self.folder / "Home.md"
        self.files = {"Home.md": wiki.managed("Home.md", "# New home\n")}

    def test_preserve_human_pages_and_remove_only_retired_output(self):
        human = self.folder / "Local.md"
        human.write_text("Local edits")
        retired = self.folder / "Retired.md"
        retired.write_bytes(wiki.managed(retired.name, "Old"))
        changes = wiki.plan(self.folder, self.files)
        self.assertEqual([c.operation() for c in changes], ["remove", "add"])
        self.assertTrue(retired.exists())
        self.assertFalse(self.home.exists())
        wiki.apply_plan(changes)
        self.assertEqual(human.read_text(), "Local edits")
        self.assertFalse(retired.exists())
        self.assertEqual(wiki.plan(self.folder, self.files), [])

    def test_limited_explicit_adoption(self):
        self.home.write_text("Serial Experiments Shell")
        with self.assertRaises(ValueError):
            wiki.plan(self.folder, self.files)
        changes = wiki.plan(self.folder, self.files, adopt_home=True)
        self.assertEqual(len(changes), 1)
        self.home.write_text("Serial Experiments Shell\n\nHand-written introduction")
        with self.assertRaises(ValueError):
            wiki.plan(self.folder, self.files, adopt_home=True)
        with self.assertRaises(ValueError):
            wiki.apply_plan(changes)
        self.assertIn("Hand-written", self.home.read_text())

    def test_reject_edited_stale_or_renamed_files(self):
        for name in ("Home.md", "Stale.md"):
            path = self.folder / name
            path.write_bytes(wiki.managed(name, "Generated") + b"Local edit")
            with self.assertRaises(ValueError):
                wiki.plan(self.folder, self.files)
            path.unlink()
        (self.folder / "Copy.md").write_bytes(self.files["Home.md"])
        with self.assertRaises(ValueError):
            wiki.plan(self.folder, self.files)

    def test_alias_and_nested_collisions(self):
        for name in ("home.md", "HOME.markdown", "Home.rst", "folder/Home.md"):
            path = self.folder / name
            path.parent.mkdir(exist_ok=True)
            path.touch()
            with self.assertRaises(ValueError):
                wiki.plan(self.folder, self.files)
            path.unlink()

    def test_symlink_and_source_directory(self):
        self.home.symlink_to(self.folder / "nonexistent")
        with self.assertRaises(ValueError):
            wiki.plan(self.folder, self.files)
        for path in (wiki.ROOT, wiki.ROOT / "manual", wiki.ROOT.parent):
            with self.assertRaises(ValueError):
                wiki.outside(path)

    def test_only_clean_wiki_clones(self):
        wiki.git(self.folder, "init", "-q")
        wiki.git(self.folder, "remote", "add", "origin", wiki.BASE + ".git")
        with self.assertRaises(ValueError):
            wiki.verify_clone(self.folder)
        wiki.git(self.folder, "remote", "set-url", "origin", wiki.BASE + ".wiki.git")
        wiki.verify_clone(self.folder)
        self.home.touch()
        with self.assertRaises(ValueError):
            wiki.verify_clone(self.folder)

    def test_no_changes_inside_code(self):
        fragment = "```sh\necho '[sample](./x)'\n```\n"
        test = "[sample](./x)\n" + fragment
        self.assertEqual(wiki.transform(test, str.upper), "[SAMPLE](./X)\n" + fragment)
        with self.assertRaises(ValueError):
            wiki.transform("~~~toml\n", str.upper)

    def test_rebuild_and_preview(self):
        pages = wiki.generate()
        wiki.check(pages)
        self.assertEqual(pages, wiki.generate())
        preview = wiki.generate(self.folder)
        self.assertEqual(pages.keys(), preview.keys())
        self.assertIn(b"(Home-zh-CN.md)", preview["Home.md"])
        self.assertIn(wiki.RAW.encode(), pages["Gallery.md"])
        self.assertNotIn(wiki.RAW.encode(), preview["Gallery.md"])
        for name, data in preview.items():
            (self.folder / name).write_bytes(data)
        for name, data in preview.items():
            def local(line):
                for m in wiki.LINK.finditer(line):
                    url = m["url"].partition("#")[0]
                    if url and not url.startswith(wiki.EXTERNAL):
                        self.assertTrue((self.folder / wiki.unquote(url)).exists(), (name, url))
                return line
            wiki.transform(data.decode(), local)


if __name__ == "__main__":
    unittest.main()
