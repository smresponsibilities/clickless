import copy
import unittest
from release_recovery import CANDIDATE, MAC, REPO, plan

SHA = "a" * 40


def fixture():
    run = {"id": 1, "head_sha": SHA, "head_branch": "main", "event": "workflow_dispatch",
           "path": ".github/workflows/release.yml", "head_repository": {"full_name": REPO},
           "status": "completed", "conclusion": "failure"}
    names = ["validate", "assemble", "tested-builds / universal-macos", "ubuntu-deb / package",
             "installed-packages / installed (windows-latest, Clickless-windows-x64.zip)",
             "installed-packages / installed (ubuntu-24.04, Clickless-linux-x64.tar.gz)", MAC, "draft-release"]
    jobs = [{"name": n, "id": i + 1, "status": "completed",
             "conclusion": "cancelled" if n == MAC else "skipped" if n == "draft-release" else "success"}
            for i, n in enumerate(names)]
    artifacts = [{"id": 9, "name": CANDIDATE, "expired": False, "digest": "sha256:" + "b" * 64, "size_in_bytes": 100}]
    return run, jobs, artifacts


class RecoveryTests(unittest.TestCase):
    def test_cancelled_job_only(self):
        r, j, a = fixture()
        result = plan(r, j, a, SHA)
        self.assertEqual(result["job_id"], 7)
        self.assertEqual(result["command"], ["gh", "run", "rerun", "1", "--job", "7", "--repo", REPO])

    def test_unsafe_cases(self):
        cases = [
            ("wrong SHA", lambda r, j, a: r.update(head_sha="c" * 40)),
            ("tag event", lambda r, j, a: r.update(event="push")),
            ("still running", lambda r, j, a: r.update(status="in_progress")),
            ("real mac failure", lambda r, j, a: j[6].update(conclusion="failure")),
            ("other failure", lambda r, j, a: j[3].update(conclusion="failure")),
            ("missing assembly", lambda r, j, a: j.pop(1)),
            ("expired artifact", lambda r, j, a: a[0].update(expired=True)),
            ("duplicate artifact", lambda r, j, a: a.append(copy.deepcopy(a[0]))),
            ("unexpected draft", lambda r, j, a: j[7].update(conclusion="success")),
        ]
        for name, mutate in cases:
            with self.subTest(name=name):
                r, j, a = fixture()
                mutate(r, j, a)
                with self.assertRaises(ValueError):
                    plan(r, j, a, SHA)


if __name__ == "__main__":
    unittest.main()
