"""Tests of the admin page against a made-up GitHub on this PC: python tools\\admin\\test_admin.py
With --demo it shows the page with that made-up data instead. Never talks to the real GitHub."""
import datetime as dt, json, re, sys, tempfile, threading, unittest, urllib.error, urllib.parse, urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import admin

NOW = dt.datetime.now(dt.timezone.utc)
def back(days, hours=0): return (NOW - dt.timedelta(days=days, hours=hours)).strftime("%Y-%m-%dT%H:%M:%SZ")
def person(login, kind="User"): return {"login": login, "type": kind}

FORM = """### What happened, and what did you expect?

The dock stays behind the window <img src=x onerror=alert(1)> after I wake the PC.

See [the guide](https://example.com/guide) and https://example.com/a?b=1.

### Version of the app

1.0.0

### Version of Windows

24H2, 26100.1234

### Graphics card, monitors and scaling

_No response_

### Crash report

```text
### Version of the app
fault at dock+0x1f
```"""

class FakeGitHub:
    """Remembers what is changed, as GitHub does."""
    def __init__(self, token="good"):
        self.token, self.seen, self.fail = token, [], {}
        def issue(n, title, labels, days, votes=0, body="Text", login="visitor", assoc="NONE", state="open", reason=None):
            return {"number": n, "title": title, "labels": [{"name": l} for l in labels], "created_at": back(days), "updated_at": back(days / 2), "user": person(login), "author_association": assoc, "state": state,
                    "state_reason": reason, "body": body, "comments": 0, "reactions": {"+1": votes}, "html_url": f"https://github.com/{admin.REPO}/issues/{n}"}
        self.issues = {i["number"]: i for i in [
            issue(1, "Dock stays behind windows after sleep", ["bug"], 9, body=FORM), issue(2, "Let me put the bar at the bottom", ["enhancement"], 8, 12), issue(3, "Weather in the notch", ["enhancement", "idea: planned"], 7, 31),
            issue(4, "Arabic translation", ["enhancement"], 6, 4, state="closed", reason="completed"), issue(5, "A paid version", ["enhancement"], 5, state="closed", reason="not_planned"),
            issue(6, "Which font is this?", ["question"], 4, login="owner", assoc="OWNER"), issue(8, "Crash when a monitor is unplugged", ["bug", "priority: high"], .1, 2, body=FORM)]}
        self.comments = {n: [] for n in self.issues}
        self.say(1, "owner", "OWNER", "Thanks. Does it also happen with one monitor?", 5); self.say(1, "helper[bot]", "NONE", "A bot was here.", 4, "Bot")
        self.say(2, "owner", "OWNER", "What would you use it for?", 5); self.say(2, "visitor", "NONE", "My laptop is tall.", 2)
        self.labels = ["bug", "enhancement", "question", "help wanted"]
        me = self
        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *_): pass
            def run(self):
                size = int(self.headers.get("Content-Length") or 0)
                data = json.loads(self.rfile.read(size)) if size else None
                url = urllib.parse.urlparse(self.path)
                path, query = url.path.removeprefix(f"/repos/{admin.REPO}"), dict(urllib.parse.parse_qsl(url.query))
                me.seen.append((self.command, path, data))
                status, answer = me.fail.get(path) or me.answer(self.command, path, query, data, self.headers.get("Authorization") == f"Bearer {me.token}")
                body = b"" if answer is None else json.dumps(answer).encode()
                self.send_response(status)
                if status == 302: self.send_header("Location", answer)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)
            do_GET = do_POST = do_PATCH = do_DELETE = run
        self.web = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.url = f"http://127.0.0.1:{self.web.server_port}"
        threading.Thread(target=self.web.serve_forever, args=(.02,), daemon=True).start()

    def say(self, n, login, assoc, text, days=0, kind="User"):
        self.comments[n].append({"user": person(login, kind), "author_association": assoc, "body": text, "created_at": back(days), "issue_url": f"https://api.github.com/repos/{admin.REPO}/issues/{n}"})
        self.issues[n]["comments"] = len(self.comments[n])

    def answer(self, method, path, query, data, known):
        page, size = int(query.get("page", 1)), int(query.get("per_page", 30))
        cut = lambda items: (200, items[(page - 1) * size:page * size])
        if method != "GET" and not known: return 403, {"message": "no"}
        if path.startswith(("/traffic", "/stargazers")) and not known: return 401, {"message": "Requires authentication"}
        if m := re.fullmatch(r"/issues/(\d+)(/.*)?", path):
            n, rest = int(m[1]), m[2] or ""
            if n not in self.issues: return 404, {"message": "Not Found"}
            issue = self.issues[n]
            if rest == "" and method == "PATCH": issue.update(data); return 200, issue
            if rest == "": return 200, issue
            if rest == "/comments" and method == "POST": self.say(n, "owner", "OWNER", data["body"]); return 201, {}
            if rest == "/comments": return cut(self.comments[n])
            if rest == "/labels": issue["labels"] += [{"name": l} for l in data["labels"]]; return 200, []
            name = urllib.parse.unquote(rest.removeprefix("/labels/"))
            if name not in [l["name"] for l in issue["labels"]]: return 404, {"message": "Label does not exist"}
            issue["labels"] = [l for l in issue["labels"] if l["name"] != name]
            return 200, []
        if path == "/labels" and method == "POST":
            if data["name"] in self.labels: return 422, {"message": "Validation Failed"}
            self.labels.append(data["name"]); return 201, {}
        asset = lambda name, n: {"name": name, "download_count": n}
        release = lambda v, days, n, **more: {"tag_name": v, "published_at": back(days), "draft": False, "prerelease": False, "html_url": f"https://github.com/{admin.REPO}/releases/tag/{v}", "assets": [asset("Silken-x-setup.exe", 3), asset("Silken-setup.exe", n), asset("Silken-x-setup.exe.sha256", 50), asset("symbols-x.zip", 9)], **more}
        day = lambda n: back(n)[:10] + "T00:00:00Z"
        security = [{"summary": "Clipboard page shows a password", "state": "triage", "html_url": "https://github.com/x", "created_at": back(1)}]
        fixed = {
            "": lambda: (200, {"stargazers_count": 104, "forks_count": 1, "created_at": back(40)}),
            "/issues": lambda: cut(sorted(self.issues.values(), key=lambda i: -i["number"]) + [{"number": 7, "pull_request": {}, "state": "open", "comments": 0}]),
            "/issues/comments": lambda: cut(sorted((c for l in self.comments.values() for c in l), key=lambda c: c["created_at"], reverse=True)),
            "/releases": lambda: cut([release("v1.1.0", 3, 420), release("v1.0.0", 30, 1201), release("v2.0.0", 0, 999, draft=True)]),
            "/traffic/views": lambda: (200, {"count": 940, "uniques": 310, "views": [{"timestamp": day(n), "count": 40 + n * 7 % 50, "uniques": 15 + n * 3 % 14} for n in range(13, -1, -1) if n != 5]}),
            "/traffic/popular/referrers": lambda: (200, [{"referrer": "reddit.com", "count": 410, "uniques": 180}, {"referrer": "Google", "count": 90, "uniques": 60}]),
            "/traffic/popular/paths": lambda: (200, [{"path": f"/{admin.REPO}", "count": 700, "uniques": 290}]),
            "/labels": lambda: cut([{"name": l} for l in self.labels]),
            "/pulls": lambda: (200, [{"number": 7, "title": "Fix a typo", "user": person("helper"), "html_url": "https://github.com/x", "created_at": back(1), "draft": False}]),
            "/stargazers": lambda: cut([{"starred_at": back(110 - n), "user": person(f"fan{n}")} for n in range(1, 105)]),
            "/forks": lambda: (200, [{"owner": person("helper"), "html_url": "https://github.com/helper/x", "created_at": back(2)}]),
            "/actions/runs": lambda: (200, {"workflow_runs": [{"name": n, "event": e, "conclusion": c, "status": "completed", "created_at": back(1), "html_url": "https://github.com/x", "head_branch": "main"} for n, e, c in [("Check", "pull_request", "failure"), ("Check", "push", "success"), ("Check", "push", "failure"), ("Release", "push", "success")]]}),
            "/private-vulnerability-reporting": lambda: (200, {"enabled": False}),
            "/security-advisories": lambda: (200, [a for a in security if a["state"] == query["state"]]),
        }
        return fixed[path]() if path in fixed else (404, {"message": "Not Found"})


class Tests(unittest.TestCase):
    def setUp(self):
        self.hub = FakeGitHub(); self.addCleanup(self.hub.web.server_close); self.addCleanup(self.hub.web.shutdown)
        folder = tempfile.TemporaryDirectory(); self.addCleanup(folder.cleanup); self.folder = Path(folder.name)
    def desk(self, token="good"): return admin.Desk(admin.GitHub(token, self.hub.url), admin.History(self.folder))
    def by(self, state): return {i["number"]: i for i in state["issues"]["list"]}

    def test_the_forms_still_have_the_questions_we_look_for(self):
        form = (admin.ROOT / ".github/ISSUE_TEMPLATE/problem.yml").read_text("utf-8")
        for q in admin.APP, admin.WINDOWS, admin.CRASH: self.assertIn(f"label: {q}\n", form)
        for file, label in ("problem", "bug"), ("idea", "enhancement"): self.assertIn(f"labels: [{label}]", (admin.ROOT / f".github/ISSUE_TEMPLATE/{file}.yml").read_text("utf-8"))

    def test_a_form_is_read_and_a_crash_report_cannot_pose_as_an_answer(self):
        f = admin.fields(FORM)
        self.assertEqual((f[admin.APP], f[admin.WINDOWS], f["Graphics card, monitors and scaling"]), ("1.0.0", "24H2, 26100.1234", ""))
        self.assertIn("fault at dock", f[admin.CRASH])
        self.assertEqual(admin.fields(None), {})

    def test_what_the_page_gets(self):
        s = self.desk().state(); i = self.by(s)
        self.assertEqual(s["errors"], {})
        self.assertEqual(sorted(i), [1, 2, 3, 4, 5, 6, 8], "without the pull request")
        self.assertEqual([i[n]["kind"] for n in (1, 2, 6)], ["problem", "idea", "other"])
        self.assertEqual([i[n]["stage"] for n in (2, 3, 4, 5)], ["new", "planned", "done", "declined"])
        self.assertTrue(i[1]["crash"] and i[1]["app"] == "1.0.0" and i[8]["priority"] == "high")
        # A bot's word is no answer and no question. Our own issues and closed ones don't wait.
        self.assertEqual({n for n in i if i[n]["waiting"]}, {2, 3, 8})
        self.assertEqual([(v["version"], v["count"]) for v in s["versions"]], [("v1.1.0", 423), ("v1.0.0", 1204)], "only setup programs, no drafts")
        self.assertEqual([f["who"] for f in s["stars"]], [f"fan{n}" for n in range(104, 94, -1)])
        self.assertEqual({b["name"]: b["result"] for b in s["builds"]}, {"Check": "success", "Release": "success"})
        self.assertEqual((s["security"]["on"], len(s["security"]["reports"])), (False, 1))

    def test_without_a_token_the_public_part_works_and_nothing_can_change(self):
        d = self.desk(None); s = d.state()
        self.assertEqual(set(s["errors"]), {"views", "referrers", "paths", "stars"})
        self.assertEqual(set(s["errors"].values()), {f"This needs a token: {admin.COMMAND} --token"})
        self.assertIn("any more", self.desk("expired").state()["errors"]["views"])
        self.assertNotIn("reports", s["security"])
        with self.assertRaises(admin.Problem): d.act(1, {"do": "reply", "value": "Hi"})
        self.assertEqual({m for m, *_ in self.hub.seen}, {"GET"})

    def test_one_part_that_fails_leaves_the_rest_and_the_history(self):
        self.desk().state(); before = admin.History(self.folder).data
        self.hub.fail["/releases"] = 500, {"message": "broken"}
        s = self.desk().state()
        self.assertEqual((set(s["errors"]), s["versions"]), ({"releases"}, None))
        after = admin.History(self.folder).data
        self.assertEqual((after["days"], after["visit"]["downloads"]), (before["days"], before["visit"]["downloads"]))

    def test_changes(self):
        d = self.desk()
        self.assertFalse(d.act(2, {"do": "reply", "value": "Good idea."})["issue"]["waiting"])
        self.assertEqual(self.hub.comments[2][-1]["body"], "Good idea.")
        self.assertEqual(d.act(8, {"do": "priority", "value": "low"})["issue"]["priority"], "low")
        self.assertEqual([l["name"] for l in self.hub.issues[8]["labels"]], ["bug", "priority: low"])
        self.assertIsNone(d.act(8, {"do": "priority", "value": None})["issue"]["priority"])
        self.assertIn("help wanted", d.act(8, {"do": "label", "value": "help wanted", "on": True})["issue"]["labels"])
        for stage, state in ("building", "open"), ("done", "closed"), ("declined", "closed"), ("planned", "open"), ("new", "open"):
            self.assertEqual((d.act(3, {"do": "stage", "value": stage})["issue"]["stage"], self.hub.issues[3]["state"]), (stage, state))
        self.assertEqual(d.act(1, {"do": "state", "value": "not_planned"})["issue"]["open"], False)

    def test_what_is_wrong_changes_nothing(self):
        d = self.desk()
        for what in {}, {"do": "reply", "value": "  "}, {"do": "reply"}, {"do": "priority", "value": "huge"}, {"do": "state", "value": "deleted"}, {"do": "stage", "value": None}, {"do": "label", "value": ["x"]}:
            with self.assertRaises(admin.Problem, msg=what): d.act(1, what)
        self.assertEqual(self.hub.seen, [])

    def test_downloads_over_time(self):
        h = admin.History(self.folder)
        noted = lambda **v: {"downloads": {k.replace("_", "."): n for k, n in v.items()}, "stars": 0, "forks": 0}
        # The fourth has a release less, which must not count below zero.
        h.data["days"] = {"2026-01-01": noted(v1=38), "2026-01-02": noted(v1=40), "2026-01-06": noted(v1=41, v2=10), "2026-01-07": noted(v2=12)}
        self.assertEqual([(g["new"], g["days"], g["total"]) for g in h.growth()], [(None, 0, 38), (2, 1, 40), (11, 4, 51), (2, 1, 12)])

    def test_visitors_are_kept_after_github_forgets_them(self):
        h = admin.History(self.folder); repo = {"stargazers_count": 1, "forks_count": 0, "created_at": back(3)}
        today, old = back(0)[:10], back(60)[:10]
        h.data["views"] = {old: [9, 4], today: [5, 2]}
        h.note(today, None, repo, {"views": [{"timestamp": today + "T00:00:00Z", "count": 7, "uniques": 1}]})
        self.assertEqual((h.data["views"][old], h.data["views"][today], h.data["days"]), ([9, 4], [7, 2], {}))
        self.assertEqual(len(h.data["views"]), 5, "days without a visit since the repository began, and the old one")

    def test_the_daily_count_and_an_open_page_keep_each_others_numbers(self):
        page = self.desk(); page.state()
        other = admin.History(self.folder); other.data["days"]["2026-01-01"] = {"downloads": {"v1": 1}, "stars": 0, "forks": 0}; other.save()
        page.state(True)
        self.assertIn("2026-01-01", admin.History(self.folder).data["days"])

    def test_a_visit_is_compared_with_the_one_before(self):
        self.assertEqual(self.desk().state()["since"], {})
        d = self.desk(); self.assertEqual(d.state()["since"]["downloads"], 1627)
        self.assertEqual(d.state(True)["since"], d.since, "refreshing isn't another visit")

    def test_a_broken_history_is_not_replaced(self):
        (self.folder / "history.json").write_text("{")
        with self.assertRaises(admin.Problem): self.desk()
        self.assertEqual((self.folder / "history.json").read_text(), "{")

    def test_the_token_goes_nowhere_else(self):
        other = FakeGitHub(); self.addCleanup(other.web.server_close); self.addCleanup(other.web.shutdown)
        self.hub.fail["/labels"] = 302, other.url + "/elsewhere"
        with self.assertRaises(admin.Problem): admin.GitHub("good", self.hub.url).call("/labels")
        self.assertEqual(other.seen, [])

    def test_only_our_own_page_gets_an_answer(self):
        web = admin.server(self.desk(), "key"); self.addCleanup(web.server_close); self.addCleanup(web.shutdown)
        threading.Thread(target=web.serve_forever, args=(.02,), daemon=True).start()
        def get(path, data=None, **headers):
            r = urllib.request.Request(f"http://127.0.0.1:{web.server_port}{path}", data, {k.replace("_", "-"): v for k, v in headers.items()})
            try:
                with urllib.request.urlopen(r) as a: return a.status, a.read().decode()
            except urllib.error.HTTPError as e:
                with e: return e.code, e.read().decode()
        self.assertEqual(get("/api/state")[0], 403)
        self.assertEqual(get("/api/state", X_Key="other")[0], 403)
        self.assertEqual(get("/api/state", X_Key="key", Host="evil.example")[0], 403)
        self.assertEqual(get("/api/issue/1", b'{"do":"reply","value":"x"}')[0], 403)
        self.assertEqual(self.hub.seen, [], "refused before GitHub was asked")
        status, text = get("/api/state", X_Key="key")
        self.assertEqual(status, 200); self.assertNotIn('"good"', text)
        self.assertEqual(get("/api/issue/99", X_Key="key")[0], 404)
        self.assertEqual(get("/api/issue/1", b"[]", X_Key="key")[0], 400)
        self.assertEqual([get(p)[0] for p in ("/", "/page.js", "/page.css", "/admin.py", "/../admin.py")], [200, 200, 200, 404, 404])

    @unittest.skipUnless(sys.platform == "win32", "Windows only")
    def test_the_vault(self):
        name = f"{admin.TITLE} test"; self.addCleanup(admin.delete_token, name)
        self.assertIsNone(admin.read_token(name))
        admin.write_token("made-up", name); self.assertEqual(admin.read_token(name), "made-up")
        self.assertTrue(admin.delete_token(name)); self.assertFalse(admin.delete_token(name))


def demo(port):
    hub = FakeGitHub()
    with tempfile.TemporaryDirectory() as folder:
        h, total = admin.History(folder), 700
        for n in range(45, 0, -1):
            if n in (20, 21, 22): continue
            total += 5 + n * 37 % 29
            h.data["days"][(dt.date.today() - dt.timedelta(n)).isoformat()] = {"downloads": {"v1.0.0": min(total, 1204), "v1.1.0": max(0, total - 1204)}, "stars": 90, "forks": 0}
        h.data["visit"] = {"time": back(3), "downloads": 1600, "stars": 104}
        web = admin.server(admin.Desk(admin.GitHub("good", hub.url), h), "demo", port)
        h.save()
        print(f"Made-up data: http://127.0.0.1:{web.server_port}/#key=demo", flush=True)
        web.serve_forever()

if __name__ == "__main__":
    if "--demo" in sys.argv: demo(int(sys.argv[-1]) if sys.argv[-1].isdigit() else 0)
    else: unittest.main()
