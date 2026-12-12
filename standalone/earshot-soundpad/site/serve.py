#!/usr/bin/env python3
"""Сайт Soundpad + запись клипов прямо в папку игры.

Запуск:
    python3 serve.py                 # папка Soundpad рядом с этим файлом
    python3 serve.py --folder "C:/Games/Starling/Soundpad"
    python3 serve.py --port 8765 --no-browser

Откройте http://127.0.0.1:8765/ — вставьте ссылку или файл, выберите отрезок и нажмите
«Сохранить в папку Soundpad»: 1.wav…3.wav появятся в папке игры. Без этого скрипта страница
тоже работает (index.html открывается двойным кликом), но файлы придётся переносить вручную.

Только стандартная библиотека Python 3.9+. Скрипт ничего не качает сам: звук читает браузер.
"""
import argparse
import base64
import json
import sys
import threading
import webbrowser
from http.server import HTTPServer, SimpleHTTPRequestHandler
from pathlib import Path
from urllib.parse import urlparse

HERE = Path(__file__).resolve().parent
MAX_BODY = 200 * 1024 * 1024  # 30 min stereo 16-bit is ~345 MB, but one slot is plenty
ALLOWED = {'1.wav', '2.wav', '3.wav'}
FOLDER = HERE.parent / 'Soundpad'


class Handler(SimpleHTTPRequestHandler):
    def __init__(self, *args, directory=None, **kwargs):
        super().__init__(*args, directory=directory or str(HERE), **kwargs)

    def log_message(self, fmt, *args):  # quieter: one line per request is enough
        sys.stderr.write('%s %s\n' % (self.command, self.path))

    def do_GET(self):
        if urlparse(self.path).path == '/folder':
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
                name = str(item.get('name', ''))
                if name not in ALLOWED:
                    raise ValueError(f'unexpected name: {name}')
                data = base64.b64decode(item.get('data', ''), validate=True)
                if not data.startswith(b'RIFF') or b'WAVE' not in data[:16]:
                    raise ValueError(f'{name} is not a WAV')
                FOLDER.mkdir(parents=True, exist_ok=True)
                (FOLDER / name).write_bytes(data)
                saved.append(f'{name} ({len(data) // 1024} КБ)')
            body = json.dumps({'saved': saved, 'folder': str(FOLDER)}, ensure_ascii=False).encode()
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
    parser.add_argument('--no-browser', action='store_true')
    args = parser.parse_args()
    if args.folder:
        FOLDER = Path(args.folder).expanduser().resolve()
    server = HTTPServer((args.host, args.port), Handler)
    url = f'http://{args.host}:{args.port}/'
    print(f'Сайт: {url}\nКлипы пойдут в: {FOLDER}\nCtrl+C — остановить.')
    if not args.no_browser:
        threading.Timer(0.6, lambda: webbrowser.open(url)).start()
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print('\nОстановлено.')


if __name__ == '__main__':
    main()
