import datetime as dt
import importlib.machinery
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import unittest
from types import SimpleNamespace
from unittest import mock

sys.dont_write_bytecode = True
SCRIPT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "arch-autoupdate")
_loader = importlib.machinery.SourceFileLoader("arch_autoupdate", SCRIPT)
aa = importlib.util.module_from_spec(importlib.util.spec_from_loader(_loader.name, _loader))
_loader.exec_module(aa)

NOW = dt.datetime(2026, 12, 7, 12, 0, tzinfo=dt.timezone.utc)
CONF = {"threshold": "70", "news_days": "7", "stale_days": "30"}


def pkg(name, old, new, days_ago=1.0, repo="extra", base=None):
    return {"name": name, "old": old, "new": new, "repo": repo, "base": base or name,
            "built": NOW - dt.timedelta(days=days_ago), "size": 0}


def assessment(pending=(), acked=()):
    a = aa.Assessment(CONF, "/nonexistent", set(acked))
    a.pending = list(pending)
    return a


class FrozenTime(unittest.TestCase):
    def setUp(self):
        p = mock.patch.object(aa, "now", return_value=NOW)
        p.start()
        self.addCleanup(p.stop)


class Versions(unittest.TestCase):
    def test_upstream_nums_drop_epoch_pkgrel_and_vcs_suffix(self):
        self.assertEqual(aa.upstream_nums("1:6.12.3-2"), ("6.12.3", [6, 12, 3]))
        self.assertEqual(aa.upstream_nums("2.41+r5+g1234abc-1"), ("2.41", [2, 41]))
        self.assertEqual(aa.upstream_nums("1.2.3.r10.gabcdef-1"), ("1.2.3", [1, 2, 3]))

    def test_jump_sizes(self):
        self.assertEqual(aa.jump("6.17.9-1", "7.0.1-1"), "major")
        self.assertEqual(aa.jump("6.17.9-1", "6.18.0-1"), "minor")
        self.assertEqual(aa.jump("580.95.05-1", "580.105.08-1"), "minor")
        self.assertEqual(aa.jump("6.17.1-1", "6.17.2-1"), "patch")
        self.assertEqual(aa.jump("6.17.1-1", "6.17.1-2"), "rebuild")

    def test_vcs_build_of_the_same_release_is_a_patch(self):
        self.assertEqual(aa.jump("1.2.3+r5+gaaa-1", "1.2.3+r7+gbbb-1"), "patch")

    def test_age_factor_shrinks_with_age(self):
        self.assertEqual([aa.age_factor(d) for d in (0, 1.9, 2, 6.9, 7, 100)],
                         [1.0, 1.0, 0.5, 0.5, 0.25, 0.25])


class Categories(unittest.TestCase):
    def test_risky_packages(self):
        cases = {
            "linux-cachyos": "kernel", "linux-cachyos-headers": "kernel", "linux-lts": "kernel",
            "linux-firmware-nvidia": "firmware", "nvidia-utils": "nvidia", "lib32-nvidia-utils": "nvidia",
            "mesa": "mesa", "lib32-mesa": "mesa", "vulkan-radeon": "mesa", "glibc": "libc",
            "gcc-libs": "libc", "systemd-libs": "systemd", "limine": "boot", "mkinitcpio": "boot",
            "kwin": "plasma", "kf6-kio": "plasma", "qt6-base": "qt", "python": "python",
            "pacman": "pacman",
        }
        self.assertEqual({n: aa.category(n) for n in cases}, cases)

    def test_ordinary_packages_have_no_category(self):
        for n in ("firefox", "python-requests", "linux-api-headers", "pacman-contrib", "qtcreator"):
            self.assertIsNone(aa.category(n), n)


class Parsing(unittest.TestCase):
    def test_parse_built_reads_pacman_dates_in_utc(self):
        self.assertEqual(aa.parse_built("Sat Dec  6 09:31:00 2025"),
                         dt.datetime(2025, 12, 6, 9, 31, tzinfo=dt.timezone.utc))

    def test_parse_info_splits_records_and_joins_wrapped_lines(self):
        text = ("Name            : foo\nVersion         : 1.0-1\nDepends On      : a  b\n"
                "                  c\n\nName            : bar\nVersion         : 2.0-1\n")
        self.assertEqual(aa.parse_info(text), [
            {"Name": "foo", "Version": "1.0-1", "Depends On": "a  b c"},
            {"Name": "bar", "Version": "2.0-1"},
        ])

    def test_srcinfo_version(self):
        text = "pkgbase = foo\n\tpkgver = 1.2.3\n\tpkgrel = 2\n\tepoch = 1\n\npkgname = foo\n\tpkgver = 9.9\n"
        self.assertEqual(aa.srcinfo_version(text), ("1:1.2.3-2", "1.2.3"))
        self.assertEqual(aa.srcinfo_version("pkgbase = foo\n\tpkgver = 0.5\n"), ("0.5-1", "0.5"))
        self.assertEqual(aa.srcinfo_version("pkgbase = foo\n"), (None, None))

    def test_last_full_upgrade_takes_the_last_completed_one(self):
        log = "\n".join([
            "[2026-12-01T10:00:00+0200] [PACMAN] Running 'pacman -Syu'",
            "[2026-12-01T10:00:01+0200] [PACMAN] starting full system upgrade",
            "[2026-12-01T10:05:00+0200] [ALPM] transaction completed",
            "[2026-12-03T10:00:00+0200] [PACMAN] Running 'pacman -Syu'",
            "[2026-12-03T10:00:01+0200] [PACMAN] starting full system upgrade",
            "[2026-12-03T10:00:02+0200] [PACMAN] Running 'pacman -S foo'",
            "[2026-12-03T10:01:00+0200] [ALPM] transaction completed",
            "[2026-12-04T10:00:01+0200] [PACMAN] starting full system upgrade",
        ]) + "\n"
        with tempfile.NamedTemporaryFile("w", suffix=".log") as f:
            f.write(log)
            f.flush()
            with mock.patch.object(aa, "PACMAN_LOG", f.name):
                self.assertEqual(aa.last_full_upgrade(),
                                 dt.datetime(2026, 12, 1, 8, 0, 1, tzinfo=dt.timezone.utc))

    def test_no_completed_upgrade_gives_none(self):
        with tempfile.NamedTemporaryFile("w", suffix=".log") as f:
            f.write("[2026-12-04T10:00:01+0200] [PACMAN] starting full system upgrade\n")
            f.flush()
            with mock.patch.object(aa, "PACMAN_LOG", f.name):
                self.assertIsNone(aa.last_full_upgrade())


class ScoreAndVerdict(unittest.TestCase):
    def test_nothing_pending(self):
        self.assertEqual(assessment().verdict(), "nothing")

    def test_threshold_is_inclusive(self):
        a = assessment([pkg("foo", "1-1", "2-1")])
        a.take(30, "rule", "detail")
        self.assertEqual((a.score, a.verdict()), (70, "upgrade"))
        a.take(1, "rule", "detail")
        self.assertEqual((a.score, a.verdict()), (69, "hold"))

    def test_score_never_drops_below_zero(self):
        a = assessment([pkg("foo", "1-1", "2-1")])
        a.take(150, "rule", "detail")
        self.assertEqual(a.score, 0)

    def test_any_hold_stops_a_full_score(self):
        a = assessment([pkg("foo", "1-1", "2-1")])
        a.hold("feed down", needs_you=False)
        self.assertEqual((a.score, a.verdict()), (100, "hold"))
        self.assertIn("feed down", a.passing)

    def test_take_each_stops_at_the_cap_and_notes_the_rest(self):
        a = assessment()
        a.take_each(10, 25, "issue", ["a", "b", "c", "d"])
        self.assertEqual([p for p, _, _ in a.points], [10, 10, 5])
        self.assertEqual(a.notes, ["issue (over the cap): d"])


class Architecture(unittest.TestCase):
    def test_a_config_without_extra_arch_takes_plain_arch_pacman_conf_as_it_is(self):
        with tempfile.TemporaryDirectory() as d:
            conf = os.path.join(d, "arch-autoupdate.conf")
            with open(conf, "w") as f:
                f.write("[general]\npacman_conf = /etc/pacman.conf\n")
            with mock.patch.object(aa, "CONF_PATH", conf), \
                    mock.patch.object(aa, "sh", return_value=SimpleNamespace(stdout="x86_64\n")):
                a = aa.Assessment(aa.load_conf(), d, set())
                self.assertEqual(a.pacman_conf(), ("/etc/pacman.conf", False))


class Reboot(unittest.TestCase):
    def test_the_sigterm_of_its_own_reboot_ends_the_install_cleanly(self):
        code = ("import importlib.machinery, importlib.util, os, signal, time\n"
                f"l = importlib.machinery.SourceFileLoader('aa', {SCRIPT!r})\n"
                "aa = importlib.util.module_from_spec(importlib.util.spec_from_loader(l.name, l))\n"
                "l.exec_module(aa)\n"
                "aa.sh = lambda args: (os.kill(os.getpid(), signal.SIGTERM), time.sleep(5))\n"
                "aa.reboot()\n"
                "raise SystemExit(3)\n")
        self.assertEqual(subprocess.run([sys.executable, "-B", "-c", code], timeout=30).returncode, 0)


class Jumps(FrozenTime):
    def test_highest_jump_per_category_counts_with_its_age(self):
        a = assessment([
            pkg("linux-cachyos", "6.17.1-1", "6.17.2-1", days_ago=1),
            pkg("linux-cachyos-headers", "6.17.1-1", "6.17.2-1", days_ago=1),
            pkg("nvidia-utils", "580.95.05-1", "590.44.01-1", days_ago=3),
            pkg("firefox", "140.0-1", "141.0-1"),
            pkg("glibc", None, "2.42-1"),
        ])
        a.rule_jumps()
        self.assertEqual([(p, r) for p, r, _ in a.points], [(6, "kernel patch"), (15.0, "nvidia major")])
        self.assertEqual((a.score, a.verdict()), (79, "upgrade"))

    def test_fresh_desktop_major_holds(self):
        a = assessment([
            pkg("plasma-workspace", "6.5.4-1", "7.0.0-1", days_ago=0.5),
            pkg("linux-cachyos", "6.17.9-1", "6.18.0-1", days_ago=0.5),
        ])
        a.rule_jumps()
        self.assertEqual((a.score, a.verdict()), (40, "hold"))

    def test_the_same_major_ten_days_old_passes(self):
        a = assessment([pkg("plasma-workspace", "6.5.4-1", "7.0.0-1", days_ago=10)])
        a.rule_jumps()
        self.assertEqual((a.score, a.verdict()), (90, "upgrade"))


def rss(*items):
    body = "".join(
        f"<item><title>{t}</title><link>{l}</link><guid>{g}</guid>"
        f"<pubDate>{d:%a, %d %b %Y %H:%M:%S +0000}</pubDate><description>{desc}</description></item>"
        for t, l, g, d, desc in items)
    return f"<rss><channel>{body}</channel></rss>"


class News(FrozenTime):
    SINCE = NOW - dt.timedelta(days=5)
    ARCH, CACHY = (url for _, url, _, _ in aa.NEWS_FEEDS)

    def run_news(self, arch_items=(), cachy_items=(), pages=None, acked=(), down=(),
                 repos=("core", "extra", "multilib", "cachyos")):
        feeds = {self.ARCH: rss(*arch_items), self.CACHY: rss(*cachy_items)}
        pages = pages or {}

        def fetch(url, timeout=30):
            if url in down:
                raise OSError("timed out")
            if url in feeds:
                return feeds[url]
            return pages.get(url, "<html></html>")

        a = assessment([pkg("mesa", "25.2.7-1", "25.3.0-1"), pkg("linux-cachyos", "6.17.1-1", "6.17.2-1")],
                       acked=acked)
        with mock.patch.object(aa, "fetch", side_effect=fetch), \
                mock.patch.object(aa.Assessment, "repos", return_value=list(repos)):
            a.rule_news(self.SINCE)
        return a

    def test_manual_intervention_holds_and_names_the_ack(self):
        a = self.run_news([("foo 2.0 update requires manual intervention", "https://a/1", "g1",
                            NOW - dt.timedelta(days=1), "")])
        self.assertEqual(a.verdict(), "hold")
        self.assertEqual(len(a.holds), 1)
        self.assertIn("arch-autoupdate ack 'g1'", a.holds[0])
        self.assertNotIn(a.holds[0], a.passing)

    def test_acked_item_no_longer_holds(self):
        a = self.run_news([("foo 2.0 update requires manual intervention", "https://a/1", "g1",
                            NOW - dt.timedelta(days=1), "")], acked={"g1"})
        self.assertEqual(a.holds, [])
        self.assertTrue(any("(acknowledged)" in n for n in a.notes))

    def test_news_from_before_the_last_upgrade_is_ignored(self):
        a = self.run_news([("glibc requires manual intervention", "https://a/1", "g1",
                            self.SINCE - dt.timedelta(hours=1), "")])
        self.assertEqual((a.holds, a.news), ([], []))

    def test_manual_intervention_on_the_cachyos_page_body_holds(self):
        a = self.run_news(cachy_items=[("Release notes", "https://c/1", "c1", NOW - dt.timedelta(days=1),
                                        "short summary")],
                          pages={"https://c/1": "<p>Action required: rebuild your initramfs</p>"})
        self.assertEqual(len(a.holds), 1)

    def test_recent_news_naming_pending_packages_costs_points_up_to_the_cap(self):
        items = [(f"mesa note {i}", f"https://a/{i}", f"g{i}", NOW - dt.timedelta(days=1), "") for i in range(4)]
        a = self.run_news(items)
        self.assertEqual([p for p, _, _ in a.points], [5, 5, 5])
        self.assertEqual(a.score, 85)

    def test_a_longer_name_does_not_count_for_a_pending_package(self):
        a = self.run_news([("lib32-mesa and mesa-utils news", "https://a/1", "g1", NOW - dt.timedelta(days=1), "")])
        self.assertEqual(a.points, [])

    def test_cachyos_news_counts_only_with_a_cachyos_repo(self):
        arch_only = ("core", "extra", "multilib")
        a = self.run_news(cachy_items=[("Release notes", "https://c/1", "c1", NOW - dt.timedelta(days=1),
                                        "short summary")],
                          pages={"https://c/1": "<p>Action required: rebuild your initramfs</p>"},
                          repos=arch_only)
        self.assertEqual(a.holds, [])
        self.assertEqual(self.run_news(down={self.CACHY}, repos=arch_only).holds, [])

    def test_a_feed_that_does_not_answer_holds_without_needing_you(self):
        a = self.run_news(down={self.CACHY})
        self.assertEqual(a.verdict(), "hold")
        self.assertEqual(a.holds, list(a.passing))

    def test_no_completed_upgrade_holds(self):
        a = assessment([pkg("mesa", "25.2.7-1", "25.3.0-1")])
        a.rule_news(None)
        self.assertEqual(a.verdict(), "hold")


FACTS = {"amd": False, "intel_gpu": False, "tpm_unlock": False, "secure_boot": False,
         "modules": {"mt7921e", "nvidia_drm"}, "loaded": {"nvidia_drm"}}


class Issues(FrozenTime):
    def test_skip_reasons(self):
        a = assessment()
        self.assertEqual(a.issue_skip_reason("amdgpu: black screen on resume", FACTS),
                         "AMD hardware, this machine has none")
        self.assertEqual(a.issue_skip_reason("Secure Boot fails with shim", FACTS),
                         "Secure Boot, which is off here")
        self.assertEqual(a.issue_skip_reason("Kernel panic with mt7921e on resume", FACTS),
                         "driver mt7921e, not loaded here")
        self.assertIsNone(a.issue_skip_reason("nvidia_drm modeset hangs", FACTS))
        self.assertIsNone(a.issue_skip_reason("Black screen after upgrade", FACTS))
        self.assertIsNone(a.issue_skip_reason("amdgpu: black screen", dict(FACTS, amd=True)))

    def test_issue_title_filter(self):
        for t in ("Update to 25.3.1", "[Feature] add a flag", "Please bump to 6.18", "Package is out-of-date"):
            self.assertTrue(aa.ISSUE_SKIP_RE.search(t), t)
        for t in ("Black screen after update", "Crash in vkcube"):
            self.assertFalse(aa.ISSUE_SKIP_RE.search(t), t)

    def test_open_issues_against_the_new_versions_cost_points(self):
        arch = [{"title": "Crash in vkcube", "web_url": "https://g/1"},
                {"title": "Update to 25.3.1", "web_url": "https://g/2"},
                {"title": "amdgpu hang since 25.3", "web_url": "https://g/3"}]
        cachy = [{"title": "6.17.2 black screen", "html_url": "https://h/1", "created_at": "2026-12-07T00:00:00Z"},
                 {"title": "6.16 regression", "html_url": "https://h/2", "created_at": "2026-12-07T00:00:00Z"},
                 {"title": "6.17.2 fix", "html_url": "https://h/3", "created_at": "2026-12-07T00:00:00Z",
                  "pull_request": {}}]
        urls = []

        def fetch(url, timeout=30):
            urls.append(url)
            if "packages%2Fmesa/issues" in url:
                return aa.json.dumps(arch)
            if "CachyOS/linux-cachyos/issues" in url:
                return aa.json.dumps(cachy)
            raise AssertionError(f"unexpected fetch {url}")

        a = assessment([
            pkg("mesa", "25.2.7-1", "25.3.0-1", days_ago=1),
            pkg("lib32-mesa", "25.2.7-1", "25.3.0-1", days_ago=1, repo="multilib", base="mesa"),
            pkg("linux-cachyos", "6.17.1-1", "6.17.2-1", days_ago=1, repo="cachyos-v4"),
            pkg("systemd", "258.1-1", "258.1-2", days_ago=1, repo="core"),
        ])
        with mock.patch.object(aa, "fetch", side_effect=fetch), \
                mock.patch.object(aa.Assessment, "machine_facts", return_value=FACTS):
            a.rule_upstream_issues()
        self.assertEqual(len(urls), 2)
        self.assertEqual([d.split(" http")[0] for _, _, d in a.points],
                         ["mesa: Crash in vkcube", "linux-cachyos: 6.17.2 black screen"])
        self.assertEqual(a.score, 80)
        self.assertTrue(any("AMD hardware" in n for n in a.notes))


class AurChanges(unittest.TestCase):
    SUM_A, SUM_B = "a" * 64, "b" * 64

    def pkgbuild(self, ver, rel=1, extra=""):
        return (f"pkgname=foo\npkgver={ver}\npkgrel={rel}\n"
                f"source=(\"https://example.org/foo-{ver}.tar.gz\" \"https://example.org/foo-{ver.replace('.', '_')}.patch\")\n"
                f"sha256sums=('{self.SUM_A if ver == '1.2.3' else self.SUM_B}')\n{extra}")

    def srcinfo(self, ver, rel=1):
        return f"pkgbase = foo\n\tpkgver = {ver}\n\tpkgrel = {rel}\n\tsource = https://example.org/foo-{ver}.tar.gz\n"

    PACMAN_SL = ("core bash 5.3.20-1 [installed]\ncore libgcc 16.2.1-1 [installed: 16.2.0-1]\n"
                 "extra npm 11.0.0-1\nchaotic-aur paru 2.2.1-1 [installed]\n")

    def changes(self, old, new, extra_files=()):
        files = {"old": old, "new": new}

        def git(clone, *args):
            if args[0] == "diff":
                names = [n for n in ("PKGBUILD", ".SRCINFO") if old[n] != new[n]] + list(extra_files)
                return SimpleNamespace(stdout="\n".join(names))
            ref, name = args[1].split(":", 1)
            return SimpleNamespace(stdout=files[ref][name])

        with mock.patch.object(aa, "git", side_effect=git), \
                mock.patch.object(aa, "sh", return_value=SimpleNamespace(stdout=self.PACMAN_SL)):
            return aa.aur_changes("/clone", "old", "new")

    def tree(self, ver, rel=1, extra=""):
        return {"PKGBUILD": self.pkgbuild(ver, rel, extra), ".SRCINFO": self.srcinfo(ver, rel)}

    def test_version_and_checksum_bump_is_plain(self):
        self.assertEqual(self.changes(self.tree("1.2.3"), self.tree("1.3.0")), [])

    def test_pkgrel_bump_is_plain(self):
        self.assertEqual(self.changes(self.tree("1.2.3"), self.tree("1.2.3", rel=2)), [])

    def test_a_checksum_bump_in_a_list_of_several_is_plain(self):
        def tree(ver, a, b):
            t = self.tree(ver)
            t["PKGBUILD"] += f"sha256sums_x86_64=('{a}'\n                   \"{b}\")\n"
            t[".SRCINFO"] += f"\tsha256sums_x86_64 = {a}\n\tsha256sums_x86_64 = {b}\n"
            return t
        self.assertEqual(self.changes(tree("1.2.3", "c" * 64, "d" * 64), tree("1.3.0", "e" * 64, "0" * 64)), [])

    def test_a_quoted_or_dotted_pkgrel_is_plain(self):
        for rel in ("'2'", '"2"', "1.1"):
            with self.subTest(rel=rel):
                self.assertEqual(self.changes(self.tree("1.2.3"), self.tree("1.2.3", rel=rel)), [])

    def test_a_pkgrel_that_is_not_a_number_needs_approval(self):
        for rel in ("2; true", "$(true)", "2 # note", "'2"):
            with self.subTest(rel=rel):
                new = {"PKGBUILD": self.pkgbuild("1.2.3", rel), ".SRCINFO": self.srcinfo("1.2.3", 2)}
                self.assertEqual(self.changes(self.tree("1.2.3"), new),
                                 ["PKGBUILD: -pkgrel=@N@", f"PKGBUILD: +pkgrel={rel}"])

    def test_an_epoch_that_is_not_a_number_needs_approval(self):
        old, new = self.tree("1.2.3", extra="epoch=1\n"), self.tree("1.2.3", rel=2, extra="epoch=1; true\n")
        self.assertEqual(self.changes(old, new), ["PKGBUILD: -epoch=@N@", "PKGBUILD: +epoch=1; true"])

    def test_a_version_with_other_characters_needs_approval(self):
        new = self.tree("1.3.0; true")
        self.assertIn("PKGBUILD: +pkgver=1.3.0; true", self.changes(self.tree("1.2.3"), new))

    def test_a_new_source_commit_needs_approval(self):
        old, new = (self.tree(v, extra=f"_commit={c * 40}\n") for v, c in (("1.2.3", "a"), ("1.3.0", "b")))
        self.assertEqual(self.changes(old, new), [f"PKGBUILD: -_commit={'a' * 40}", f"PKGBUILD: +_commit={'b' * 40}"])

    def test_a_new_install_script_needs_approval(self):
        self.assertEqual(self.changes(self.tree("1.2.3"), self.tree("1.3.0", extra="install=foo.install\n")),
                         ["PKGBUILD: +install=foo.install"])

    def test_a_new_source_host_needs_approval(self):
        new = self.tree("1.3.0")
        new["PKGBUILD"] = new["PKGBUILD"].replace("example.org/foo-1.3.0", "elsewhere.example/foo-1.3.0")
        self.assertTrue(self.changes(self.tree("1.2.3"), new))

    def with_deps(self, ver, array, *lines):
        t = self.tree(ver, extra=array + "\n")
        t[".SRCINFO"] += "".join(f"\t{l}\n" for l in lines)
        return t

    def test_dependencies_installed_from_arch_are_plain(self):
        old = self.with_deps("1.2.3", "depends=('glibc'\n         'gcc-libs')", "depends = glibc", "depends = gcc-libs")
        new = self.with_deps("1.3.0", "depends=('bash'\n         \"glibc\"\n         libgcc)",
                             "depends = bash", "depends = glibc", "depends = libgcc")
        self.assertEqual(self.changes(old, new), [])

    def test_a_first_dependency_list_of_any_kind_is_plain(self):
        for kind in ("depends", "makedepends", "checkdepends", "depends_x86_64"):
            with self.subTest(kind=kind):
                new = self.with_deps("1.3.0", f"{kind}=('bash>=5')", f"{kind} = bash>=5")
                self.assertEqual(self.changes(self.tree("1.2.3"), new), [])
        new = self.with_deps("1.3.0", "optdepends=('bash: for $(its) scripts')", "optdepends = bash: for $(its) scripts")
        self.assertEqual(self.changes(self.tree("1.2.3"), new), [])

    def test_a_dropped_dependency_is_plain(self):
        old = self.with_deps("1.2.3", "depends=('from-aur' 'bash')", "depends = from-aur", "depends = bash")
        new = self.with_deps("1.3.0", "depends=('bash')", "depends = bash")
        self.assertEqual(self.changes(old, new), [])

    def test_a_dependency_not_installed_from_arch_needs_approval(self):
        for name in ("npm", "paru", "from-aur", "libfoo.so"):
            with self.subTest(name=name):
                new = self.with_deps("1.3.0", f"depends=('bash' '{name}>=2')", "depends = bash", f"depends = {name}>=2")
                self.assertEqual(self.changes(self.tree("1.2.3"), new),
                                 [f"new dependency {name}, not installed from Arch's repositories"])

    def test_a_dependency_only_one_of_the_two_files_names_needs_approval(self):
        for array, line in (("depends=('from-aur')", "depends = bash"), ("depends=('bash')", "depends = from-aur")):
            with self.subTest(array=array):
                self.assertEqual(self.changes(self.tree("1.2.3"), self.with_deps("1.3.0", array, line)),
                                 ["new dependency from-aur, not installed from Arch's repositories"])

    def test_a_dependency_list_bash_would_run_needs_approval(self):
        for array in ('depends=("$(true)" bash)', "depends=(bash $(true))", "depends=(bash `true`)", "depends=(bash); true",
                      "depends=(bash) # note", 'depends=("bash" "\\$x")', "depends=(bash <(true))", "depends = bash",
                      "depends=(bash)$(true)", "depends_$(true)=(bash)", "depends=('bash'$(true))", "depends=(ba*)"):
            with self.subTest(array=array):
                self.assertEqual(self.changes(self.tree("1.2.3"), self.with_deps("1.3.0", array, "depends = bash")),
                                 [f"PKGBUILD: +{array}"])

    def test_another_changed_file_needs_approval(self):
        self.assertEqual(self.changes(self.tree("1.2.3"), self.tree("1.3.0"), extra_files=["foo.install"]),
                         ["changed file foo.install"])


class AurBaseline(unittest.TestCase):
    OLD, OTHER, NEW = "a" * 40, "b" * 40, "f" * 40

    def baseline(self, ancestors=(), **records):
        def git(clone, *args):
            self.assertEqual((args[:2], args[3]), (("merge-base", "--is-ancestor"), self.NEW))
            return SimpleNamespace(returncode=0 if args[2] in ancestors else 1)

        with tempfile.TemporaryDirectory() as d, mock.patch.object(aa, "AUR_DIR", d), \
                mock.patch.object(aa, "git", side_effect=git):
            for kind, commit in records.items():
                with open(os.path.join(d, f"foo.{kind}"), "w") as f:
                    f.write(commit + "\n")
            return aa.aur_baseline("foo", "/clone", self.NEW)

    def test_the_build_on_record_is_the_baseline(self):
        self.assertEqual(self.baseline([self.OLD, self.OTHER], built=self.OLD, approved=self.OTHER), self.OLD)

    def test_an_approved_commit_is_the_baseline_without_a_build(self):
        self.assertEqual(self.baseline([self.OLD], approved=self.OLD), self.OLD)

    def test_no_record_gives_no_baseline(self):
        self.assertIsNone(self.baseline([self.OLD]))

    def test_a_record_the_new_commit_does_not_follow_gives_no_baseline(self):
        self.assertIsNone(self.baseline([], built=self.OLD))

    def test_an_empty_record_gives_no_baseline(self):
        self.assertIsNone(self.baseline([""], built=""))

    def test_an_approved_commit_stands_in_for_an_unusable_build_record(self):
        self.assertEqual(self.baseline([self.OLD], built=self.OTHER, approved=self.OLD), self.OLD)


class AurUpdateCase(unittest.TestCase):
    NEW = "f" * 40

    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.dir = d.name
        os.makedirs(os.path.join(self.dir, "aur", "foo", ".git"))
        for name, value in (("AUR_DIR", "aur"), ("AUR_PKGS", "pkgs"), ("AUR_BUILD", "build")):
            p = mock.patch.object(aa, name, os.path.join(self.dir, value))
            p.start()
            self.addCleanup(p.stop)

    def update(self, changes, approved=None, pending=False, pkgbuild="", only=None, baseline="0" * 40):
        if approved:
            with open(os.path.join(self.dir, "aur", "foo.approved"), "w") as f:
                f.write(approved + "\n")

        def sh(args, **kw):
            return SimpleNamespace(stdout="", returncode=0)

        def git(clone, *args):
            return SimpleNamespace(stdout=pkgbuild if args[0] == "show" else self.NEW + "\n")

        u = aa.AurUpdates(pending, only)
        with mock.patch.object(aa, "sh", side_effect=sh), \
                mock.patch.object(aa, "git", side_effect=git), \
                mock.patch.object(aa, "aur_baseline", return_value=baseline), \
                mock.patch.object(aa, "aur_changes", return_value=changes), \
                mock.patch.object(aa, "aur_build", return_value=[]) as build:
            try:
                u.update("foo", ["foo"], {"foo": "1.2.3-1"}, {"foo": {"Version": "1.3.0-1"}})
            except RuntimeError as e:
                return build.called, str(e)
        return build.called, u.lines[0]


class AurApproval(AurUpdateCase):
    def test_plain_bump_builds(self):
        built, line = self.update([])
        self.assertTrue(built)
        self.assertIn("only its version, checksums or dependencies changed", line)

    def test_unapproved_change_does_not_build(self):
        built, msg = self.update(["PKGBUILD: +install=foo.install"])
        self.assertFalse(built)
        self.assertIn("sudo arch-autoupdate aur-approve foo", msg)

    def test_an_update_with_no_baseline_does_not_build(self):
        built, msg = self.update([], baseline=None)
        self.assertFalse(built)
        self.assertIn("no record of the commit the installed build came from", msg)
        self.assertIn(os.path.join(self.dir, "aur", "foo", "PKGBUILD"), msg)
        self.assertIn("sudo arch-autoupdate aur-approve foo", msg)

    def test_approval_builds_an_update_with_no_baseline(self):
        built, _ = self.update([], approved=self.NEW, baseline=None)
        self.assertTrue(built)

    def test_approval_of_an_older_commit_does_not_build(self):
        built, _ = self.update(["PKGBUILD: +install=foo.install"], approved="e" * 40)
        self.assertFalse(built)

    def test_approval_of_this_commit_builds(self):
        built, line = self.update(["PKGBUILD: +install=foo.install"], approved=self.NEW)
        self.assertTrue(built)
        self.assertIn("approved by hand", line)


class AurWhileRepoUpgradePending(AurUpdateCase):
    COMPILES = "prepare() {\n  patch -p1 < fix.patch\n}\n\nbuild() {\n  make\n}\n\npackage() {\n  make install\n}\n"
    REPACKAGES = "package() {\n  bsdtar -xf data.tar.xz -C \"$pkgdir\"\n}\n"

    def test_build_step_waits_for_the_repo_upgrade(self):
        built, line = self.update([], pending=True, pkgbuild=self.COMPILES)
        self.assertFalse(built)
        self.assertIn("foo 1.3.0-1 waits until the repo upgrade is installed", line)

    def test_no_build_step_builds_at_once(self):
        built, line = self.update([], pending=True, pkgbuild=self.REPACKAGES)
        self.assertTrue(built)
        self.assertIn("built foo 1.3.0-1", line)

    def test_build_step_builds_when_nothing_is_pending(self):
        built, _ = self.update([], pkgbuild=self.COMPILES)
        self.assertTrue(built)

    def run_with_missing_deps(self, pending):
        def sh(args, **kw):
            return SimpleNamespace(stdout="foo 1.2.3-1\n" if args[1] == "-Qm" else "1\n", returncode=0)

        reply = json.dumps({"results": [{"Name": "foo", "Version": "1.3.0-1", "PackageBase": "foo"}]})
        u = aa.AurUpdates(pending)
        with mock.patch.object(aa, "sh", side_effect=sh), mock.patch.object(aa, "fetch", return_value=reply), \
                mock.patch.object(u, "update", side_effect=aa.MissingDeps("needs libbar>=2 installed first")):
            u.run()
        return u

    def test_missing_dependency_waits_for_the_repo_upgrade(self):
        u = self.run_with_missing_deps(True)
        self.assertEqual(u.needs_you, [])
        self.assertIn("foo needs libbar>=2 installed first, so it waits", u.lines[0])

    def test_missing_dependency_needs_you_when_nothing_is_pending(self):
        u = self.run_with_missing_deps(False)
        self.assertEqual(u.needs_you, ["AUR foo: needs libbar>=2 installed first"])

    def test_build_step_is_found_however_it_is_spaced(self):
        for text in ("build() {\n", "build () {\n", "  build()\n{\n"):
            self.assertTrue(aa.has_build_step("pkgver=1\n" + text), text)
        for text in ("package() {\n", "_build() {\n", "# build() {\n", "makedepends=(cmake)\n"):
            self.assertFalse(aa.has_build_step("pkgver=1\n" + text), text)


class AurInstallNow(AurUpdateCase):
    CONF = {"aur_now": "app other", "pacman_conf": "/etc/pacman.conf"}

    def install(self, returncode, conf=None):
        self.files = {}
        for base in ("app", "lib"):
            self.files[base] = os.path.join(self.dir, f"{base}-1.3.0-1-x86_64.pkg.tar.zst")
            open(self.files[base], "w").close()
        u = aa.AurUpdates(True)
        u.built = [{"base": b, "commit": b[0] * 40, "files": [self.files[b]], "version": "1.3.0-1"}
                   for b in ("app", "lib")]
        self.calls = []

        def sh(args, **kw):
            self.calls.append(args)
            return SimpleNamespace(stdout="", stderr="error: failed to commit\n", returncode=returncode)

        with mock.patch.object(aa, "sh", side_effect=sh), mock.patch.object(aa, "note_updated") as self.noted:
            u.install_now(conf or self.CONF)
        return u

    def test_named_package_installs_and_the_rest_stays_for_the_boot(self):
        u = self.install(0)
        self.assertEqual(self.calls, [["pacman", "-U", "--noconfirm", "--config", "/etc/pacman.conf",
                                       self.files["app"]]])
        self.assertEqual([b["base"] for b in u.built], ["lib"])
        with open(os.path.join(self.dir, "aur", "app.built")) as f:
            self.assertEqual(f.read(), "a" * 40 + "\n")
        self.assertFalse(os.path.exists(self.files["app"]))
        self.assertTrue(os.path.exists(self.files["lib"]))
        self.assertIn("installed app 1.3.0-1 now", u.lines[0])
        self.assertEqual(self.noted.call_count, 1)

    def test_failed_install_stays_for_the_boot(self):
        u = self.install(1)
        self.assertEqual([b["base"] for b in u.built], ["app", "lib"])
        self.assertTrue(os.path.exists(self.files["app"]))
        self.assertFalse(os.path.exists(os.path.join(self.dir, "aur", "app.built")))
        self.assertIn("app 1.3.0-1 did not install now, so it waits for the next boot: error: failed to commit",
                      u.lines[0])
        self.noted.assert_not_called()

    def test_nothing_installs_now_unless_named(self):
        u = self.install(0, {"aur_now": "", "pacman_conf": "/etc/pacman.conf"})
        self.assertEqual(self.calls, [])
        self.assertEqual(len(u.built), 2)


class AurOnlyTheNamed(AurUpdateCase):
    def test_the_rest_are_left_alone(self):
        def sh(args, **kw):
            return SimpleNamespace(stdout="app 1.2.3-1\ngone 0.1-1\nlib 1.2.3-1\n" if args[1] == "-Qm" else "1\n",
                                   returncode=0)

        reply = json.dumps({"results": [{"Name": n, "Version": "1.3.0-1", "PackageBase": n} for n in ("app", "lib")]})
        u = aa.AurUpdates(only={"app"})
        with mock.patch.object(aa, "sh", side_effect=sh), mock.patch.object(aa, "fetch", return_value=reply), \
                mock.patch.object(u, "update") as update:
            u.run()
        self.assertEqual([c.args[0] for c in update.call_args_list], ["app"])
        self.assertEqual(u.lines, [])

    def test_a_build_step_waits_for_the_next_check(self):
        built, line = self.update([], pkgbuild=AurWhileRepoUpgradePending.COMPILES, only={"foo"})
        self.assertFalse(built)
        self.assertIn("foo 1.3.0-1 waits for the next check, since it has a build step", line)

    def test_no_build_step_builds(self):
        built, line = self.update([], pkgbuild=AurWhileRepoUpgradePending.REPACKAGES, only={"foo"})
        self.assertTrue(built)
        self.assertIn("built foo 1.3.0-1", line)


class AurNowCommand(unittest.TestCase):
    def run_it(self, aur_now="app", staged=False, locked=False):
        self.conf = {"aur_now": aur_now, "pacman_conf": "/etc/pacman.conf"}
        self.aur = mock.Mock(lines=["AUR: installed app 1.3.0-1 now"], needs_you=["AUR app: makepkg failed"])
        with mock.patch.object(aa, "need_root"), mock.patch.object(aa, "load_conf", return_value=self.conf), \
                mock.patch.object(aa, "staged_here", return_value=staged), \
                mock.patch.object(aa.os.path, "exists", return_value=locked), \
                mock.patch.object(aa, "AurUpdates", return_value=self.aur) as self.made, \
                mock.patch.object(aa, "log") as self.log, mock.patch("builtins.print") as self.printed:
            aa.cmd_aur_now(None)

    def test_it_installs_what_is_named_and_logs_it(self):
        self.run_it("app other")
        self.made.assert_called_once_with(only={"app", "other"})
        self.aur.run.assert_called_once_with()
        self.aur.install_now.assert_called_once_with(self.conf)
        kind, text = self.log.call_args.args
        self.assertEqual(kind, "aur-now")
        self.assertIn("AUR: installed app 1.3.0-1 now\nleft to the next check: AUR app: makepkg failed", text)

    def skipped(self, why, **kw):
        self.run_it(**kw)
        self.made.assert_not_called()
        self.log.assert_not_called()
        self.assertIn(why, self.printed.call_args.args[0])

    def test_nothing_named_does_nothing(self):
        self.skipped("aur_now names no package", aur_now="")

    def test_a_busy_pacman_is_left_alone(self):
        self.skipped("pacman is busy", locked=True)

    def test_a_staged_upgrade_goes_first(self):
        self.skipped("an upgrade is staged", staged=True)


if __name__ == "__main__":
    unittest.main()
