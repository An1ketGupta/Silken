"""The maintainer's page: what people report and suggest, and how often the app is downloaded.

It asks GitHub, and nothing else: the app itself sends nothing, so this can't show who uses it. The page is served to
this PC only. The GitHub token stays in Windows Credential Manager and never reaches the page. Python only, no packages.
"""
import argparse, ctypes, datetime as dt, getpass, hmac, json, os, re, secrets, subprocess, sys, threading, time
import urllib.error, urllib.parse, urllib.request, webbrowser
from concurrent.futures import ThreadPoolExecutor
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
INFO = dict(re.findall(r'(?m)^(\w+) = "(.*)"\s*$', (ROOT / "product.toml").read_text("utf-8")))
NAME, SOURCE = INFO["name"], INFO["source"]
REPO = urllib.parse.urlparse(SOURCE).path.strip("/")
TITLE = f"{NAME} admin"
COMMAND = r"tools\admin.ps1"

# People whose word counts as our answer.
TEAM = {"OWNER", "MEMBER", "COLLABORATOR"}
PRIORITIES = {"high": "b60205", "medium": "d99a00", "low": "7f8c9a"}
STAGES = {"planned": "1d76db", "building": "6a4ce2"}
# Headings that .github/ISSUE_TEMPLATE/problem.yml gives an issue.
APP, WINDOWS, CRASH = "Version of the app", "Version of Windows", "Crash report"


class Problem(Exception):
    """Something to tell the user, in words."""
    def __init__(self, text, status=502):
        super().__init__(text)
        self.status = status


# ---- Windows Credential Manager

class Credential(ctypes.Structure):
    _fields_ = [("flags", ctypes.c_uint32), ("type", ctypes.c_uint32), ("target", ctypes.c_wchar_p), ("comment", ctypes.c_wchar_p),
                ("written", ctypes.c_uint64), ("size", ctypes.c_uint32), ("blob", ctypes.c_void_p), ("persist", ctypes.c_uint32),
                ("attributes", ctypes.c_uint32), ("attribute", ctypes.c_void_p), ("alias", ctypes.c_wchar_p), ("user", ctypes.c_wchar_p)]

GENERIC, THIS_PC, NOT_FOUND = 1, 2, 1168

def vault():
    lib = ctypes.WinDLL("advapi32", use_last_error=True)
    lib.CredReadW.argtypes = [ctypes.c_wchar_p, ctypes.c_uint32, ctypes.c_uint32, ctypes.POINTER(ctypes.POINTER(Credential))]
    lib.CredWriteW.argtypes = [ctypes.POINTER(Credential), ctypes.c_uint32]
    lib.CredDeleteW.argtypes = [ctypes.c_wchar_p, ctypes.c_uint32, ctypes.c_uint32]
    lib.CredFree.argtypes, lib.CredFree.restype = [ctypes.c_void_p], None
    return lib

def read_token(target=TITLE):
    lib, found = vault(), ctypes.POINTER(Credential)()
    if not lib.CredReadW(target, GENERIC, 0, ctypes.byref(found)):
        if ctypes.get_last_error() == NOT_FOUND: return None
        raise ctypes.WinError(ctypes.get_last_error())
    try: return ctypes.string_at(found.contents.blob, found.contents.size).decode("utf-16-le")
    finally: lib.CredFree(found)

def write_token(token, target=TITLE):
    data = token.encode("utf-16-le")
    blob = ctypes.create_string_buffer(data, len(data))
    entry = Credential(type=GENERIC, target=target, size=len(data), blob=ctypes.cast(blob, ctypes.c_void_p), persist=THIS_PC, user="github")
    if not vault().CredWriteW(ctypes.byref(entry), 0): raise ctypes.WinError(ctypes.get_last_error())

def delete_token(target=TITLE):
    if vault().CredDeleteW(target, GENERIC, 0): return True
    if ctypes.get_last_error() == NOT_FOUND: return False
    raise ctypes.WinError(ctypes.get_last_error())


# ---- GitHub

class SameHost(urllib.request.HTTPRedirectHandler):
    """urllib would hand the token to whatever address an answer points to."""
    def redirect_request(self, req, fp, code, msg, headers, url):
        if urllib.parse.urlparse(url)[:2] != urllib.parse.urlparse(req.full_url)[:2]: raise Problem("GitHub pointed to another address, so the request stopped.")
        return super().redirect_request(req, fp, code, msg, headers, url)

class GitHub:
    def __init__(self, token, api="https://api.github.com", repo=REPO):
        self.token, self.base = token, f"{api}/repos/{repo}"
        self.open = urllib.request.build_opener(SameHost).open
        self.expires = None

    def call(self, path, method="GET", data=None, accept="application/vnd.github+json"):
        headers = {"Accept": accept, "X-GitHub-Api-Version": "2022-11-28", "User-Agent": "repository-admin-page"}
        if self.token: headers["Authorization"] = f"Bearer {self.token}"
        body = None if data is None else json.dumps(data).encode()
        if body: headers["Content-Type"] = "application/json"
        try:
            with self.open(urllib.request.Request(self.base + path, body, headers, method=method), timeout=30) as r:
                self.expires = r.headers.get("github-authentication-token-expiration") or self.expires
                text = r.read()
                return json.loads(text) if text else None
        except urllib.error.HTTPError as e:
            raise Problem(self.why(e), e.code) from None
        except (OSError, ValueError) as e:
            sure = "" if method == "GET" else " It may still have worked: look at the issue on GitHub before you try again."
            raise Problem(f"GitHub didn't answer ({getattr(e, 'reason', None) or type(e).__name__}).{sure}") from None

    def why(self, e):
        if e.code == 401 and self.token: return f"GitHub doesn't accept the token any more. Make a new one with {COMMAND} --token"
        if e.code in (403, 429) and (e.headers.get("x-ratelimit-remaining") == "0" or e.headers.get("retry-after")):
            return "Too many requests to GitHub for now. Try again within the hour" + ("." if self.token else f", or add a token with {COMMAND} --token")
        if e.code in (401, 403, 404) and not self.token: return f"This needs a token: {COMMAND} --token"
        if e.code == 403: return f"The token may not do this. Make one with the permissions that {COMMAND} --token lists."
        try: said = json.loads(e.read()).get("message", "")
        except (OSError, ValueError, AttributeError): said = ""
        return f"GitHub answered {e.code}{': ' + said if said else ''}"

    def pages(self, path, most=10, **more):
        """Every item, and whether there were more than we asked for."""
        out, join = [], "&" if "?" in path else "?"
        for n in range(1, most + 1):
            got = self.call(f"{path}{join}per_page=100&page={n}", **more)
            out += got
            if len(got) < 100: return out, False
        return out, True


# ---- What GitHub's answers mean

def who(x): return (x.get("user") or {}).get("login") or "someone who left"
def is_bot(x): return (x.get("user") or {}).get("type") == "Bot"
def when(text): return dt.datetime.fromisoformat(text.replace("Z", "+00:00"))

def fields(body):
    """The answers in a form, by their question. A crash report may hold anything, so headings inside ``` don't count."""
    out, at, fenced = {}, None, False
    for line in (body or "").replace("\r", "").split("\n"):
        if line.startswith("```"): fenced = not fenced
        if line.startswith("### ") and not fenced: at = line[4:].strip(); out[at] = []
        elif at: out[at].append(line)
    out = {k: "\n".join(v).strip() for k, v in out.items()}
    return {k: "" if v == "_No response_" else v for k, v in out.items()}

def tagged(labels, group, options): return next((o for o in options if f"{group}: {o}" in labels), None)

def waits(issue, last):
    """Whether the last word is someone else's. `last` is the last comment that no bot wrote."""
    return issue["state"] == "open" and (last or issue).get("author_association") not in TEAM

def summary(issue, last):
    labels = [l["name"] for l in issue["labels"]]
    told = fields(issue.get("body"))
    stage = tagged(labels, "idea", STAGES) or "new"
    if issue["state"] == "closed": stage = "done" if issue.get("state_reason") in (None, "completed") else "declined"
    return {
        "number": issue["number"], "title": issue["title"], "body": issue.get("body") or "", "url": issue["html_url"], "author": who(issue),
        "kind": "idea" if "enhancement" in labels else "problem" if "bug" in labels else "other",
        "open": issue["state"] == "open", "created": issue["created_at"], "updated": issue["updated_at"], "comments": issue["comments"],
        "votes": (issue.get("reactions") or {}).get("+1", 0), "labels": labels, "priority": tagged(labels, "priority", PRIORITIES), "stage": stage,
        "waiting": waits(issue, last), "app": told.get(APP, "")[:40], "windows": told.get(WINDOWS, "")[:60], "crash": bool(told.get(CRASH)),
    }

def downloads(releases):
    """Only the setup program counts: the checksums and symbols beside it aren't installs."""
    return [{"version": r["tag_name"], "published": r["published_at"], "pre": r["prerelease"], "url": r["html_url"],
             "count": sum(a["download_count"] for a in r["assets"] if a["name"].endswith("-setup.exe"))} for r in releases if not r["draft"]]


# ---- What GitHub forgets

class History:
    """GitHub has only a total of the downloads, and forgets visitors after 14 days, so we note both."""
    def __init__(self, folder):
        self.file, self.lock = Path(folder) / "history.json", threading.Lock()
        self.load()

    def load(self):
        try: self.data = json.loads(self.file.read_text("utf-8"))
        except FileNotFoundError: self.data = {}
        except ValueError: raise Problem(f"{self.file} can't be read. Move it away to start a new one, or repair it.") from None
        for part in "days", "views", "visit": self.data.setdefault(part, {})

    def save(self):
        self.file.parent.mkdir(parents=True, exist_ok=True)
        new = self.file.with_name(f"history.{os.getpid()}.tmp")
        new.write_text(json.dumps(self.data, indent=1, sort_keys=True), "utf-8")
        os.replace(new, self.file)

    def note(self, today, versions=None, repo=None, views=None):
        """`today` is ours, while GitHub counts views by UTC days."""
        if versions is not None and repo is not None:
            self.data["days"][today] = {"downloads": {v["version"]: v["count"] for v in versions}, "stars": repo["stargazers_count"], "forks": repo["forks_count"]}
        if views is not None and repo is not None:
            got = {v["timestamp"][:10]: (v["count"], v["uniques"]) for v in views["views"]}
            # GitHub leaves out days without a visit.
            now = dt.datetime.now(dt.timezone.utc).date()
            for back in range(14):
                day = (now - dt.timedelta(back)).isoformat()
                if day >= repo["created_at"][:10]: got.setdefault(day, (0, 0))
            for day, (count, people) in got.items():
                old = self.data["views"].get(day, (0, 0))
                self.data["views"][day] = [max(old[0], count), max(old[1], people)]

    def growth(self):
        """New downloads since the count before. That may be days ago, so each says how many."""
        out, before, last = [], None, None
        for day, noted in sorted(self.data["days"].items()):
            now, date = noted["downloads"], dt.date.fromisoformat(day)
            new = None if before is None else sum(max(0, n - before.get(v, 0)) for v, n in now.items())
            out.append({"day": day, "total": sum(now.values()), "new": new, "days": (date - last).days if last else 0})
            before, last = now, date
        return out


# ---- What the page asks for

class Desk:
    def __init__(self, github, history):
        self.github, self.history = github, history
        self.since, self.cached, self.lock = dict(history.data["visit"]), None, threading.Lock()

    def issues(self):
        found, more = self.github.pages("/issues?state=all&sort=created&direction=desc")
        found = [i for i in found if "pull_request" not in i]
        last = {}
        if any(i["comments"] for i in found if i["state"] == "open"):
            for c in self.github.pages("/issues/comments?sort=created&direction=desc", 3)[0]:
                if not is_bot(c): last.setdefault(int(c["issue_url"].rsplit("/", 1)[1]), c)
        for i in found:
            if i["state"] == "open" and i["comments"] and i["number"] not in last:
                page = -(-i["comments"] // 100)
                last[i["number"]] = next((c for c in reversed(self.github.call(f"/issues/{i['number']}/comments?per_page=100&page={page}")) if not is_bot(c)), None)
        return {"list": [summary(i, last.get(i["number"])) for i in found], "more": more}

    def stars(self, repo):
        """The newest ten. GitHub lists the oldest first, so they are on the last page."""
        stars = []
        pages = max(1, -(-repo["stargazers_count"] // 100))
        for page in range(pages, max(0, pages - 2), -1):
            stars = self.github.call(f"/stargazers?per_page=100&page={page}", accept="application/vnd.github.star+json") + stars
        return [{"who": who(s), "at": s["starred_at"]} for s in stars[:-11:-1]]

    def forks(self): return [{"who": (f.get("owner") or {}).get("login", "?"), "url": f["html_url"], "at": f["created_at"]} for f in self.github.call("/forks?sort=newest&per_page=10")]

    def builds(self):
        latest = {}
        for r in self.github.call("/actions/runs?per_page=50")["workflow_runs"]:
            if r["event"] != "pull_request": latest.setdefault(r["name"], {"name": r["name"], "result": r["conclusion"] or r["status"], "at": r["created_at"], "url": r["html_url"], "on": r["head_branch"]})
        return list(latest.values())

    def security(self):
        out = {"on": self.github.call("/private-vulnerability-reporting")["enabled"], "url": f"{SOURCE}/settings/security_analysis"}
        if self.github.token: out["reports"] = [{"title": a["summary"], "state": a["state"], "url": a["html_url"], "at": a["created_at"]} for s in ("triage", "draft") for a in self.github.call(f"/security-advisories?state={s}&per_page=50")]
        return out

    def ask(self):
        """Every part by itself, so that one that fails leaves the others."""
        g = self.github
        jobs = {
            "repo": lambda: g.call(""), "issues": self.issues, "releases": lambda: g.pages("/releases", 3)[0], "views": lambda: g.call("/traffic/views"),
            "referrers": lambda: g.call("/traffic/popular/referrers"), "paths": lambda: g.call("/traffic/popular/paths"), "labels": lambda: g.pages("/labels", 3)[0],
            "pulls": lambda: g.pages("/pulls?state=open", 2)[0], "builds": self.builds, "security": self.security, "forks": self.forks,
        }
        got, errors = {}, {}
        def run(name, job):
            try: got[name] = job()
            except Problem as e: errors[name] = str(e)
        with ThreadPoolExecutor(6) as pool: list(pool.map(run, jobs, jobs.values()))
        if "repo" in got: run("stars", lambda: self.stars(got["repo"]))
        return got, errors

    def note(self, got, visit):
        versions = downloads(got["releases"]) if "releases" in got else None
        with self.history.lock:
            # The daily count may have added to it while the page was open.
            self.history.load()
            self.history.note(dt.date.today().isoformat(), versions, got.get("repo"), got.get("views"))
            if visit:
                seen = self.history.data["visit"]
                if "issues" in got: seen["time"] = dt.datetime.now(dt.timezone.utc).isoformat()
                if versions is not None: seen["downloads"] = sum(v["count"] for v in versions)
                if "repo" in got: seen["stars"] = got["repo"]["stargazers_count"]
            self.history.save()
        return versions

    def state(self, fresh=False):
        with self.lock:
            if self.cached and not fresh and time.monotonic() - self.cached[0] < (60 if self.github.token else 600): return self.cached[1]
            got, errors = self.ask()
            versions, repo = self.note(got, True), got.get("repo")
            state = {
                "name": NAME, "source": SOURCE, "command": COMMAND, "token": bool(self.github.token), "expires": self.github.expires, "asked": dt.datetime.now(dt.timezone.utc).isoformat(),
                "errors": errors, "since": self.since, "issues": got.get("issues"), "versions": versions, "growth": self.history.growth(),
                "repo": repo and {"stars": repo["stargazers_count"], "forks": repo["forks_count"]},
                "views": [{"day": d, "views": v[0], "people": v[1]} for d, v in sorted(self.history.data["views"].items())], "fortnight": got.get("views") and {k: got["views"][k] for k in ("count", "uniques")},
                "referrers": got.get("referrers"), "paths": got.get("paths"), "stars": got.get("stars"), "forks": got.get("forks"), "builds": got.get("builds"), "security": got.get("security"),
                "labels": [l["name"] for l in got.get("labels", []) if not l["name"].startswith(("priority: ", "idea: "))],
                "pulls": None if "pulls" not in got else [{"number": p["number"], "title": p["title"], "author": who(p), "url": p["html_url"], "at": p["created_at"], "draft": p["draft"]} for p in got["pulls"]],
            }
            self.cached = time.monotonic(), state
            return state

    def issue(self, number):
        issue = self.github.call(f"/issues/{number}")
        if "pull_request" in issue: raise Problem("That is a pull request.", 404)
        comments = self.github.pages(f"/issues/{number}/comments")[0] if issue["comments"] else []
        last = next((c for c in reversed(comments) if not is_bot(c)), None)
        return {"issue": summary(issue, last), "comments": [{"author": who(c), "team": c["author_association"] in TEAM, "at": c["created_at"], "body": c["body"] or ""} for c in comments]}

    def label(self, number, name, on, color=None):
        g = self.github
        if on:
            if color:
                try: g.call("/labels", "POST", {"name": name, "color": color})
                except Problem as e:
                    if e.status != 422: raise # It is there already.
            g.call(f"/issues/{number}/labels", "POST", {"labels": [name]})
        else:
            try: g.call(f"/issues/{number}/labels/{urllib.parse.quote(name, safe='')}", "DELETE")
            except Problem as e:
                if e.status != 404: raise # It is gone already.

    def choose(self, number, group, options, value):
        """One label of a group, or none."""
        has = [l["name"] for l in self.github.call(f"/issues/{number}")["labels"]]
        if value and f"{group}: {value}" not in has: self.label(number, f"{group}: {value}", True, options[value])
        for o in options:
            if o != value and f"{group}: {o}" in has: self.label(number, f"{group}: {o}", False)

    def shut(self, number, how):
        self.github.call(f"/issues/{number}", "PATCH", {"state": "open"} if how == "open" else {"state": "closed", "state_reason": how})

    def act(self, number, what):
        if not self.github.token: raise Problem(f"To change anything, add a token: {COMMAND} --token", 403)
        do, value = what.get("do"), what.get("value")
        self.cached = None
        if do == "reply":
            if not isinstance(value, str) or not value.strip(): raise Problem("The reply is empty.", 400)
            self.github.call(f"/issues/{number}/comments", "POST", {"body": value})
        elif do == "label" and isinstance(value, str) and value: self.label(number, value, bool(what.get("on")))
        elif do == "priority" and value in (None, *PRIORITIES): self.choose(number, "priority", PRIORITIES, value)
        elif do == "state" and value in ("open", "completed", "not_planned"): self.shut(number, value)
        elif do == "stage" and value in ("new", *STAGES):
            if self.github.call(f"/issues/{number}")["state"] == "closed": self.shut(number, "open")
            self.choose(number, "idea", STAGES, value if value in STAGES else None)
        elif do == "stage" and value in ("done", "declined"): self.shut(number, "completed" if value == "done" else "not_planned")
        else: raise Problem("The page asked for something unknown.", 400)
        return self.issue(number)


# ---- The page

FILES = {"/": ("page.html", "text/html"), "/page.js": ("page.js", "text/javascript"), "/page.css": ("page.css", "text/css")}
POLICY = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"

def server(desk, key, port=0):
    class Handler(BaseHTTPRequestHandler):
        server_version, sys_version = "admin", ""
        def log_message(self, *_): pass

        def answer(self, status, data, kind="application/json"):
            body = data if isinstance(data, bytes) else json.dumps(data).encode()
            self.send_response(status)
            for k, v in {"Content-Type": f"{kind}; charset=utf-8", "Content-Length": len(body), "Cache-Control": "no-store", "Content-Security-Policy": POLICY,
                         "X-Content-Type-Options": "nosniff", "Referrer-Policy": "no-referrer", "Cross-Origin-Resource-Policy": "same-origin"}.items(): self.send_header(k, str(v))
            self.end_headers()
            self.wfile.write(body)

        def handle_api(self, work):
            # The name keeps other websites out, and the key other people on this PC.
            if self.headers.get("Host") != f"127.0.0.1:{self.server.server_port}": return self.answer(403, {"error": "Wrong address."})
            if not hmac.compare_digest(self.headers.get("X-Key", "").encode(), key.encode()): return self.answer(403, {"error": f"This page is from an earlier start. Close it and run {COMMAND} again."})
            try: self.answer(200, work())
            except Problem as e: self.answer(e.status if 400 <= e.status < 600 else 502, {"error": str(e)})
            except ConnectionError: pass
            except Exception as e:
                print(f"{type(e).__name__}: {e}", file=sys.stderr)
                self.answer(500, {"error": f"Something went wrong in the admin page itself ({type(e).__name__})."})

        def do_GET(self):
            path, _, query = self.path.partition("?")
            if path in FILES:
                name, kind = FILES[path]
                return self.answer(200, (HERE / name).read_bytes(), kind)
            if path == "/api/state": return self.handle_api(lambda: desk.state(query == "fresh"))
            if m := re.fullmatch(r"/api/issue/(\d{1,9})", path): return self.handle_api(lambda: desk.issue(int(m[1])))
            self.answer(404, {"error": "Not found."})

        def do_POST(self):
            m, size = re.fullmatch(r"/api/issue/(\d{1,9})", self.path), self.headers.get("Content-Length", "")
            if not m or not size.isdigit() or int(size) > 500_000:
                self.close_connection = True
                return self.answer(400, {"error": "Not understood."})
            text = self.rfile.read(int(size))
            def work():
                try: what = json.loads(text)
                except ValueError: what = None
                if not isinstance(what, dict): raise Problem("Not understood.", 400)
                return desk.act(int(m[1]), what)
            self.handle_api(work)

    class Server(ThreadingHTTPServer):
        daemon_threads, allow_reuse_address = True, False
    return Server(("127.0.0.1", port), Handler)


# ---- Commands

def ask_token():
    link = "https://github.com/settings/personal-access-tokens/new?" + urllib.parse.urlencode({"name": TITLE, "description": f"The admin page of {NAME}, on my PC", "expires_in": 366, "administration": "read", "issues": "write", "repository_advisories": "read"})
    print(f"""1. Open this page. The name and permissions are filled in:

   {link}

2. Under "Repository access", choose "Only select repositories", then {REPO}.
3. Check the permissions: Administration (read), Issues (read and write), Repository security advisories (read).
4. Generate the token, copy it and paste it here. It isn't shown while you paste.
""")
    token = getpass.getpass("Token: ").strip()
    if not token: raise Problem("Nothing was saved.")
    try: GitHub(token).call("/traffic/views")
    except Problem as e: raise Problem(f"Nothing was saved. {e}") from None
    write_token(token)
    print(f"It works, and is saved in Windows Credential Manager as \"{TITLE}\".")

def powershell(script, **values):
    r = subprocess.run(["powershell", "-NoProfile", "-NonInteractive", "-Command", "$ErrorActionPreference = 'Stop'; " + script], env={**os.environ, **values}, capture_output=True, text=True)
    if r.returncode: raise Problem(f"Windows didn't accept the daily task: {r.stderr.strip()[:300]}")
    return r.stdout.strip()

def daily():
    quiet = Path(sys.executable).with_name("pythonw.exe")
    powershell("$a = New-ScheduledTaskAction -Execute $env:ADMIN_EXE -Argument ('\"' + $env:ADMIN_FILE + '\" --count'); $t = New-ScheduledTaskTrigger -Daily -At 21:00; "
               "$s = New-ScheduledTaskSettingsSet -StartWhenAvailable -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -RunOnlyIfNetworkAvailable -ExecutionTimeLimit (New-TimeSpan -Minutes 10); "
               "[void](Register-ScheduledTask -TaskName $env:ADMIN_TASK -Action $a -Trigger $t -Settings $s -Force)",
               ADMIN_EXE=str(quiet if quiet.exists() else sys.executable), ADMIN_FILE=str(HERE / "admin.py"), ADMIN_TASK=TITLE)
    print("Windows now counts the downloads every day at 21:00, or as soon as the PC is on after that.")

def remove(folder):
    print("The token is deleted." if delete_token() else "There was no token.")
    gone = powershell("$t = Get-ScheduledTask -TaskName $env:ADMIN_TASK -ErrorAction SilentlyContinue; if ($t) { $t | Unregister-ScheduledTask -Confirm:$false; 'yes' }", ADMIN_TASK=TITLE)
    print("The daily count is off." if gone else "There was no daily count.")
    print(f"The noted numbers are still in {folder}. Delete that folder if you don't need them. The token itself also ends if you delete it on GitHub.")

def main():
    p = argparse.ArgumentParser(prog=COMMAND, description=f"Problems, ideas, downloads and visitors of {NAME}. Without anything it opens the page.")
    p.add_argument("--token", action="store_true", help="save a GitHub token, for visitors, replies and labels")
    p.add_argument("--daily", action="store_true", help="count the downloads every day, also when the page isn't open")
    p.add_argument("--count", action="store_true", help="count once, without the page")
    p.add_argument("--remove", action="store_true", help="delete the token and the daily count")
    p.add_argument("--data", type=Path, default=Path(os.environ["LOCALAPPDATA"]) / TITLE, help="where the noted numbers are")
    p.add_argument("--no-browser", action="store_true", help="only say where the page is")
    p.add_argument("--no-token", action="store_true", help="look at it as everyone else does")
    a = p.parse_args()
    if a.token: return ask_token()
    if a.daily: return daily()
    if a.remove: return remove(a.data)
    desk = Desk(GitHub(None if a.no_token else read_token()), History(a.data))
    if a.count:
        got, errors = desk.ask()
        desk.note(got, False)
        if "releases" in errors or "repo" in errors: raise Problem(errors.get("releases") or errors["repo"])
        return print("Counted.")
    key = secrets.token_urlsafe(24)
    web = server(desk, key)
    address = f"http://127.0.0.1:{web.server_port}/#key={key}"
    print(f"{TITLE}: {address}\nKeep this window open while you use the page. Ctrl+C ends it.", flush=True)
    if not a.no_browser: webbrowser.open(address)
    try: web.serve_forever()
    except KeyboardInterrupt: pass

if __name__ == "__main__":
    try: main()
    except Problem as e: sys.exit(str(e))
    except KeyboardInterrupt: sys.exit(1)
