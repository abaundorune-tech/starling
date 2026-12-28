#!/usr/bin/env python3
"""Starling's separate offline map viewer. Talks to an LGPL executable via
plain stdin/stdout; no linking, no game session, no network or command channel.
"""
import argparse, json, math, subprocess, sys
from pathlib import Path

MAX_SIDE = 128
MAX_BYTES = 20_000
class InvalidPreview(ValueError): pass

def parse_map(raw):
    if len(raw)>MAX_BYTES: raise InvalidPreview("Слишком большая карта")
    try: rows=raw.decode("ascii").splitlines()
    except UnicodeDecodeError as e: raise InvalidPreview("Ожидается ASCII-карта") from e
    if not rows or not rows[0] or len(rows)>MAX_SIDE or len(rows[0])>MAX_SIDE or any(len(r)!=len(rows[0]) for r in rows): raise InvalidPreview("Размер или форма карты недопустимы")
    if any(c not in ".#SG" for row in rows for c in row): raise InvalidPreview("Недопустимый символ")
    marks={c:[(x,z) for z,row in enumerate(rows) for x,v in enumerate(row) if v==c] for c in "SG"}
    if any(len(marks[c])!=1 for c in "SG"): raise InvalidPreview("Нужны ровно одна точка S и одна G")
    return rows,marks["S"][0],marks["G"][0]

def verify(data,rows,start,goal):
    w,h=len(rows[0]),len(rows)
    if not isinstance(data,dict) or type(data.get("schema")) is not int or data["schema"]!=1:
        raise InvalidPreview("Версия протокола")
    if type(data.get("width")) is not int or type(data.get("height")) is not int or (data["width"],data["height"])!=(w,h):
        raise InvalidPreview("Размеры ответа")
    status=data.get("status")
    if status not in ("ok","no_route","budget") or not isinstance(data.get("points"),list):
        raise InvalidPreview("Некорректный статус")
    points=data["points"]
    if status!="ok":
        if points or set(data)!={"schema","status","width","height","points"}:
            raise InvalidPreview("Неполный маршрут нельзя отображать")
        return []
    if set(data)!={"schema","status","width","height","points","length","expanded"} or len(points)>w*h or not points:
        raise InvalidPreview("Некорректный путь")
    if type(data["expanded"]) is not int or not 0<=data["expanded"]<=16384:
        raise InvalidPreview("Лимит расчёта")
    if type(data["length"]) not in (int,float) or not math.isfinite(data["length"]) or data["length"]<0:
        raise InvalidPreview("Недопустимая длина")
    out=[]
    for p in points:
        if not isinstance(p,list) or len(p)!=2 or any(type(n) is not int for n in p):
            raise InvalidPreview("Недопустимая точка")
        x,z=p
        if not (0<=x<w and 0<=z<h) or rows[z][x]=="#":raise InvalidPreview("Точка за пределами карты или в стене")
        out.append((x,z))
    if out[0]!=start or out[-1]!=goal or len(set(out))!=len(out):
        raise InvalidPreview("Концы маршрута или цикл")
    length=0.0
    for (x,z),(nx,nz) in zip(out,out[1:]):
        dx,dz=abs(nx-x),abs(nz-z)
        if max(dx,dz)!=1 or (dx and dz and (rows[z][nx]=="#" or rows[nz][x]=="#")):
            raise InvalidPreview("Некорректный переход")
        length+=math.sqrt(2) if dx and dz else 1
    if not math.isclose(length,data["length"],rel_tol=1e-10,abs_tol=1e-10):
        raise InvalidPreview("Несовпадение длины")
    return out

def solve(helper,raw):
    rows,s,g=parse_map(raw)
    response=subprocess.run([str(helper.resolve())],input=raw,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=5,check=False)
    if response.returncode or len(response.stdout)>1_000_000:
        raise InvalidPreview("Модуль не вернул корректный ответ")
    try:
        data=json.loads(response.stdout)
    except (UnicodeDecodeError,json.JSONDecodeError) as e: raise InvalidPreview("Ответ не JSON") from e
    return rows,s,g,data,verify(data,rows,s,g)

def draw(rows,start,goal,data,points):
    # Data-only SVG; coordinates/text are numeric or fixed strings, never map text.
    w,h=len(rows[0]),len(rows)
    c=max(6,min(52,650//max(w,h)))
    mw,mh=w*c,h*c
    W=max(620,mw+80);H=mh+210
    x0=(W-mw)/2;y0=116
    x=lambda n:x0+n*c
    y=lambda n:y0+n*c
    parts=[f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}">',
        f'<rect width="{W}" height="{H}" rx="22" fill="#112119"/>',
        '<text x="28" y="38" font-family="sans-serif" font-size="19" fill="#a6f3c3" font-weight="bold">STARLING / BARITONE</text>',
        '<text x="28" y="75" font-family="sans-serif" font-size="27" font-weight="bold" fill="#f1f8f2">Локальный предпросмотр маршрута</text>']
    for z,row in enumerate(rows):
        for ix,ch in enumerate(row):
            fill="#37453e" if ch=="#" else "#22382d"
            parts.append(f'<rect x="{x(ix)}" y="{y(z)}" width="{c-1}" height="{c-1}" rx="{min(5,c/5)}" fill="{fill}"/>')
    if points:
        coords=" ".join(f"{x(i)+c/2},{y(j)+c/2}" for i,j in points)
        parts.append(f'<polyline points="{coords}" fill="none" stroke="#a6f3c3" stroke-width="{max(2,c/5)}" stroke-linecap="round" stroke-linejoin="round"/>')
    for p,fill,label in [(start,"#a6f3c3","S"),(goal,"#eaddff","G")]:
        cx,cy=x(p[0])+c/2,y(p[1])+c/2
        parts.append(f'<circle cx="{cx}" cy="{cy}" r="{c*.37}" fill="{fill}"/><text x="{cx}" y="{cy}" text-anchor="middle" dominant-baseline="central" font-family="sans-serif" font-size="{max(5,c*.45)}" font-weight="bold" fill="#122319">{label}</text>')
    status={"ok":f'Длина маршрута: {data.get("length",0):.2f} ед. • шагов: {max(0,len(points)-1)}',
            "no_route":"Маршрут не найден","budget":"Достигнут лимит расчёта"}[data["status"]]
    parts += [f'<text x="28" y="{H-53}" font-family="sans-serif" font-size="22" fill="#a6f3c3">{status}</text>',
        f'<text x="28" y="{H-25}" font-family="sans-serif" font-size="15" fill="#afc4b8">Статическая карта • без управления игроком</text>','</svg>']
    return "\n".join(parts)

def main():
    p=argparse.ArgumentParser()
    p.add_argument("--helper",type=Path,required=True)
    p.add_argument("--map",type=Path,required=True)
    p.add_argument("--output",type=Path,required=True)
    args=p.parse_args()
    try:
        with args.map.open("rb") as f: raw=f.read(MAX_BYTES+1)
        rows,s,g,data,points=solve(args.helper,raw)
        image=draw(rows,s,g,data,points)
        # Do not silently replace a user file.
        with args.output.open("x",encoding="utf-8") as f: f.write(image)
    except (OSError,subprocess.TimeoutExpired,InvalidPreview) as e:
        print(f"Ошибка: {e}",file=sys.stderr);return 2
    print(f'{data["status"]}: {len(points)} points, {args.output}')
    return 0
if __name__=="__main__":sys.exit(main())
