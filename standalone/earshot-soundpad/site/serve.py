"""Локальный помощник для сайта Soundpad.

Открывает сайт и (если страница открыта через него) принимает готовый WAV от страницы:

  GET  /folder       — куда пишутся файлы
  GET  /downloads    — какие версии мода лежат рядом (для кнопок «Скачать мод»);
                     --bundle «B:/Starling/standalone/earshot-soundpad» кладёт архивы
                     в папку экземпляра игры, и они появляются в этом списке
  GET  /download/<f> — сам архив .hmod/.smod
  POST /save         — {"files":[{"name":"Song.wav","data":"<base64>"}]}

Файлы ложатся в папку Soundpad рядом с `saves` экземпляра игры — в `Library`, чтобы
браузер мода видел их в списке (и `1.wav`…`3.wav` в корне, если имя такое). Проверяется
имя (только .wav, без путей), размер (до 200 МБ) и то, что это настоящий RIFF/WAV.
"""
import argparse
import base64
import json
import re
import sys
import webbrowser
from http.server import HTTPServer, SimpleHTTPRequestHandler
from pathlib import Path
from urllib.parse import urlparse

HERE = Path(__file__).resolve().parent
MAX_BODY = 200 * 1024 * 1024
CLIPS = {'1.wav', '2.wav', '3.wav'}
# The mod's archives live one folder up; only these two names are served.
MODS = {'Earshot-Soundpad.hmod', 'Earshot-Soundpad.smod'}


def archive(name: str) -> Path | None:
    """The archive `name`, next to the site or next to the saves. Only the two known names."""
    if name not in MODS:
        return None
    for folder in (HERE.parent, FOLDER.parent):
        path = folder / name
        if path.is_file():
            return path
    return None
NAME = re.compile(r'^[\w \-().]+\.wav$', re.IGNORECASE)
FOLDER = HERE.parent / 'Soundpad'


def target(name: str) -> Path:
    """Where a save goes: the three pad clips in the folder's root, everything else in
    `Library` (the browser's list)."""
    return FOLDER / name if name.lower() in CLIPS else FOLDER / 'Library' / name


class Handler(SimpleHTTPRequestHandler):
    def __init__(self, *args, directory=None, **kwargs):
        super().__init__(*args, directory=directory or str(HERE), **kwargs)

    def log_message(self, fmt, *args):  # quieter: one line per request is enough
        sys.stderr.write('%s %s\n' % (self.command, self.path))

    def do_GET(self):
        path = urlparse(self.path).path
        if path == '/downloads':
            found = [name for name in sorted(MODS) if archive(name)]
            body = json.dumps({'files': found}, ensure_ascii=False).encode()
            self.send_response(200)
            self.send_header('Content-Type', 'application/json; charset=utf-8')
            self.send_header('Content-Length', str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        if path.startswith('/download/'):
            found = archive(path[len('/download/'):])
            if not found:
                self.send_error(404)
                return
            data = found.read_bytes()
            name = found.name
            self.send_response(200)
            self.send_header('Content-Type', 'application/octet-stream')
            self.send_header('Content-Length', str(len(data)))
            self.send_header('Content-Disposition', f'attachment; filename="{name}"')
            self.end_headers()
            self.wfile.write(data)
            return
        if path == '/folder':
            body = json.dumps({'folder': str(FOLDER)}, ensure_ascii=False).encode()
            self.send_response(200)
            self.send_header('Content-Type', 'application/json; charset=utf-8')
            self.send_header('Content-Length', str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        super().do_GET()

    def do_POST(self):
        if urlparse(self.path).path != '/save':
            self.send_error(404)
            return
        try:
            length = int(self.headers.get('Content-Length', '0'))
            if not 0 < length <= MAX_BODY:
                raise ValueError('bad length')
            payload = json.loads(self.rfile.read(length))
            saved = []
            for item in payload.get('files', []):
                name = str(item.get('name', '')).strip()
                # No paths, no other extensions, no hidden files.
                if not NAME.match(name) or name.startswith('.'):
                    raise ValueError(f'unexpected name: {name}')
                data = base64.b64decode(item.get('data', ''), validate=True)
                if not data.startswith(b'RIFF') or b'WAVE' not in data[:16]:
                    raise ValueError(f'{name} is not a WAV')
                path = target(name)
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(data)
                saved.append(f'{name} ({len(data) // 1024} КБ)')
            body = json.dumps(
                {'saved': saved, 'folder': str(FOLDER), 'library': str(FOLDER / 'Library')},
                ensure_ascii=False,
            ).encode()
            self.send_response(200)
            self.send_header('Content-Type', 'application/json; charset=utf-8')
            self.send_header('Content-Length', str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            print(f'Сохранено в {FOLDER}: {", ".join(saved)}')
        except Exception as error:  # noqa: BLE001: any bad request ends up here
            body = json.dumps({'error': str(error)}, ensure_ascii=False).encode()
            self.send_response(400)
            self.send_header('Content-Type', 'application/json; charset=utf-8')
            self.send_header('Content-Length', str(len(body)))
            self.end_headers()
            self.wfile.write(body)


def main():
    global FOLDER
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--folder', help='папка Soundpad экземпляра игры (по умолчанию рядом со скриптом)')
    parser.add_argument('--port', type=int, default=8765)
    parser.add_argument('--host', default='127.0.0.1', help='адрес (0.0.0.0 — доступ с других устройств сети)')
    parser.add_argument('--no-browser', action='store_true', help='не открывать браузер')
    parser.add_argument('--bundle', help='папка с архивами .hmod/.smod: скопировать их для скачивания')
    args = parser.parse_args()
    if args.folder:
        FOLDER = Path(args.folder).expanduser().resolve()
    if args.bundle:
        import shutil
        source = Path(args.bundle).expanduser().resolve()
        for name in sorted(MODS):
            if (source / name).is_file():
                FOLDER.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(source / name, FOLDER / name)
                print(f'Архив для скачивания: {FOLDER / name}')
    server = HTTPServer((args.host, args.port), Handler)
    shown = '127.0.0.1' if args.host in ('0.0.0.0', '') else args.host
    url = f'http://{shown}:{args.port}/'
    print(f'Сайт: {url}\nПапка Soundpad: {FOLDER}\nБраузер мода: {FOLDER / "Library"}')
    if not args.no_browser:
        webbrowser.open(url)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == '__main__':
    main()
