"""Local HTTP server for the Three.js 3D model and animation viewer.

Serves tools/model_viewer/index.html at `/` and workspace `assets/` at `/assets/`.
Usage:
    python tools/model_viewer/serve.py [port]
"""

import http.server
import mimetypes
from pathlib import Path
import sys
import urllib.parse

REPO_ROOT = Path(__file__).resolve().parents[2]
VIEWER_DIR = Path(__file__).resolve().parent
ASSETS_DIR = REPO_ROOT / "assets"

mimetypes.add_type("model/gltf-binary", ".glb")
mimetypes.add_type("model/gltf+json", ".gltf")


class ViewerHandler(http.server.SimpleHTTPRequestHandler):
    def translate_path(self, path: str) -> str:
        clean = urllib.parse.unquote(urllib.parse.urlsplit(path).path)
        if clean in ("/", "/index.html"):
            return str(VIEWER_DIR / "index.html")
        if clean.startswith("/assets/"):
            rel = clean[len("/assets/") :].lstrip("/")
            candidate = (ASSETS_DIR / rel).resolve()
            if ASSETS_DIR.resolve() in candidate.parents or candidate == ASSETS_DIR.resolve():
                return str(candidate)
        return str(VIEWER_DIR / "nonexistent")

    def end_headers(self) -> None:
        self.send_header("Cache-Control", "no-store")
        super().end_headers()


def main() -> None:
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8765
    server = http.server.ThreadingHTTPServer(("127.0.0.1", port), ViewerHandler)
    print(f"Serving tbc-rust Three.js model viewer at http://127.0.0.1:{port}/", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
