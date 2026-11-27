#!/usr/bin/env python3
"""Kleiner lokaler Server für den Stretch-Blindtest. Nur Python-Standardbibliothek.

    python3 blindtest/server.py [--port 8777]

Bindet ausschließlich an 127.0.0.1. Ausgeliefert werden nur:
  /                 die Seite (web/index.html, web/app.js, web/style.css)
  /audio/<hex>.wav  Dateien aus blindtest/audio/ mit Zufallsnamen
  /api/tasks        Aufgaben OHNE Zuordnung zu den Verfahren
  /api/submit       (POST) Bewertung speichern → Antwort enthält erst jetzt die Auflösung
  /api/result?file= Auflösung zu einer bereits gespeicherten Bewertung
blindtest/private/ (key.json, Bewertungen, Rendering) wird nie als Datei ausgeliefert.
"""

import argparse
import datetime as dt
import json
import re
import statistics
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlparse

HERE = Path(__file__).resolve().parent
AUDIO = HERE / "audio"
PRIVATE = HERE / "private"
WEB = HERE / "web"
KEY = PRIVATE / "key.json"

WEB_FILES = {
    "/": ("index.html", "text/html; charset=utf-8"),
    "/index.html": ("index.html", "text/html; charset=utf-8"),
    "/app.js": ("app.js", "text/javascript; charset=utf-8"),
    "/style.css": ("style.css", "text/css; charset=utf-8"),
}
AUDIO_RE = re.compile(r"^/audio/([0-9a-f]{16}\.wav)$")
RATINGS_RE = re.compile(r"^ratings-\d{8}-\d{6}(-\d+)?\.json$")
MAX_BODY = 1_000_000


def load_key() -> dict:
    return json.loads(KEY.read_text())


def public_tasks(key: dict) -> dict:
    return {
        "fingerprint": key.get("fingerprint", ""),
        "tasks": [
            {
                "id": t["id"],
                "loop_label": t["loop_label"],
                "variant_label": t["variant_label"],
                "reference": t["reference"],
                "candidates": [{"letter": c["letter"], "file": c["file"]} for c in t["candidates"]],
            }
            for t in key["tasks"]
        ],
    }


def resolve(key: dict, ratings: dict) -> dict:
    """Ordnet die Bewertungen den Verfahren zu und bildet Mittelwerte."""
    per_task = []
    by_engine: dict[str, list[float]] = {}
    by_engine_loop: dict[tuple[str, str], list[float]] = {}
    by_engine_variant: dict[tuple[str, str], list[float]] = {}
    for t in key["tasks"]:
        r = ratings.get(t["id"], {})
        rows = []
        for c in t["candidates"]:
            score = r.get(c["letter"])
            rows.append({"letter": c["letter"], "engine": c["engine"], "engine_label": c["engine_label"], "score": score})
            if isinstance(score, (int, float)):
                by_engine.setdefault(c["engine"], []).append(score)
                by_engine_loop.setdefault((c["engine"], t["loop"]), []).append(score)
                by_engine_variant.setdefault((c["engine"], t["variant"]), []).append(score)
        per_task.append(
            {
                "id": t["id"],
                "loop": t["loop"],
                "loop_label": t["loop_label"],
                "variant": t["variant"],
                "variant_label": t["variant_label"],
                "candidates": rows,
            }
        )
    loops = sorted({t["loop"] for t in key["tasks"]})
    loop_labels = {t["loop"]: t["loop_label"] for t in key["tasks"]}
    variants = []
    for t in key["tasks"]:
        if t["variant"] not in [v[0] for v in variants]:
            variants.append((t["variant"], t["variant_label"]))
    variants.sort()

    def mean(xs):
        return round(statistics.fmean(xs), 1) if xs else None

    summary = []
    for eid, label in key["engines"].items():
        summary.append(
            {
                "engine": eid,
                "engine_label": label,
                "mean": mean(by_engine.get(eid, [])),
                "n": len(by_engine.get(eid, [])),
                "by_loop": {lid: mean(by_engine_loop.get((eid, lid), [])) for lid in loops},
                "by_variant": {vid: mean(by_engine_variant.get((eid, vid), [])) for vid, _ in variants},
            }
        )
    summary.sort(key=lambda s: -(s["mean"] if s["mean"] is not None else -1))
    return {
        "per_task": per_task,
        "summary": summary,
        "loops": [{"id": l, "label": loop_labels[l]} for l in loops],
        "variants": [{"id": v, "label": lbl} for v, lbl in variants],
    }


def clean_ratings(key: dict, body: dict) -> tuple[dict, dict, str]:
    raw = body.get("ratings") or {}
    comments = body.get("comments") or {}
    tasks = {t["id"]: {c["letter"] for c in t["candidates"]} for t in key["tasks"]}
    ratings: dict[str, dict[str, float]] = {}
    for tid, letters in tasks.items():
        got = raw.get(tid) or {}
        ratings[tid] = {}
        for letter in letters:
            v = got.get(letter)
            if isinstance(v, (int, float)) and 0 <= v <= 100:
                ratings[tid][letter] = float(v)
    clean_comments = {tid: str(comments.get(tid, ""))[:4000] for tid in tasks if comments.get(tid)}
    general = str(body.get("general_comment", ""))[:8000]
    return ratings, clean_comments, general


class Handler(BaseHTTPRequestHandler):
    server_version = "StretchBlindtest/1.0"

    def log_message(self, fmt, *args):  # kürzer als Standard
        print(f"[{dt.datetime.now():%H:%M:%S}] {self.address_string()} {fmt % args}")

    def send_bytes(self, status: int, data: bytes, ctype: str, cache: bool = False) -> None:
        self.send_response(status)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "max-age=3600" if cache else "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(data)

    def send_json(self, obj, status: int = 200) -> None:
        self.send_bytes(status, json.dumps(obj, ensure_ascii=False).encode(), "application/json; charset=utf-8")

    def not_found(self) -> None:
        self.send_bytes(404, b"Nicht gefunden\n", "text/plain; charset=utf-8")

    def do_HEAD(self):
        self.do_GET()

    def do_GET(self):
        url = urlparse(self.path)
        path = url.path
        if path in WEB_FILES:
            name, ctype = WEB_FILES[path]
            return self.send_bytes(200, (WEB / name).read_bytes(), ctype)
        m = AUDIO_RE.match(path)
        if m:
            f = AUDIO / m.group(1)
            if f.is_file():
                return self.send_bytes(200, f.read_bytes(), "audio/wav", cache=True)
            return self.not_found()
        if path == "/api/tasks":
            if not KEY.exists():
                return self.send_json({"error": "Kein Material. Bitte zuerst blindtest/generate.py ausführen."}, 503)
            return self.send_json(public_tasks(load_key()))
        if path == "/api/result":
            name = (parse_qs(url.query).get("file") or [""])[0]
            f = PRIVATE / name
            if not RATINGS_RE.match(name) or not f.is_file():
                return self.not_found()
            saved = json.loads(f.read_text())
            return self.send_json({"saved": name, "resolution": saved["resolution"]})
        return self.not_found()

    def do_POST(self):
        if urlparse(self.path).path != "/api/submit":
            return self.not_found()
        length = int(self.headers.get("Content-Length") or 0)
        if length <= 0 or length > MAX_BODY:
            return self.send_json({"error": "Ungültige Anfrage"}, HTTPStatus.BAD_REQUEST)
        try:
            body = json.loads(self.rfile.read(length))
            if not isinstance(body, dict):
                raise ValueError
        except ValueError:
            return self.send_json({"error": "Kein gültiges JSON"}, HTTPStatus.BAD_REQUEST)
        key = load_key()
        if body.get("fingerprint") and body["fingerprint"] != key.get("fingerprint"):
            return self.send_json({"error": "Das Material wurde inzwischen neu erzeugt. Bitte Seite neu laden."}, 409)
        ratings, comments, general = clean_ratings(key, body)
        resolution = resolve(key, ratings)
        now = dt.datetime.now()
        PRIVATE.mkdir(parents=True, exist_ok=True)
        name = f"ratings-{now:%Y%m%d-%H%M%S}.json"
        i = 1
        while (PRIVATE / name).exists():
            i += 1
            name = f"ratings-{now:%Y%m%d-%H%M%S}-{i}.json"
        record = {
            "saved_at": now.isoformat(timespec="seconds"),
            "key_fingerprint": key.get("fingerprint"),
            "seed": key.get("seed"),
            "ratings": ratings,
            "comments": comments,
            "general_comment": general,
            "resolution": resolution,
        }
        (PRIVATE / name).write_text(json.dumps(record, indent=2, ensure_ascii=False))
        self.send_json({"saved": name, "resolution": resolution})


def main() -> None:
    ap = argparse.ArgumentParser(description="Stretch-Blindtest-Server (nur 127.0.0.1)")
    ap.add_argument("--port", type=int, default=8777)
    args = ap.parse_args()
    httpd = ThreadingHTTPServer(("127.0.0.1", args.port), Handler)
    print(f"Blindtest läuft auf http://127.0.0.1:{args.port}  (Beenden mit Strg+C)")
    try:
        httpd.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        httpd.server_close()


if __name__ == "__main__":
    main()
